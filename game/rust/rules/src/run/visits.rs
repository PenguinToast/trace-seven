//! A puzzle may specify total or per-server history independently.
//! Anonymous visits satisfy once-per-turn counts without inventing a
//! server. All visits during play have a destination.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Visits {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    servers: Vec<String>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    unspecified: usize,
}
impl Visits {
    pub fn servers(&self) -> &[String] {
        &self.servers
    }
    pub(crate) fn all_centrals(&self) -> bool {
        ["hq", "rd", "archives"]
            .iter()
            .all(|server| self.servers.iter().any(|s| s == server))
    }
    pub fn len(&self) -> usize {
        self.servers.len() + self.unspecified
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn push(&mut self, server: String) {
        self.servers.push(server);
    }
    pub fn clear(&mut self) {
        self.servers.clear();
        self.unspecified = 0;
    }
    /// Apply an aggregate lower bound without inventing any destination.
    pub fn ensure_total(&mut self, count: usize) {
        self.unspecified = self
            .unspecified
            .max(count.saturating_sub(self.servers.len()));
    }
}

impl Extend<String> for Visits {
    fn extend<T: IntoIterator<Item = String>>(&mut self, iter: T) {
        self.servers.extend(iter);
    }
}
impl<const N: usize> From<[String; N]> for Visits {
    fn from(servers: [String; N]) -> Self {
        Self {
            servers: servers.into(),
            unspecified: 0,
        }
    }
}
