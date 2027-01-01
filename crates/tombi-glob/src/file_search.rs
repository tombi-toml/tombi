use std::path::{Path, PathBuf};

use tombi_config::{Config, ConfigLevel, FilesOptions, GlobPattern, config_base_dir};

use crate::WalkDir;

/// Input source for TOML files.
///
/// Standard input or file paths. Contains a list of files that match the glob pattern.
#[derive(Debug)]
pub enum FileSearch {
    Stdin,
    Files(Vec<FileSearchEntry>),
}

/// An entry in the file search results.
#[derive(Debug)]
pub enum FileSearchEntry {
    Found(PathBuf),
    Skipped(PathBuf),
    Error(crate::Error),
}

#[derive(Debug, PartialEq, Eq)]
pub enum FileInputType {
    Stdin,
    Project,
    Files,
}

impl<T: AsRef<str>> From<&[T]> for FileInputType {
    fn from(files: &[T]) -> Self {
        match files.len() {
            0 => FileInputType::Project,
            1 if files[0].as_ref() == "-" => FileInputType::Stdin,
            _ => FileInputType::Files,
        }
    }
}

impl FileSearch {
    pub async fn new<T: AsRef<str>>(
        files: &[T],
        config: &Config,
        config_path: Option<&std::path::Path>,
        config_level: ConfigLevel,
    ) -> Self {
        let root = match config_level {
            ConfigLevel::Project => config_path
                .and_then(config_base_dir)
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from(".")),
            _ => PathBuf::from("."),
        };
        // Only a project config anchors its globs to its own directory. A user
        // or default config has no project directory, so its globs keep
        // matching against the directory being walked.
        let pattern_root = (config_level == ConfigLevel::Project).then_some(root.as_path());
        let files_options = config.files.clone().unwrap_or_default();

        match FileInputType::from(files) {
            FileInputType::Stdin => FileSearch::Stdin,
            FileInputType::Project => {
                log::debug!("searching for TOML files using configured patterns...");

                FileSearch::Files(search_pattern_matched_paths(&root, files_options, None).await)
            }
            FileInputType::Files => {
                log::debug!("searching for TOML files using user input patterns...");

                let mut matched_paths = Vec::with_capacity(100);

                for file_input in files {
                    let file_path = file_input.as_ref();

                    // `[id].toml` and `p[1]/` are valid names as well as glob patterns.
                    if is_glob_pattern(file_path) && !Path::new(file_path).exists() {
                        matched_paths.extend(
                            search_pattern_matched_paths(
                                &root,
                                FilesOptions {
                                    include: Some(vec![file_path.into()]),
                                    exclude: files_options.exclude.clone(),
                                    respect_ignore_files: files_options.respect_ignore_files,
                                },
                                None,
                            )
                            .await,
                        );
                    } else {
                        let path = PathBuf::from(file_path);
                        if path.is_file() {
                            if is_excluded(&path, &root, files_options.exclude.as_deref()) {
                                log::debug!(
                                    "skipping {path:?} because it matches an exclude pattern"
                                );
                                matched_paths.push(FileSearchEntry::Skipped(path));
                            } else {
                                matched_paths.push(FileSearchEntry::Found(path));
                            }
                        } else if path.is_dir() {
                            matched_paths.extend(
                                search_pattern_matched_paths(
                                    path,
                                    files_options.clone(),
                                    pattern_root,
                                )
                                .await,
                            );
                        } else {
                            matched_paths
                                .push(FileSearchEntry::Error(crate::Error::FileNotFound(path)));
                        }
                    }
                }

                FileSearch::Files(matched_paths)
            }
        }
    }

    pub fn len(&self) -> usize {
        match self {
            FileSearch::Stdin => 1,
            FileSearch::Files(files) => files.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        match self {
            FileSearch::Stdin => false,
            FileSearch::Files(files) => files.is_empty(),
        }
    }
}

/// Walk `root` for TOML files, matching include and exclude patterns.
///
/// `pattern_root` anchors those patterns to the directory that declared them
/// (the config file's base directory) when that is not the directory being
/// walked. Pass `None` when the two are the same.
pub async fn search_pattern_matched_paths<P: AsRef<std::path::Path>>(
    root: P,
    files_options: FilesOptions,
    pattern_root: Option<&std::path::Path>,
) -> Vec<FileSearchEntry> {
    log::debug!("include patterns: {:?}", files_options.include);
    log::debug!("exclude patterns: {:?}", files_options.exclude);

    let mut walk_dir = WalkDir::new_with_options(root, files_options);
    if let Some(pattern_root) = pattern_root {
        walk_dir = walk_dir.with_pattern_root(pattern_root);
    }

    match walk_dir.walk().await {
        Ok(results) => results.into_iter().map(FileSearchEntry::Found).collect(),
        Err(err) => {
            vec![FileSearchEntry::Error(err)]
        }
    }
}

