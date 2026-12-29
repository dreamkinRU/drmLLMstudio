//! Retention policies: TTL-based expiry and per-scope count caps.
//! Pure functions over store operations; no background threads.

use crate::store::MemoryStore;
use crate::types::{MemoryResult, MemoryScope};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RetentionPolicy {
    /// Entries not updated since `now - ttl` are eligible for deletion.
    /// `None` disables TTL expiry.
    pub ttl_ms: Option<u64>,
    /// Maximum entries retained per (scope, scope_id). `None` disables the cap.
    pub max_entries_per_scope: Option<u64>,
}

impl Default for RetentionPolicy {
    fn default() -> Self {
        Self {
            ttl_ms: Some(30 * 24 * 3600 * 1000), // 30 days
            max_entries_per_scope: Some(4096),
        }
    }
}

impl RetentionPolicy {
    /// Applies TTL expiry across all scopes. Returns entries removed.
    pub fn apply_ttl(&self, store: &mut MemoryStore, now_unix_ms: u64) -> MemoryResult<u64> {
        let Some(ttl_ms) = self.ttl_ms else {
            return Ok(0);
        };
        let cutoff = now_unix_ms.saturating_sub(ttl_ms);
        store.delete_older_than(cutoff)
    }

    /// Enforces the per-scope cap by deleting the least-recently-updated
    /// entries beyond the cap. Returns entries removed.
    pub fn apply_cap(
        &self,
        store: &mut MemoryStore,
        scope: MemoryScope,
        scope_id: &str,
    ) -> MemoryResult<u64> {
        let Some(cap) = self.max_entries_per_scope else {
            return Ok(0);
        };
        let total = store.count(scope, scope_id)?;
        if total <= cap {
            return Ok(0);
        }
        let excess = total - cap;
        // Oldest-first eviction beyond the cap, bounded by the store's
        // query limit; repeated application converges to the cap.
        let fetch = u32::try_from(total.min(1024)).unwrap_or(1024).max(1);
        let mut candidates = store.list(scope, scope_id, fetch)?;
        candidates.sort_by_key(|entry| (entry.updated_at_unix_ms, entry.key.clone()));
        let mut removed = 0u64;
        for entry in candidates.into_iter().take(excess as usize) {
            if store.delete(scope, scope_id, &entry.key)? {
                removed += 1;
            }
        }
        Ok(removed)
    }
}
