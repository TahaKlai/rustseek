mod loader;
pub use loader::Warning;
use std::{
    collections::{BTreeSet, HashMap},
    path::{Path, PathBuf},
};
use unicode_normalization::UnicodeNormalization;

fn normalize(text: &str) -> String {
    text.nfc()
        .collect::<String>()
        .to_lowercase()
        .nfc()
        .collect()
}

fn terms(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
}

struct Document {
    path: PathBuf,
    text: String,
    length: usize,
}

struct Posting {
    doc: usize,
    frequency: usize,
}

#[derive(Default)]
pub struct Index {
    documents: Vec<Document>,
    postings: HashMap<String, Vec<Posting>>,
}

#[derive(Debug)]
pub struct Hit<'a> {
    pub path: &'a Path,
    pub score: usize,
    pub length: usize,
    pub contributions: Vec<(&'a str, usize)>,
    pub snippet: String,
}

impl Index {
    fn insert(&mut self, path: PathBuf, text: String) {
        let doc = self.documents.len();
        let normalized = normalize(&text);
        let mut counts = HashMap::new();
        let mut length = 0;
        for term in terms(&normalized) {
            *counts.entry(term).or_insert(0) += 1;
            length += 1;
        }
        for (term, frequency) in counts {
            self.postings
                .entry(term.to_owned())
                .or_default()
                .push(Posting { doc, frequency });
        }
        self.documents.push(Document { path, text, length });
    }

    /// Each distinct query term contributes its raw frequency once.
    pub fn search(&self, query: &str, limit: usize) -> Vec<Hit<'_>> {
        if limit == 0 {
            return Vec::new();
        }
        let normalized = normalize(query);
        let mut matches = HashMap::new();
        for term in terms(&normalized).collect::<BTreeSet<_>>() {
            let Some((word, list)) = self.postings.get_key_value(term) else {
                continue;
            };
            for posting in list {
                let doc = &self.documents[posting.doc];
                let hit = matches.entry(posting.doc).or_insert_with(|| Hit {
                    path: &doc.path,
                    score: 0,
                    length: doc.length,
                    contributions: Vec::new(),
                    snippet: String::new(),
                });
                hit.score += posting.frequency;
                hit.contributions.push((word.as_str(), posting.frequency));
            }
        }
        let mut ranked: Vec<_> = matches.into_iter().collect();
        ranked.sort_unstable_by(|(_, a), (_, b)| {
            b.score.cmp(&a.score).then_with(|| a.path.cmp(b.path))
        });
        ranked
            .into_iter()
            .take(limit)
            .map(|(id, mut hit)| {
                hit.snippet = snippet(&self.documents[id].text, &hit.contributions);
                hit
            })
            .collect()
    }
}

fn snippet(text: &str, matched: &[(&str, usize)]) -> String {
    let words: Vec<_> = text.split_whitespace().collect();
    let center = words
        .iter()
        .position(|word| {
            terms(&normalize(word)).any(|t| matched.binary_search_by_key(&t, |&(s, _)| s).is_ok())
        })
        .unwrap_or(0);
    let start = center.saturating_sub(6).min(words.len().saturating_sub(20));
    let end = (start + 20).min(words.len());
    let mut result = words[start..end].join(" ");
    if start > 0 {
        result.insert_str(0, "… ")
    }
    if end < words.len() {
        result.push_str(" …")
    }
    result
}
