use drm_memory::index::{tokenize, tokenize_code, InvertedIndex};
use drm_memory::ContentType;

#[test]
fn tokenize_lowercases_and_splits_on_non_alphanumeric() {
    let terms = tokenize("Hello, World! hello");
    assert!(terms.contains("hello"));
    assert!(terms.contains("world"));
    assert_eq!(terms.len(), 2, "duplicates collapse");
}

#[test]
fn tokenize_skips_overlong_terms_without_truncating() {
    let long = "a".repeat(200);
    let terms = tokenize(&format!("ok {long}"));
    assert!(terms.contains("ok"));
    assert!(!terms.iter().any(|t| t.starts_with("aaa")));
}

#[test]
fn code_tokenization_preserves_case_sensitive_identifiers() {
    let terms = tokenize_code("fn FooBar() { foo_bar() }");
    assert!(terms.contains("foobar"), "lowercased term present");
    assert!(
        terms.contains("id:FooBar"),
        "case-sensitive identifier preserved"
    );
}

#[test]
fn inverted_index_and_search_matches_all_terms() {
    let mut index = InvertedIndex::new();
    index
        .add("d1", ContentType::Document, "rust memory storage")
        .unwrap();
    index
        .add("d2", ContentType::Document, "rust storage engine")
        .unwrap();
    index
        .add("d3", ContentType::Document, "cooking recipes")
        .unwrap();

    let hits = index.search("rust storage", None);
    assert_eq!(hits, vec!["d1".to_string(), "d2".to_string()]);

    assert!(index.search("rust nonexistent", None).is_empty());
    assert!(index.search("", None).is_empty());
}

#[test]
fn inverted_index_filters_by_content_type() {
    let mut index = InvertedIndex::new();
    index
        .add("doc1", ContentType::Document, "shared term")
        .unwrap();
    index
        .add("code1", ContentType::Code, "shared term")
        .unwrap();

    let docs = index.search("shared", Some(ContentType::Document));
    assert_eq!(docs, vec!["doc1".to_string()]);
    let code = index.search("shared", Some(ContentType::Code));
    assert_eq!(code, vec!["code1".to_string()]);
}

#[test]
fn ranked_search_scores_by_distinct_term_matches() {
    let mut index = InvertedIndex::new();
    index
        .add("d1", ContentType::Text, "alpha beta gamma")
        .unwrap();
    index.add("d2", ContentType::Text, "alpha beta").unwrap();
    index.add("d3", ContentType::Text, "alpha").unwrap();

    let ranked = index.search_ranked("alpha beta gamma", 10);
    assert_eq!(ranked[0], ("d1".to_string(), 3));
    assert_eq!(ranked[1], ("d2".to_string(), 2));
    assert_eq!(ranked[2], ("d3".to_string(), 1));
}

#[test]
fn reindex_replaces_terms_and_remove_cleans_postings() {
    let mut index = InvertedIndex::new();
    index.add("d1", ContentType::Text, "alpha").unwrap();
    index.add("d1", ContentType::Text, "beta").unwrap();
    assert!(index.search("alpha", None).is_empty());
    assert_eq!(index.search("beta", None), vec!["d1".to_string()]);
    assert_eq!(index.len(), 1);

    assert!(index.remove("d1"));
    assert!(!index.remove("d1"));
    assert!(index.search("beta", None).is_empty());
    assert!(index.is_empty());
}

#[test]
fn invalid_documents_are_rejected() {
    let mut index = InvertedIndex::new();
    assert!(index.add("", ContentType::Text, "text").is_err());
}
