//! Relative `$XDG_*_HOME` paths are ignored, which is reported to the user.

use std::process::Command;

/// Formats a file, and returns how often `variable` is reported as ignored.
fn count_warnings(variable: &str, value: &str) -> usize {
    let temp_dir = tempfile::tempdir().unwrap();
    std::fs::write(temp_dir.path().join("test.toml"), "key = 1\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_tombi"))
        .args(["format", "--offline", "test.toml"])
        .current_dir(temp_dir.path())
        .env("HOME", temp_dir.path())
        .env_remove("TOMBI_CACHE_HOME")
        .env_remove("XDG_CACHE_HOME")
        .env_remove("XDG_CONFIG_HOME")
        .env(variable, value)
        .output()
        .unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(output.status.success(), "{stderr}");

    stderr.matches(&format!("${variable} is ignored")).count()
}

#[test]
fn warns_about_relative_xdg_cache_home() {
    assert_eq!(count_warnings("XDG_CACHE_HOME", "relative"), 1);
}

#[test]
fn warns_about_relative_xdg_config_home() {
    assert_eq!(count_warnings("XDG_CONFIG_HOME", "relative"), 1);
}

#[test]
fn does_not_warn_about_empty_or_absolute_xdg_homes() {
    let absolute = tempfile::tempdir().unwrap();
    for variable in ["XDG_CACHE_HOME", "XDG_CONFIG_HOME"] {
        for value in ["", absolute.path().to_str().unwrap()] {
            assert_eq!(count_warnings(variable, value), 0, "{variable}={value:?}");
        }
    }
}
