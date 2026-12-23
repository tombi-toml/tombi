use std::borrow::Cow;
use std::path::Path;

use fast_glob::glob_match;

/// Returns a path string for glob matching.
/// If `path` is under `root`, returns a relative path from `root`.
/// Otherwise returns the full path string.
pub(crate) fn path_for_patterns<'a>(path: &'a Path, root: &Path) -> Cow<'a, str> {
    if let Ok(rel_path) = path.strip_prefix(root) {
        return rel_path.to_string_lossy();
    }

    // `path` comes from the command line and is usually relative, while `root`
    // is derived from the config file and is usually absolute. Resolve both
    // against the current directory before giving up, otherwise a config's
    // patterns are matched against a path that was never anchored to it.
    if path.is_relative() != root.is_relative()
        && let (Ok(abs_path), Ok(abs_root)) = (std::path::absolute(path), std::path::absolute(root))
        && let Ok(rel_path) = abs_path.strip_prefix(&abs_root)
    {
        return rel_path.to_string_lossy().into_owned().into();
    }

    path.to_string_lossy()
}

/// Returns true if `path_for_patterns` matches any pattern.
pub(crate) fn matches_any_pattern<T: AsRef<str>>(path_for_patterns: &str, patterns: &[T]) -> bool {
    patterns
        .iter()
        .filter_map(|pattern| {
            let pattern = pattern.as_ref();
            (!pattern.is_empty()).then_some(pattern)
        })
        .any(|pattern| glob_match(pattern, path_for_patterns))
}

/// Returns true if `path` matches any pattern, using the same relative-path rules as discovery.
pub(crate) fn path_matches_patterns<T: AsRef<str>>(
    path: &Path,
    root: &Path,
    patterns: &[T],
) -> bool {
    let path_for_patterns = path_for_patterns(path, root);
    matches_any_pattern(path_for_patterns.as_ref(), patterns)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_path_is_matched_against_an_absolute_root() {
        let cwd = std::env::current_dir().unwrap();
        let root = cwd.join("sub");

        assert_eq!(
            path_for_patterns(Path::new("sub/x.toml"), &root),
            Path::new("x.toml").to_string_lossy()
        );
        assert!(path_matches_patterns(
            Path::new("sub/x.toml"),
            &root,
            &["*.toml"]
        ));
    }
}
