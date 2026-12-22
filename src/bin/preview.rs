#![cfg_attr(all(windows, feature = "desktop"), windows_subsystem = "windows")]
#[path = "preview/internet.rs"]
mod internet;
use axum::{
    Router,
    extract::Query,
    http::{HeaderMap, StatusCode},
    response::Html,
    routing::get,
};
use rustseek::Index;
use serde::Deserialize;
use std::path::Path;

const ADDRESS: &str = "127.0.0.1:7878";

#[derive(Deserialize)]
struct Search {
    q: Option<String>,
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

async fn page(
    headers: HeaderMap,
    Query(params): Query<Search>,
) -> Result<Html<String>, StatusCode> {
    if headers.get("host").and_then(|v| v.to_str().ok()) != Some(ADDRESS) {
        return Err(StatusCode::FORBIDDEN);
    }
    let query = params.q.as_deref().unwrap_or("rust ownership").trim();
    let (index, warnings) =
        Index::load(Path::new("examples/corpus")).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let hits = index.search(query, 50);
    let mut body = String::new();
    if !warnings.is_empty() {
        body.push_str(&format!(
            "<p>{} unreadable entries skipped</p>",
            warnings.len()
        ));
    }
    if hits.is_empty() {
        body.push_str("<article>No matches in the sample files. Choose a folder above to search your PC, or try <a href='/?q=caf%C3%A9'>café</a> or <a href='/?q=rust'>rust</a>.</article>");
    } else {
        body.push_str(&format!(
            "<section>Results shown · {} <span>By relevance</span></section>",
            hits.len()
        ));
    }
    for hit in hits {
        let parts = hit
            .contributions
            .iter()
            .map(|(term, n)| format!("{} × {n}", escape(term)))
            .collect::<Vec<_>>()
            .join(" + ");
        body.push_str(&format!("<article><strong>Score {}</strong><h2>{}</h2><p>{}</p><details><summary>Why this result?</summary>{parts} = {} · {} tokens</details></article>",hit.score,escape(&hit.path.to_string_lossy().replace('\\',"/")),escape(&hit.snippet),hit.score,hit.length));
    }
    Ok(Html(format!(
        "{}{body}</div></div></main>",
        include_str!("search.html")
            .replace(
                "{{about}}",
                if internet::configured() {
                    "Web results"
                } else {
                    "Wikipedia + Google News"
                }
            )
            .replace(
                "{{duck}}",
                if internet::serp_key().is_some() {
                    "Web via SerpApi"
                } else {
                    "Answers and web pages"
                }
            )
            .replace(
                "{{sources}}",
                if internet::configured() {
                    "Brave Search"
                } else {
                    "Articles &amp; news"
                }
            )
            .replace("{{query}}", &escape(query))
    )))
}

#[cfg(all(windows, feature = "desktop"))]
fn open_browser() -> std::io::Result<()> {
    let url = format!("http://{ADDRESS}/");
    let firefox = Path::new(r"C:\Program Files\Mozilla Firefox\firefox.exe");
    let mut command = if firefox.is_file() {
        std::process::Command::new(firefox)
    } else {
        let mut explorer = std::process::Command::new("explorer.exe");
        explorer.arg(&url);
        return explorer.spawn().map(|_| ());
    };
    command.arg(url).spawn().map(|_| ())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> std::io::Result<()> {
    #[cfg(all(windows, feature = "desktop"))]
    let desktop = !std::env::args_os().any(|arg| arg == "--serve-only");
    #[cfg(all(windows, feature = "desktop"))]
    if desktop {
        let exe = std::env::current_exe()?;
        if let Some(parent) = exe.parent().filter(|p| p.join("examples/corpus").is_dir()) {
            std::env::set_current_dir(parent)?;
        }
    }
    let listener = match tokio::net::TcpListener::bind(ADDRESS).await {
        Ok(listener) => listener,
        #[cfg(all(windows, feature = "desktop"))]
        Err(error) if desktop && error.kind() == std::io::ErrorKind::AddrInUse => {
            let response = reqwest::Client::builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(std::time::Duration::from_secs(3))
                .build()
                .map_err(std::io::Error::other)?
                .get(format!("http://{ADDRESS}/health"))
                .send()
                .await
                .map_err(std::io::Error::other)?;
            if response.text().await.map_err(std::io::Error::other)? == "RustSeek" {
                return open_browser();
            }
            return Err(error);
        }
        Err(error) => return Err(error),
    };
    #[cfg(all(windows, feature = "desktop"))]
    if desktop {
        open_browser()?;
    }
    println!("RustSeek at http://{ADDRESS}");
    axum::serve(
        listener,
        Router::new()
            .route(
                "/search.css",
                get(|| async {
                    (
                        [(axum::http::header::CONTENT_TYPE, "text/css; charset=utf-8")],
                        include_str!("search.css"),
                    )
                }),
            )
            .route("/health", get(|| async { "RustSeek" }))
            .route(
                "/icon.ico",
                get(|| async {
                    (
                        [(axum::http::header::CONTENT_TYPE, "image/x-icon")],
                        include_bytes!("../../assets/rustseek.ico").as_slice(),
                    )
                }),
            )
            .route("/internet", get(internet::search))
            .route("/", get(page))
            .route(
                "/folder.js",
                get(|| async {
                    (
                        [(
                            axum::http::header::CONTENT_TYPE,
                            "text/javascript; charset=utf-8",
                        )],
                        include_str!("folder.js"),
                    )
                }),
            ),
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn preview_search() {
        let mut headers = HeaderMap::new();
        headers.insert("host", ADDRESS.parse().unwrap());
        let html = page(
            headers.clone(),
            Query(Search {
                q: Some("CAFÉ".into()),
            }),
        )
        .await
        .unwrap()
        .0;
        assert!(html.contains("fr/cafe.txt"));
        assert!(!html.contains("borrowing.txt"));
        let html = page(
            headers,
            Query(Search {
                q: Some("<script>".into()),
            }),
        )
        .await
        .unwrap()
        .0;
        assert!(html.contains("&lt;script&gt;"));
        assert!(html.contains("No matches"));
    }
}
