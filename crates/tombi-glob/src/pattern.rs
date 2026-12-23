use std::borrow::Cow;
use std::path::{Component, Path, PathBuf};

use fast_glob::glob_match;

/// Returns a path string for glob matching.
/// If `path` is under `root`, returns a relative path from `root`.
/// Otherwise returns the full path string.
pub(crate) fn path_for_patterns<'a>(path: &'a Path, root: &Path) -> Cow<'a, str> {
    // A path that literally starts with `root` is relative to it as long as
    // the remainder has no `.` or `..` of its own. This is the walker's hot
    // path (`./a.toml` under `.`), so keep it free of allocations.
    if let Ok(rel_path) = path.strip_prefix(root)
        && !has_dot_components(rel_path)
    {
        return rel_path.to_string_lossy();
    }

    // `path` and `root` may be spelled differently (`sub/x.toml` against
    // `/project`, `/project/sub/../x.toml` against `/project`, or
    // `../x.toml` against `..`). Resolve both before stripping, otherwise a
    // config's patterns are matched against a path that was never anchored
    // to it.
    if let Ok(rel_path) = resolve_path(path).strip_prefix(resolve_path(root)) {
        return rel_path.to_string_lossy().into_owned().into();
    }

    path.to_string_lossy()
}

fn has_dot_components(path: &Path) -> bool {
    path.components()
        .any(|component| matches!(component, Component::CurDir | Component::ParentDir))
}

/// Folds `.` and `..` components lexically, without touching the filesystem.
///
/// A leading `..` of a relative path cannot be folded and is kept. Symlinks
/// are deliberately not resolved: `link/..` folds to the directory holding
/// `link`, which is how the path reads on the command line.
fn normalize_lexically(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(
                    normalized.components().next_back(),
                    Some(Component::Normal(_))
                ) {
                    normalized.pop();
                } else if !normalized.has_root() {
                    normalized.push(component);
                }
            }
            component => normalized.push(component),
        }
    }
    normalized
}

/// Resolves `path` for pattern matching: relative paths are anchored to the
/// current directory when it is available, and `.` / `..` are folded
/// lexically either way.
///
/// Where there is no current directory (the Wasm build), relative paths stay
/// relative, so two relative roots still resolve against the same base.
pub(crate) fn resolve_path(path: &Path) -> PathBuf {
    let path = if path.is_relative() {
        std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
    } else {
        path.to_path_buf()
    };
    normalize_lexically(&path)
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
            .map(|pattern_root| (resolve_path(walk_root), resolve_path(pattern_root)));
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

    macro_rules! test_path_for_patterns_absolute {
        ($name:ident, $path:literal, $root:literal, $expected:literal) => {
            #[test]
            fn $name() {
                assert_eq!(
                    path_for_patterns(Path::new($path), Path::new($root)),
                    $expected
                );
            }
        };
    }

    test_path_for_patterns_absolute!(
        absolute_parent_dir_in_path,
        "/project/sub/deep/../s.toml",
        "/project",
        "sub/s.toml"
    );
    test_path_for_patterns_absolute!(
        absolute_path_outside_root,
        "/other/sub/../x.toml",
        "/project",
        "/other/sub/../x.toml"
    );
    test_path_for_patterns_absolute!(
        absolute_parent_dir_in_root,
        "/project/sub/s.toml",
        "/project/sub/..",
        "sub/s.toml"
    );

    macro_rules! test_normalize_lexically {
        ($name:ident, $path:literal, $expected:literal) => {
            #[test]
            fn $name() {
                assert_eq!(normalize_lexically(Path::new($path)), Path::new($expected));
            }
        };
    }

    test_normalize_lexically!(
        normalize_inner_parent_dir,
        "sub/deep/../x.toml",
        "sub/x.toml"
    );
    test_normalize_lexically!(
        normalize_keeps_leading_parent_dir,
        "../sub/./x.toml",
        "../sub/x.toml"
    );
    test_normalize_lexically!(
        normalize_parent_past_relative_start,
        "sub/../../x.toml",
        "../x.toml"
    );
    test_normalize_lexically!(normalize_parent_at_absolute_root, "/../x.toml", "/x.toml");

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
    test_pattern_anchor!(
        anchor_without_pattern_root_cwd,
        ".",
        None,
        "./x.toml",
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
