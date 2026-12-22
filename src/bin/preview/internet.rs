use super::ADDRESS;
use axum::{
    Json,
    extract::Query,
    http::{HeaderMap, StatusCode},
};
use reqwest::{Client, RequestBuilder, Url};
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Serialize)]
pub(super) struct Group {
    source: &'static str,
    results: Option<Vec<Item>>,
}

#[derive(Serialize, Deserialize)]
struct Item {
    title: String,
    #[serde(alias = "link")]
    url: String,
    #[serde(default, alias = "snippet")]
    description: String,
}

#[derive(Deserialize)]
struct Wiki {
    pages: Vec<Page>,
}
#[derive(Deserialize)]
struct Page {
    id: u64,
    title: String,
    excerpt: String,
}
#[derive(Deserialize)]
struct Feed {
    channel: Channel,
}
#[derive(Deserialize)]
struct Channel {
    #[serde(default)]
    item: Vec<News>,
}
#[derive(Deserialize)]
struct News {
    title: String,
    link: String,
    #[serde(rename = "pubDate", default)]
    date: String,
}
#[derive(Deserialize)]
struct Brave {
    web: Option<Web>,
}
#[derive(Deserialize)]
struct Web {
    results: Vec<Item>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "PascalCase")]
struct Answers {
    heading: String,
    abstract_text: String,
    #[serde(rename = "AbstractURL")]
    abstract_url: String,
    answer: String,
    results: Vec<Topic>,
    related_topics: Vec<Topic>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Topic {
    #[serde(rename = "FirstURL")]
    url: String,
    #[serde(rename = "Text")]
    text: String,
    #[serde(rename = "Topics")]
    children: Vec<Topic>,
}

// Only parse the submitted search page. Never fetch the result destinations.
fn duck_web(data: &[u8]) -> Option<Vec<Item>> {
    use scraper::{Html, Selector};
    let html = Html::parse_document(std::str::from_utf8(data).ok()?);
    let rows = Selector::parse(".result:not(.result--ad)").ok()?;
    let titles = Selector::parse("a.result__a").ok()?;
    let snippets = Selector::parse(".result__snippet").ok()?;
    let empty = Selector::parse(".no-results, .no-results__message").ok()?;
    let base = Url::parse("https://html.duckduckgo.com/").ok()?;
    let mut items = Vec::new();
    for row in html.select(&rows) {
        let Some(link) = row.select(&titles).next() else {
            continue;
        };
        let Some(mut url) = link.attr("href").and_then(|s| base.join(s).ok()) else {
            continue;
        };
        if matches!(
            url.host_str(),
            Some("duckduckgo.com" | "html.duckduckgo.com")
        ) {
            let Some(destination) = url
                .query_pairs()
                .find(|(k, _)| k == "uddg")
                .and_then(|(_, v)| Url::parse(&v).ok())
            else {
                continue;
            };
            url = destination;
        }
        if !matches!(url.scheme(), "https" | "http") || !url.has_host() {
            continue;
        }
        let title = link.text().collect::<String>().trim().to_owned();
        if title.is_empty() {
            continue;
        }
        let description = row
            .select(&snippets)
            .next()
            .map(|e| e.text().collect::<String>().trim().to_owned())
            .unwrap_or_default();
        items.push(Item {
            title,
            description,
            url: url.into(),
        });
        if items.len() == 10 {
            break;
        }
    }
    // An unexpected page (including a challenge) is not an empty result set.
    (!items.is_empty() || html.select(&empty).next().is_some()).then_some(items)
}
fn duck(data: &[u8]) -> Option<Vec<Item>> {
    let answer: Answers = serde_json::from_slice(data).ok()?;
    let mut items = Vec::new();
    if !answer.answer.is_empty() {
        items.push(Item {
            title: "Instant answer".into(),
            description: answer.answer,
            url: String::new(),
        });
    }
    if !answer.abstract_text.is_empty() {
        items.push(Item {
            title: answer.heading,
            url: answer.abstract_url,
            description: answer.abstract_text,
        });
    }
    for topic in answer.results.into_iter().chain(answer.related_topics) {
        for entry in std::iter::once(&topic).chain(&topic.children) {
            if entry.url.is_empty() || entry.text.is_empty() {
                continue;
            }
            let (title, description) = entry.text.split_once(" - ").unwrap_or((&entry.text, ""));
            items.push(Item {
                title: title.into(),
                description: description.into(),
                url: entry.url.clone(),
            });
        }
    }
    Some(items)
}

#[derive(Deserialize)]
struct Listings {
    organic_results: Option<Vec<Item>>,
    error: Option<String>,
}
fn listings(data: &[u8]) -> Option<Vec<Item>> {
    let response: Listings = serde_json::from_slice(data).ok()?;
    if response.error.is_some() {
        return None;
    }
    Some(response.organic_results.unwrap_or_default())
}

pub(super) fn serp_key() -> Option<String> {
    std::env::var("SERPAPI_API_KEY")
        .ok()
        .filter(|k| !k.trim().is_empty())
}

#[derive(Deserialize)]
pub(super) struct InternetQuery {
    q: String,
    source: Option<String>,
}
fn wikipedia(data: &[u8]) -> Option<Vec<Item>> {
    let wiki: Wiki = serde_json::from_slice(data).ok()?;
    Some(
        wiki.pages
            .into_iter()
            .map(|p| Item {
                title: p.title,
                url: format!("https://en.wikipedia.org/?curid={}", p.id),
                description: p
                    .excerpt
                    .replace("<span class=\"searchmatch\">", "")
                    .replace("</span>", ""),
            })
            .collect(),
    )
}
fn news(data: &[u8]) -> Option<Vec<Item>> {
    let feed: Feed = quick_xml::de::from_reader(data).ok()?;
    Some(
        feed.channel
            .item
            .into_iter()
            .map(|n| Item {
                title: n.title,
                url: n.link,
                description: n.date,
            })
            .collect(),
    )
}
fn brave(data: &[u8]) -> Option<Vec<Item>> {
    let response: Brave = serde_json::from_slice(data).ok()?;
    Some(response.web.map(|web| web.results).unwrap_or_default())
}

async fn fetch(request: RequestBuilder) -> Option<Vec<u8>> {
    let mut response = request.send().await.ok()?;
    if !response.status().is_success() {
        return None;
    }
    let mut data = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if data.len() + chunk.len() > 2_000_000 {
            return None;
        }
        data.extend_from_slice(&chunk);
    }
    Some(data)
}

