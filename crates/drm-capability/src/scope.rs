use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fmt;

/// A scope is the smallest unit of authority. Grants may never exceed the
/// capability's declared scopes; everything is deny-default.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    Read,
    Write,
    Execute,
    Filesystem,
    Network,
    Mcp,
    Ui,
}

impl Scope {
    pub const WIRE_VALUES: &'static [&'static str] = &[
        "read",
        "write",
        "execute",
        "filesystem",
        "network",
        "mcp",
        "ui",
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Write => "write",
            Self::Execute => "execute",
            Self::Filesystem => "filesystem",
            Self::Network => "network",
            Self::Mcp => "mcp",
            Self::Ui => "ui",
        }
    }

    pub fn from_str_opt(value: &str) -> Option<Self> {
        Some(match value {
            "read" => Self::Read,
            "write" => Self::Write,
            "execute" => Self::Execute,
            "filesystem" => Self::Filesystem,
            "network" => Self::Network,
            "mcp" => Self::Mcp,
            "ui" => Self::Ui,
            _ => return None,
        })
    }
}

impl fmt::Display for Scope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Ordered set of scopes. Serialized as a plain sorted array for canonical,
/// compact manifests and snapshots.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ScopeSet {
    scopes: BTreeSet<Scope>,
}

impl ScopeSet {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_scopes<I: IntoIterator<Item = Scope>>(scopes: I) -> Self {
        Self {
            scopes: scopes.into_iter().collect(),
        }
    }

    pub fn single(scope: Scope) -> Self {
        Self::from_scopes([scope])
    }

    pub fn is_empty(&self) -> bool {
        self.scopes.is_empty()
    }

    pub fn contains(&self, scope: Scope) -> bool {
        self.scopes.contains(&scope)
    }

    pub fn is_subset_of(&self, other: &ScopeSet) -> bool {
        self.scopes.is_subset(&other.scopes)
    }

    pub fn iter(&self) -> impl Iterator<Item = Scope> + '_ {
        self.scopes.iter().copied()
    }

    pub fn len(&self) -> usize {
        self.scopes.len()
    }
}

impl FromIterator<Scope> for ScopeSet {
    fn from_iter<I: IntoIterator<Item = Scope>>(iter: I) -> Self {
        Self::from_scopes(iter)
    }
}

impl fmt::Display for ScopeSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let joined: Vec<&str> = self.scopes.iter().map(|s| s.as_str()).collect();
        f.write_str(&joined.join(","))
    }
}
