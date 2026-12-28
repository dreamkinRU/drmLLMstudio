use drm_llm::registry::{inspect_file, ModelRegistry, RegistryError};
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

static NEXT: AtomicU64 = AtomicU64::new(0);

struct Fixture(PathBuf);
impl Fixture {
    fn new(valid: bool) -> Self {
        let path = std::env::temp_dir().join(format!(
            "drm-registry-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .unwrap();
        file.write_all(if valid { b"GGUF" } else { b"NOPE" })
            .unwrap();
        file.write_all(&3u32.to_le_bytes()).unwrap();
        file.write_all(&1u64.to_le_bytes()).unwrap();
        file.write_all(&0u64.to_le_bytes()).unwrap();
        file.write_all(b"synthetic body").unwrap();
        Self(path)
    }
    fn open(&self) -> File {
        File::open(&self.0).unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[test]
fn register_and_revalidate_exact_content() {
    let fixture = Fixture::new(true);
    let cancel = AtomicBool::new(false);
    let mut registry = ModelRegistry::default();
    let first = registry.register(fixture.open(), &cancel).unwrap();
    let expected: [u8; 32] = Sha256::digest(fs::read(&fixture.0).unwrap()).into();
    assert_eq!(first.sha256, expected);
    assert_eq!(first.header.version, 3);
    assert_eq!(first.id.len(), 64);
    assert_eq!(registry.register(fixture.open(), &cancel).unwrap(), first);
    assert_eq!(registry.list().count(), 1);
    assert_eq!(registry.revalidate(&first.id, &cancel).unwrap(), first);
    assert!(registry.forget(&first.id));
    assert_eq!(
        registry.revalidate(&first.id, &cancel),
        Err(RegistryError::Missing)
    );
}

#[test]
fn invalid_header_and_cancelled_registration_do_not_mutate_catalog() {
    let bad = Fixture::new(false);
    let good = Fixture::new(true);
    let mut registry = ModelRegistry::default();
    assert_eq!(
        registry.register(bad.open(), &AtomicBool::new(false)),
        Err(RegistryError::InvalidHeader)
    );
    assert_eq!(
        registry.register(good.open(), &AtomicBool::new(true)),
        Err(RegistryError::Cancelled)
    );
    assert_eq!(registry.list().count(), 0);
}

#[test]
fn same_length_change_is_rejected_by_revalidation() {
    let fixture = Fixture::new(true);
    let cancel = AtomicBool::new(false);
    let mut registry = ModelRegistry::default();
    let first = registry.register(fixture.open(), &cancel).unwrap();
    let mut writer = OpenOptions::new().write(true).open(&fixture.0).unwrap();
    writer.seek(SeekFrom::Start(24)).unwrap();
    writer.write_all(b"X").unwrap();
    writer.sync_all().unwrap();
    assert_eq!(
        registry.revalidate(&first.id, &cancel),
        Err(RegistryError::Changed)
    );
}

#[test]
fn path_replacement_is_blocked_or_detected_by_reopened_identity() {
    let fixture = Fixture::new(true);
    let replacement = Fixture::new(true);
    let cancel = AtomicBool::new(false);
    let mut registry = ModelRegistry::default();
    let first = registry.register(fixture.open(), &cancel).unwrap();
    let mut writer = OpenOptions::new()
        .write(true)
        .open(&replacement.0)
        .unwrap();
    writer.seek(SeekFrom::Start(24)).unwrap();
    writer.write_all(b"Y").unwrap();
    writer.sync_all().unwrap();
    drop(writer);

    match fs::rename(&replacement.0, &fixture.0) {
        Ok(()) => {
            #[cfg(unix)]
            assert_eq!(registry.revalidate(&first.id, &cancel), Ok(first.clone()));
            let current = inspect_file(&mut fixture.open(), &cancel).unwrap();
            assert_ne!(current, first);
            assert_eq!(current.bytes, first.bytes);
        }
        Err(_) => {
            let current = inspect_file(&mut fixture.open(), &cancel).unwrap();
            assert_eq!(current, first);
        }
    }
}
