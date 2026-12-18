//! Where things are: the repo (desk runs from rust/target/release/ in it),
//! and this session's runtime directory.

use std::path::PathBuf;

/// The dotfiles repo: four levels up from the running program
/// (rust/target/release/desk), with links resolved.
pub fn repo() -> PathBuf {
    std::env::current_exe().ok()
        .and_then(|e| e.canonicalize().ok())
        .and_then(|e| e.ancestors().nth(4).map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// $XDG_RUNTIME_DIR, or /tmp.
pub fn runtime() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR").map_or_else(|| PathBuf::from("/tmp"), PathBuf::from)
}

/// The program next to this one (desk ↔ desk-ui).
pub fn sibling(name: &str) -> PathBuf {
    std::env::current_exe().ok()
        .and_then(|e| e.canonicalize().ok())
        .map_or_else(|| PathBuf::from(name), |e| e.with_file_name(name))
}