async fn group(
    source: &'static str,
    request: RequestBuilder,
    parse: fn(&[u8]) -> Option<Vec<Item>>,
) -> Group {
    let results = fetch(request)
        .await
        .as_deref()
        .and_then(parse)
        .map(|mut items| {
            items.retain(|item| {
                item.url.is_empty()
                    || Url::parse(&item.url)
                        .is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.has_host())
            });
            items.truncate(10);
            items
        });
    Group { source, results }
}

pub(super) fn configured() -> bool {
    std::env::var("BRAVE_SEARCH_API_KEY").is_ok_and(|key| !key.trim().is_empty())
}

pub(super) async fn search(
    headers: HeaderMap,
    Query(params): Query<InternetQuery>,
) -> Result<Json<Vec<Group>>, StatusCode> {
    if headers.get("host").and_then(|v| v.to_str().ok()) != Some(ADDRESS)
        || headers.get("x-rustseek").and_then(|v| v.to_str().ok()) != Some("internet")
    {
        return Err(StatusCode::FORBIDDEN);
    }
    let query = params.q.trim();
    if query.is_empty() || query.chars().count() > 200 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let client = Client::builder()
        .user_agent("RustSeek/0.1 (local document search preview)")
        .timeout(Duration::from_secs(12))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    match params.source.as_deref().unwrap_or("duck") {
        "duck" => {
            let result = if let Some(key) = serp_key() {
                let request = client.get("https://serpapi.com/search.json").query(&[
                    ("engine", "duckduckgo"),
                    ("q", query),
                    ("api_key", key.as_str()),
                ]);
                group("DuckDuckGo via SerpApi", request, listings).await
            } else {
                let request = client.get("https://api.duckduckgo.com/").query(&[
                    ("q", query),
                    ("format", "json"),
                    ("no_html", "1"),
                ]);
                let instant = group("DuckDuckGo Instant Answers", request, duck).await;
                if instant
                    .results
                    .as_ref()
                    .is_some_and(|items| !items.is_empty())
                {
                    instant
                } else {
                    let web = client
                        .get("https://html.duckduckgo.com/html/")
                        .query(&[("q", query)]);
                    group("DuckDuckGo Web", web, duck_web).await
                }
            };
            return Ok(Json(vec![result]));
        }
        "other" => {}
        _ => return Err(StatusCode::BAD_REQUEST),
    }
    if configured() {
        let key =
            std::env::var("BRAVE_SEARCH_API_KEY").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let request = client
            .get("https://api.search.brave.com/res/v1/web/search")
            .header("X-Subscription-Token", key)
            .query(&[("q", query), ("text_decorations", "false")]);
        return Ok(Json(vec![group("Brave Search", request, brave).await]));
    }
    let wiki = client
        .get("https://en.wikipedia.org/w/rest.php/v1/search/page")
        .query(&[("q", query), ("limit", "5")]);
    let rss = client.get("https://news.google.com/rss/search").query(&[
        ("q", query),
        ("hl", "en-US"),
        ("gl", "US"),
        ("ceid", "US:en"),
    ]);
    let (articles, headlines) = tokio::join!(
        group("Wikipedia", wiki, wikipedia),
        group("Google News", rss, news)
    );
    Ok(Json(vec![articles, headlines]))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn duck_web_extracts_only_safe_organic_links() {
        let html=br#"<div class="result"><a class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Fexample.org%2Fx%3Fa%3D1&amp;rut=xyz">Scent &amp; notes</a><a class="result__snippet">A <b>mint</b> note</a></div>
        <div class="result"><a class="result__a" href="javascript:void(0)">unsafe</a></div>
        <div class="result result--ad"><a class="result__a" href="https://example.org/ad">Ad</a></div>"#;
        let hits = duck_web(html).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].url, "https://example.org/x?a=1");
        assert_eq!(hits[0].title, "Scent & notes");
        assert_eq!(hits[0].description, "A mint note");
        assert!(duck_web(b"<div class='anomaly-modal'>Verify</div>").is_none());
        assert!(
            duck_web(b"<div class='no-results'></div>")
                .unwrap()
                .is_empty()
        );
    }
    #[test]
    fn duckduckgo_sources() {
        let items=duck(br#"{"Answer":"42","Heading":"Rust","AbstractText":"Language","AbstractURL":"https://example.org","RelatedTopics":[{"Topics":[{"Text":"Rust - oxide","FirstURL":"https://example.org/oxide"}]}]}"#).unwrap();
        assert_eq!(items.len(), 3);
        assert_eq!(items[2].description, "oxide");
        assert!(duck(br#"{"RelatedTopics":[]}"#).unwrap().is_empty());
        assert!(listings(br#"{"error":"bad key"}"#).is_none());
        assert_eq!(listings(br#"{"organic_results":[{"title":"Test","link":"https://example.org","snippet":"Example"}]}"#).unwrap()[0].description,"Example");
    }
    #[test]
    fn parses_providers() {
        assert_eq!(news(b"<rss><channel><item><title>A &amp; B</title><link>https://example.org</link></item></channel></rss>").unwrap()[0].title,"A & B");
        assert_eq!(
            wikipedia(br#"{"pages":[{"id":42,"title":"Test","excerpt":"example"}]}"#).unwrap()[0]
                .url,
            "https://en.wikipedia.org/?curid=42"
        );
        assert_eq!(
            brave(br#"{"web":{"results":[{"title":"test","url":"https://example.org"}]}}"#)
                .unwrap()
                .len(),
            1
        );
        assert!(news(b"invalid").is_none());
    }
}
