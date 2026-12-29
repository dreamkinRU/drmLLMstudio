//! Embeddings interface. `StubEmbedder` is a deterministic, local,
//! hash-based embedder for tests and offline operation; it makes no
//! semantic claims. Production embedders implement the same trait.

use std::collections::BTreeMap;

pub const MAX_EMBED_DIMENSIONS: usize = 4096;
pub const MAX_EMBED_INPUT_LEN: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EmbedError {
    InputTooLong,
    InvalidDimensions,
}

pub trait Embedder {
    /// Returns a unit-normalized vector of `dimensions()` length.
    fn embed(&self, text: &str) -> Result<Vec<f64>, EmbedError>;
    fn dimensions(&self) -> usize;
    fn name(&self) -> &str;
}

/// Deterministic stub: FNV-1a hash per (token, dimension slot) accumulated
/// into a fixed-size vector, then L2-normalized. Same input always produces
/// the same vector; no network, no model weights, no randomness.
#[derive(Clone, Debug)]
pub struct StubEmbedder {
    dimensions: usize,
}

impl StubEmbedder {
    pub fn new(dimensions: usize) -> Result<Self, EmbedError> {
        if dimensions == 0 || dimensions > MAX_EMBED_DIMENSIONS {
            return Err(EmbedError::InvalidDimensions);
        }
        Ok(Self { dimensions })
    }
}

impl Default for StubEmbedder {
    fn default() -> Self {
        Self { dimensions: 64 }
    }
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn tokenize(text: &str) -> Vec<&str> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .collect()
}

impl Embedder for StubEmbedder {
    fn embed(&self, text: &str) -> Result<Vec<f64>, EmbedError> {
        if text.len() > MAX_EMBED_INPUT_LEN {
            return Err(EmbedError::InputTooLong);
        }
        let mut vector = vec![0.0f64; self.dimensions];
        for token in tokenize(&text.to_lowercase()) {
            let hash = fnv1a(token.as_bytes());
            let slot = (hash as usize) % self.dimensions;
            let sign = if (hash >> 63) == 0 { 1.0 } else { -1.0 };
            vector[slot] += sign;
        }
        let norm: f64 = vector.iter().map(|v| v * v).sum::<f64>().sqrt();
        if norm > 0.0 {
            for v in &mut vector {
                *v /= norm;
            }
        }
        Ok(vector)
    }

    fn dimensions(&self) -> usize {
        self.dimensions
    }

    fn name(&self) -> &str {
        "stub-fnv1a"
    }
}

/// Cosine similarity for unit-normalized vectors. Returns `None` when
/// dimensions differ; callers must treat that as incomparable, not zero.
pub fn cosine_similarity(a: &[f64], b: &[f64]) -> Option<f64> {
    if a.len() != b.len() || a.is_empty() {
        return None;
    }
    let dot: f64 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    let norm_a: f64 = a.iter().map(|v| v * v).sum::<f64>().sqrt();
    let norm_b: f64 = b.iter().map(|v| v * v).sum::<f64>().sqrt();
    if norm_a == 0.0 || norm_b == 0.0 {
        return Some(0.0);
    }
    Some(dot / (norm_a * norm_b))
}

/// In-memory vector store keyed by entry id. Bounded; eviction is the
/// caller's responsibility via `remove`.
#[derive(Default)]
pub struct VectorStore {
    dimensions: usize,
    vectors: BTreeMap<String, Vec<f64>>,
}

impl VectorStore {
    pub fn new(dimensions: usize) -> Result<Self, EmbedError> {
        if dimensions == 0 || dimensions > MAX_EMBED_DIMENSIONS {
            return Err(EmbedError::InvalidDimensions);
        }
        Ok(Self {
            dimensions,
            vectors: BTreeMap::new(),
        })
    }

    pub fn upsert(&mut self, id: &str, vector: Vec<f64>) -> Result<(), EmbedError> {
        if vector.len() != self.dimensions {
            return Err(EmbedError::InvalidDimensions);
        }
        self.vectors.insert(id.to_string(), vector);
        Ok(())
    }

    pub fn remove(&mut self, id: &str) -> bool {
        self.vectors.remove(id).is_some()
    }

    pub fn get(&self, id: &str) -> Option<&[f64]> {
        self.vectors.get(id).map(Vec::as_slice)
    }

    pub fn len(&self) -> usize {
        self.vectors.len()
    }

    pub fn is_empty(&self) -> bool {
        self.vectors.is_empty()
    }

    /// Returns ids sorted by descending similarity. Ties broken by id for
    /// determinism. Dissimilar-dimension queries return an empty list.
    pub fn search(&self, query: &[f64], limit: usize) -> Vec<(String, f64)> {
        let mut scored: Vec<(String, f64)> = self
            .vectors
            .iter()
            .filter_map(|(id, vector)| {
                cosine_similarity(query, vector).map(|sim| (id.clone(), sim))
            })
            .collect();
        scored.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        scored.truncate(limit);
        scored
    }
}
