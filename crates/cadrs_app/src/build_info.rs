//! Which build this is: the version with the git branch and commit it was built from, as the app
//! menu and the crash reports show it (`0.2.11 (main 53928d6e1a)`), so a report names the exact
//! source. The executable's crate (`cadrs`, its `build.rs`) finds the two and tells them with
//! [`set`]: found here, every commit would rebuild this crate and all above it.

use std::sync::OnceLock;

/// The version in the root `Cargo.toml`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

static BUILD: OnceLock<(String, String)> = OnceLock::new();

/// Tells the branch and commit this executable was built from (either may be empty: built
/// outside a git checkout); the first call counts.
pub fn set(branch: &str, commit: &str) {
    let _ = BUILD.set((branch.into(), commit.into()));
}

/// The whole commit hash, or nothing when it isn't known.
pub fn commit() -> &'static str {
    BUILD.get().map_or("", |b| b.1.as_str())
}

/// The version with the branch and commit: `0.2.11 (main 53928d6e1a)`.
pub fn version() -> String {
    let (branch, commit) = BUILD
        .get()
        .map_or(("", ""), |b| (b.0.as_str(), b.1.as_str()));
    label(VERSION, branch, commit)
}

/// `version` with the branch and the commit's first ten characters. A release is built from its
/// tag (`v0.2.11`), which says nothing the version doesn't, so only its commit shows.
fn label(version: &str, branch: &str, commit: &str) -> String {
    let short: String = commit.chars().take(10).collect();
    let branch = if branch.strip_prefix('v') == Some(version) {
        ""
    } else {
        branch
    };
    match (branch.is_empty(), short.is_empty()) {
        (_, true) => version.to_string(),
        (true, false) => format!("{version} ({short})"),
        (false, false) => format!("{version} ({branch} {short})"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_label_names_branch_and_commit() {
        let commit = "53928d6e1a2b3c4d5e6f53928d6e1a2b3c4d5e6f";
        assert_eq!(label("0.2.11", "main", commit), "0.2.11 (main 53928d6e1a)");
        assert_eq!(label("0.2.11", "v0.2.11", commit), "0.2.11 (53928d6e1a)");
        assert_eq!(label("0.2.11", "", commit), "0.2.11 (53928d6e1a)");
        assert_eq!(label("0.2.11", "main", ""), "0.2.11");
    }
}
