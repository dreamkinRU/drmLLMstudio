//! Provider families: profiles for Ollama, LM Studio, Strata, Bionic and
//! cloud APIs are stub contracts without real keys or network.

use drm_router::credentials::Secret;
use drm_router::provider::{CloudVendor, ProviderKind, ProviderProfile, Tier};

#[test]
fn local_profiles_cover_ollama_lmstudio_strata_bionic() {
    let ollama = ProviderProfile::ollama("ollama", "http://127.0.0.1:11434");
    let lm = ProviderProfile::lm_studio("lmstudio", "http://127.0.0.1:1234");
    let strata = ProviderProfile::strata("strata", "http://127.0.0.1:8080");
    let bionic = ProviderProfile::bionic("bionic", "http://127.0.0.1:8081");
    for (profile, kind) in [
        (&ollama, ProviderKind::Ollama),
        (&lm, ProviderKind::LmStudio),
        (&strata, ProviderKind::Strata),
        (&bionic, ProviderKind::Bionic),
    ] {
        assert_eq!(profile.kind, kind);
        assert_eq!(profile.tier, Tier::Local);
        assert!(profile.streaming);
        assert!(profile.credential.is_none(), "local profiles carry no keys");
        assert!(profile.base_url.starts_with("http://127.0.0.1"));
    }
}

#[test]
fn cloud_profiles_cover_vendors_and_never_print_keys() {
    let key = Secret::new("sk-test-secret-123");
    let groq = ProviderProfile::cloud(
        "groq",
        CloudVendor::Groq,
        "https://api.groq.test/v1",
        128 * 1024,
        Some(key.clone()),
    );
    assert_eq!(groq.kind, ProviderKind::Cloud);
    assert_eq!(groq.tier, Tier::Cloud);
    assert_eq!(groq.vendor, Some(CloudVendor::Groq));
    assert_eq!(groq.vendor.unwrap().as_str(), "groq");
    // Debug/Display of the profile must not leak the raw key through the credential
    let debug = format!("{:?}", groq.credential);
    assert!(!debug.contains("sk-test-secret-123"), "{debug}");
    assert!(debug.contains("[redacted]"), "{debug}");
    for vendor in [
        CloudVendor::OpenRouter,
        CloudVendor::Gemini,
        CloudVendor::HuggingFace,
        CloudVendor::Together,
        CloudVendor::Generic,
    ] {
        let profile = ProviderProfile::cloud("c", vendor, "https://api.test", 4096, None);
        assert!(!profile.vendor.unwrap().as_str().is_empty());
    }
}

#[test]
fn stub_contracts_are_deterministic_and_keyless() {
    use drm_router::provider::{
        CancelToken, ChatRequest, ProviderAdapter, StubAdapter, StubStep, Usage,
    };
    let profile = ProviderProfile::cloud(
        "openrouter",
        CloudVendor::OpenRouter,
        "https://openrouter.test/api/v1",
        200 * 1024,
        Some(Secret::new("sk-or-xyz")),
    );
    let adapter = StubAdapter::new(
        profile,
        vec![
            StubStep::Deltas(vec!["ok".to_owned()], Usage::default()),
            StubStep::Deltas(vec!["again".to_owned()], Usage::default()),
        ],
    );
    let req = ChatRequest {
        model: "m".to_owned(),
        prompt: "p".to_owned(),
        max_tokens: 8,
    };
    let mut s1 = adapter.stream_chat(&req, &CancelToken::new()).unwrap();
    assert!(s1.next().is_some());
    let mut s2 = adapter.stream_chat(&req, &CancelToken::new()).unwrap();
    assert!(s2.next().is_some());
    // script exhausted -> deterministic unavailable, no network
    assert!(adapter.stream_chat(&req, &CancelToken::new()).is_err());
}
