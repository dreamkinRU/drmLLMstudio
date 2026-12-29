//! Local inverted index over memory entries. Term -> sorted posting list.
//! Deterministic tokenization; no external services. Document and code
//! content share the index; code tokens preserve case-sensitive identifiers
//! alongside lowercased terms.

use crate::types::ContentType;
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_TERM_LEN: usize = 128;
pub const MAX_TERMS_PER_DOCUMENT: usize = 4096;
pub const MAX_INDEXED_DOCUMENTS: usize = 65536;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IndexError {
    InvalidDocument,
    Limit,
}

/// Split text into lowercase alphanumeric terms. Terms longer than
/// MAX_TERM_LEN are skipped rather than truncated, so lookups never
/// silently match a prefix.
pub fn tokenize(text: &str) -> BTreeSet<String> {
    let mut terms = BTreeSet::new();
    for raw in text.split(|c: char| !c.is_alphanumeric()) {
        if raw.is_empty() {
            continue;
        }
        let lower = raw.to_lowercase();
        if lower.len() <= MAX_TERM_LEN {
            terms.insert(lower);
        }
    }
    terms
}

/// Code tokenization additionally keeps original-case identifiers so
/// `FooBar` and `foobar` remain distinguishable when case matters.
pub fn tokenize_code(text: &str) -> BTreeSet<String> {
    let mut terms = tokenize(text);
    for raw in text.split(|c: char| !c.is_alphanumeric() && c != '_') {
        if raw.is_empty() || raw.len() > MAX_TERM_LEN {
            continue;
        }
        if raw.chars().any(|c| c.is_uppercase()) {
            terms.insert(format!("id:{raw}"));
        }
    }
    terms
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IndexedDocument {
    pub id: String,
    pub content_type: ContentType,
    pub term_count: usize,
}

#[derive(Default)]
pub struct InvertedIndex {
    postings: BTreeMap<String, BTreeSet<String>>,
    documents: BTreeMap<String, IndexedDocument>,
}

impl InvertedIndex {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(
        &mut self,
        id: &str,
        content_type: ContentType,
        text: &str,
    ) -> Result<(), IndexError> {
        if id.is_empty() || id.len() > crate::types::MAX_ID_LEN {
            return Err(IndexError::InvalidDocument);
        }
        if self.documents.len() >= MAX_INDEXED_DOCUMENTS && !self.documents.contains_key(id) {
            return Err(IndexError::Limit);
        }
        let terms = match content_type {
            ContentType::Code => tokenize_code(text),
            ContentType::Text | ContentType::Document => tokenize(text),
        };
        if terms.len() > MAX_TERMS_PER_DOCUMENT {
            return Err(IndexError::Limit);
        }
        // Re-indexing the same id replaces its previous terms.
        if self.documents.contains_key(id) {
            self.remove(id);
        }
        for term in &terms {
            self.postings
                .entry(term.clone())
                .or_default()
                .insert(id.to_string());
        }
        self.documents.insert(
            id.to_string(),
            IndexedDocument {
                id: id.to_string(),
                content_type,
                term_count: terms.len(),
            },
        );
        Ok(())
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let Some(doc) = self.documents.remove(id) else {
            return false;
        };
        let _ = doc;
        self.postings.retain(|_, ids| {
            ids.remove(id);
            !ids.is_empty()
        });
        true
    }

    pub fn contains(&self, id: &str) -> bool {
        self.documents.contains_key(id)
    }

    pub fn len(&self) -> usize {
        self.documents.len()
    }

    pub fn is_empty(&self) -> bool {
        self.documents.is_empty()
    }

    /// Documents containing every query term (AND semantics), sorted by id.
    pub fn search(&self, query: &str, content_type: Option<ContentType>) -> Vec<String> {
        let terms = tokenize(query);
        if terms.is_empty() {
            return Vec::new();
        }
        let mut result: Option<BTreeSet<String>> = None;
        for term in &terms {
            let Some(ids) = self.postings.get(term) else {
                return Vec::new();
            };
            result = Some(match result {
                None => ids.clone(),
                Some(acc) => acc.intersection(ids).cloned().collect(),
            });
        }
        result
            .unwrap_or_default()
            .into_iter()
            .filter(|id| {
                content_type.is_none_or(|ct| {
                    self.documents
                        .get(id)
                        .is_some_and(|doc| doc.content_type == ct)
                })
            })
            .collect()
    }

    /// Ranked search: documents are scored by how many distinct query terms
    /// they contain (OR semantics), descending; ties broken by id.
    pub fn search_ranked(&self, query: &str, limit: usize) -> Vec<(String, usize)> {
        let terms = tokenize(query);
        let mut scores: BTreeMap<String, usize> = BTreeMap::new();
        for term in &terms {
            if let Some(ids) = self.postings.get(term) {
                for id in ids {
                    *scores.entry(id.clone()).or_default() += 1;
                }
            }
        }
        let mut ranked: Vec<(String, usize)> = scores.into_iter().collect();
        ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        ranked.truncate(limit);
        ranked
    }

    pub fn document(&self, id: &str) -> Option<&IndexedDocument> {
        self.documents.get(id)
    }
}