fn is_excluded(path: &Path, root: &Path, exclude_patterns: Option<&[GlobPattern]>) -> bool {
    exclude_patterns
        .is_some_and(|patterns| crate::pattern::path_matches_patterns(path, root, patterns))
}

fn is_glob_pattern(path_str: &str) -> bool {
    for c in path_str.chars() {
        if matches!(c, '*' | '?' | '[' | ']') {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::tempdir;

    use super::*;

    #[tokio::test]
    async fn explicit_file_in_vcs_metadata_dir_is_found() {
        let tempdir = tempdir().unwrap();
        let file = tempdir.path().join(".git/explicit.toml");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, "key = 1\n").unwrap();
        let files = [file.to_string_lossy().into_owned()];

        let search = FileSearch::new(&files, &Config::default(), None, ConfigLevel::Default).await;

        let FileSearch::Files(entries) = search else {
            panic!("explicit file search must return files");
        };
        assert!(matches!(entries.as_slice(), [FileSearchEntry::Found(path)] if path == &file));
    }

    macro_rules! test_path_input {
        ($name:ident, $config_level:expr, $exclude:literal, $files:expr, $input:expr, $expected:expr) => {
            #[tokio::test]
            async fn $name() {
                let tempdir = tempdir().unwrap();
                let root = tempdir.path();
                let config_path = root.join("tombi.toml");
                fs::write(&config_path, "").unwrap();
                for name in $files {
                    let path = root.join(name);
                    fs::create_dir_all(path.parent().unwrap()).unwrap();
                    fs::write(&path, "key = 1\n").unwrap();
                }
                let mut config = Config::default();
                config.files = Some(FilesOptions {
                    exclude: Some(vec![$exclude.into()]),
                    ..Default::default()
                });
                let input: fn(&Path) -> PathBuf = $input;
                let files = [input(root).to_string_lossy().into_owned()];

                let search =
                    FileSearch::new(&files, &config, Some(&config_path), $config_level).await;

                let FileSearch::Files(entries) = search else {
                    panic!("path search must return files");
                };
                let mut found = entries
                    .iter()
                    .filter_map(|entry| match entry {
                        FileSearchEntry::Found(path) => path
                            .file_name()
                            .map(|name| name.to_string_lossy().into_owned()),
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                found.sort();
                let expected: &[&str] = $expected;
                assert_eq!(found, expected);
            }
        };
    }

    test_path_input!(
        project_config_excludes_relative_to_config_dir,
        ConfigLevel::Project,
        "sub/skip.toml",
        ["sub/kept.toml", "sub/skip.toml"],
        |root| root.join("sub"),
        &["kept.toml"]
    );
    test_path_input!(
        user_config_excludes_relative_to_walked_dir,
        ConfigLevel::User,
        "skip.toml",
        ["sub/kept.toml", "sub/skip.toml"],
        |root| root.join("sub"),
        &["kept.toml"]
    );
    test_path_input!(
        existing_file_with_brackets_is_not_a_pattern,
        ConfigLevel::Project,
        "skip.toml",
        ["[id].toml", "i.toml"],
        |root| root.join("[id].toml"),
        &["[id].toml"]
    );
    test_path_input!(
        existing_file_in_dir_with_brackets_is_found,
        ConfigLevel::Project,
        "skip.toml",
        ["p[1]/x.toml", "p1/y.toml"],
        |root| root.join("p[1]/x.toml"),
        &["x.toml"]
    );
    test_path_input!(
        existing_dir_with_brackets_is_walked,
        ConfigLevel::Project,
        "p*/skip.toml",
        ["p[1]/x.toml", "p[1]/skip.toml", "p1/y.toml"],
        |root| root.join("p[1]"),
        &["x.toml"]
    );
    test_path_input!(
        missing_path_with_brackets_is_a_pattern,
        ConfigLevel::Project,
        "b.toml",
        ["a.toml", "b.toml", "c.toml"],
        |_| PathBuf::from("[ab].toml"),
        &["a.toml"]
    );
}
