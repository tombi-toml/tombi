use std::borrow::Cow;
use std::path::{Component, Path, PathBuf};

use fast_glob::glob_match;

/// Returns a path string for glob matching.
/// If `path` is under `root`, returns a relative path from `root`.
/// Otherwise returns the full path string.
pub(crate) fn path_for_patterns<'a>(path: &'a Path, root: &Path) -> Cow<'a, str> {
    if let Ok(rel_path) = path.strip_prefix(root) {
        return rel_path.to_string_lossy();
    }

    // `path` and `root` may be spelled differently (`sub/x.toml` against
    // `/project`, or `../x.toml` against `..`). Resolve both against the
    // current directory before giving up, otherwise a config's patterns are
    // matched against a path that was never anchored to it.
    if let (Some(abs_path), Some(abs_root)) = (resolve_path(path), resolve_path(root))
        && let Ok(rel_path) = abs_path.strip_prefix(&abs_root)
    {
        return rel_path.to_string_lossy().into_owned().into();
    }

    path.to_string_lossy()
}

/// Resolves `path` against the current directory and folds `.` and `..`
/// components lexically, without touching the filesystem.
pub(crate) fn resolve_path(path: &Path) -> Option<PathBuf> {
    let absolute = std::path::absolute(path).ok()?;
    let mut resolved = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                resolved.pop();
            }
            component => resolved.push(component),
        }
    }
    Some(resolved)
}

/// Maps paths found under a walk root to the directory that the include and
/// exclude globs are anchored to.
///
/// Both roots are resolved once up front, so each walked path only needs a
/// prefix swap instead of its own trip through the current directory.
#[derive(Clone)]
pub(crate) struct PatternAnchor {
    walk_root: PathBuf,
    /// `walk_root` and the pattern root after resolution, when the pattern
    /// root is not the walk root itself.
    resolved: Option<(PathBuf, PathBuf)>,
}

impl PatternAnchor {
    pub(crate) fn new(walk_root: &Path, pattern_root: Option<&Path>) -> Self {
        let resolved = pattern_root
            .filter(|pattern_root| *pattern_root != walk_root)
            .and_then(|pattern_root| Some((resolve_path(walk_root)?, resolve_path(pattern_root)?)));
        Self {
            walk_root: walk_root.to_path_buf(),
            resolved,
        }
    }

    pub(crate) fn path_for_patterns<'a>(&self, path: &'a Path) -> Cow<'a, str> {
        match &self.resolved {
            Some((walk_root, pattern_root)) => match path.strip_prefix(&self.walk_root) {
                Ok(rel_path) => {
                    let path = walk_root.join(rel_path);
                    match path.strip_prefix(pattern_root) {
                        Ok(rel_path) => rel_path.to_string_lossy().into_owned().into(),
                        Err(_) => path.to_string_lossy().into_owned().into(),
                    }
                }
                Err(_) => path_for_patterns(path, pattern_root),
            },
            None => path_for_patterns(path, &self.walk_root),
        }
    }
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

    macro_rules! test_path_for_patterns {
        ($name:ident, $path:literal, $root:literal, $expected:literal) => {
            #[test]
            fn $name() {
                let cwd = std::env::current_dir().unwrap();
                let root = cwd.join($root);

                assert_eq!(path_for_patterns(Path::new($path), &root), $expected);
            }
        };
    }

    test_path_for_patterns!(
        relative_path_under_absolute_root,
        "sub/x.toml",
        "sub",
        "x.toml"
    );
    test_path_for_patterns!(dot_prefixed_path, "./sub/x.toml", "sub", "x.toml");
    test_path_for_patterns!(parent_dir_in_path, "sub/deep/../x.toml", "sub", "x.toml");
    test_path_for_patterns!(parent_dir_in_root, "sub/x.toml", "sub/deep/..", "x.toml");

    macro_rules! test_pattern_anchor {
        ($name:ident, $walk_root:literal, $pattern_root:expr, $path:literal, $expected:literal) => {
            #[test]
            fn $name() {
                let cwd = std::env::current_dir().unwrap();
                let pattern_root: Option<&str> = $pattern_root;
                let pattern_root = pattern_root.map(|root| cwd.join(root));
                let anchor = PatternAnchor::new(Path::new($walk_root), pattern_root.as_deref());

                assert_eq!(anchor.path_for_patterns(Path::new($path)), $expected);
            }
        };
    }

    test_pattern_anchor!(
        anchor_without_pattern_root,
        "sub",
        None,
        "sub/x.toml",
        "x.toml"
    );
    test_pattern_anchor!(anchor_cwd_walk, ".", Some(""), "./sub/x.toml", "sub/x.toml");
    test_pattern_anchor!(
        anchor_parent_walk,
        "sub/deep/..",
        Some(""),
        "sub/deep/../x.toml",
        "sub/x.toml"
    );
}
