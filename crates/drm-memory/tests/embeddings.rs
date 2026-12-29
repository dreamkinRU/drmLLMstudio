use drm_memory::embeddings::{cosine_similarity, Embedder, StubEmbedder, VectorStore};

#[test]
fn stub_embedder_is_deterministic_and_normalized() {
    let embedder = StubEmbedder::default();
    let a = embedder.embed("hello world").unwrap();
    let b = embedder.embed("hello world").unwrap();
    assert_eq!(a, b, "same input must produce the same vector");
    assert_eq!(a.len(), embedder.dimensions());

    let norm: f64 = a.iter().map(|v| v * v).sum::<f64>().sqrt();
    assert!((norm - 1.0).abs() < 1e-9, "vector must be unit-normalized");
}

#[test]
fn stub_embedder_distinguishes_different_inputs() {
    let embedder = StubEmbedder::default();
    let a = embedder.embed("alpha beta").unwrap();
    let b = embedder.embed("gamma delta").unwrap();
    assert_ne!(a, b);
}

#[test]
fn stub_embedder_validates_input_and_dimensions() {
    assert!(StubEmbedder::new(0).is_err());
    assert!(StubEmbedder::new(4097).is_err());
    assert!(StubEmbedder::new(16).is_ok());

    let embedder = StubEmbedder::default();
    let too_long = "x".repeat(64 * 1024 + 1);
    assert!(embedder.embed(&too_long).is_err());
}

#[test]
fn empty_input_yields_zero_vector_not_a_crash() {
    let embedder = StubEmbedder::default();
    let v = embedder.embed("").unwrap();
    assert!(v.iter().all(|x| *x == 0.0));
}

#[test]
fn cosine_similarity_handles_identical_and_orthogonal() {
    let embedder = StubEmbedder::default();
    let a = embedder.embed("memory retrieval").unwrap();
    let identical = cosine_similarity(&a, &a).unwrap();
    assert!((identical - 1.0).abs() < 1e-9);

    assert_eq!(cosine_similarity(&[1.0, 0.0], &[1.0]), None);
    assert_eq!(cosine_similarity(&[], &[]), None);
    assert_eq!(cosine_similarity(&[0.0, 0.0], &[1.0, 0.0]), Some(0.0));
}

#[test]
fn vector_store_search_returns_ranked_deterministic_results() {
    let embedder = StubEmbedder::default();
    let mut store = VectorStore::new(embedder.dimensions()).unwrap();

    store
        .upsert("doc-a", embedder.embed("rust memory crate").unwrap())
        .unwrap();
    store
        .upsert("doc-b", embedder.embed("rust memory crate").unwrap())
        .unwrap();
    store
        .upsert("doc-c", embedder.embed("unrelated cooking recipe").unwrap())
        .unwrap();

    let query = embedder.embed("rust memory crate").unwrap();
    let results = store.search(&query, 10);
    assert_eq!(results.len(), 3);
    // Identical vectors tie; ids break the tie deterministically.
    assert_eq!(results[0].0, "doc-a");
    assert_eq!(results[1].0, "doc-b");
    assert!(results[0].1 >= results[2].1);
}

#[test]
fn vector_store_rejects_wrong_dimensions_and_evicts() {
    let mut store = VectorStore::new(4).unwrap();
    assert!(store.upsert("x", vec![0.1, 0.2]).is_err());
    store.upsert("x", vec![0.1, 0.2, 0.3, 0.4]).unwrap();
    assert_eq!(store.len(), 1);
    assert!(!store.is_empty());
    assert!(store.remove("x"));
    assert!(!store.remove("x"));
    assert!(store.is_empty());
}
