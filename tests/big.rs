#![cfg(unix)]

use std::fs::{self, File};
use std::path::Path;
use std::process::{Command, Output, Stdio};

use tempfile::TempDir;

fn kuizer(home: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_kuizer"))
        .args(args)
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("XDG_DATA_HOME", home.join(".local/share"))
        .env("XDG_CACHE_HOME", home.join(".cache"))
        .env("XDG_STATE_HOME", home.join(".local/state"))
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .output()
        .expect("runs kuizer")
}

fn sparse_file(path: &Path, size: u64) {
    fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    let file = File::create(path).expect("create");
    file.set_len(size).expect("set_len");
}

#[test]
fn big_lists_and_never_deletes() {
    let tmp = TempDir::new().expect("tempdir");
    let home = fs::canonicalize(tmp.path())
        .expect("canonicalize")
        .join("home");
    let video = home.join("Videos/huge.mkv");
    sparse_file(&video, 600_000_000);

    let output = kuizer(&home, &["big", "--json", home.to_str().expect("utf8")]);
    assert!(output.status.success(), "{output:?}");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("valid big JSON");
    assert_eq!(report["command"], "big");
    let candidates = report["candidates"].as_array().expect("candidates");
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0]["category"], "files");
    assert_eq!(candidates[0]["safety"], "review");
    assert_eq!(candidates[0]["apparent_bytes"], 600_000_000);
    assert!(video.exists());
}

#[test]
fn clean_without_select_removes_nothing() {
    let tmp = TempDir::new().expect("tempdir");
    let home = fs::canonicalize(tmp.path())
        .expect("canonicalize")
        .join("home");
    let video = home.join("Videos/huge.mkv");
    sparse_file(&video, 600_000_000);

    let output = kuizer(
        &home,
        &["big", "--clean", "--yes", home.to_str().expect("utf8")],
    );
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Nothing selected"), "stdout: {stdout}");
    assert!(video.exists());
}

fn permanent_without_confirm(home: &Path) {
    let config = home.join(".config/kuizer/config.toml");
    fs::create_dir_all(config.parent().expect("parent")).expect("mkdir");
    fs::write(config, "[delete]\nmode = \"permanent\"\nconfirm = false\n").expect("config");
}

#[test]
fn clean_refuses_without_the_typed_count() {
    let tmp = TempDir::new().expect("tempdir");
    let home = fs::canonicalize(tmp.path())
        .expect("canonicalize")
        .join("home");
    let video = home.join("Videos/huge.mkv");
    sparse_file(&video, 600_000_000);
    permanent_without_confirm(&home);
    let root = home.to_str().expect("utf8");

    for args in [
        vec!["big", "--clean", "--select", "all", root],
        vec!["big", "--clean", "--select", "all", "--yes", root],
        vec!["big", "--clean", "--select", "all", "--count", "2", root],
    ] {
        let output = kuizer(&home, &args);
        assert!(!output.status.success(), "{args:?}: {output:?}");
        assert!(video.exists(), "{args:?}");
    }
    assert!(!home.join(".local/share/Trash").exists());
}

#[cfg(target_os = "linux")]
#[test]
fn clean_moves_selected_files_to_the_trash_even_when_permanent() {
    let tmp = TempDir::new().expect("tempdir");
    let home = fs::canonicalize(tmp.path())
        .expect("canonicalize")
        .join("home");
    let first = home.join("Videos/one.mkv");
    let second = home.join("Videos/two.mkv");
    sparse_file(&first, 600_000_000);
    sparse_file(&second, 600_000_000);
    permanent_without_confirm(&home);

    let output = kuizer(
        &home,
        &[
            "big",
            "--clean",
            "--select",
            "all",
            "--count",
            "2",
            home.to_str().expect("utf8"),
        ],
    );
    assert!(output.status.success(), "{output:?}");
    assert!(!first.exists());
    assert!(!second.exists());

    let trash_files = home.join(".local/share/Trash/files");
    assert!(trash_files.starts_with(tmp.path().canonicalize().expect("canonical")));
    let mut trashed: Vec<String> = fs::read_dir(&trash_files)
        .expect("trash files dir")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    trashed.sort();
    assert_eq!(trashed, ["one.mkv", "two.mkv"]);

    let history_out = kuizer(&home, &["history", "--json"]);
    assert!(history_out.status.success(), "{history_out:?}");
    let history: serde_json::Value =
        serde_json::from_slice(&history_out.stdout).expect("valid history JSON");
    let runs = history["runs"].as_array().expect("runs array");
    assert_eq!(runs.len(), 1);
    let deleted = runs[0]["deleted"].as_array().expect("deleted entries");
    assert_eq!(deleted.len(), 2);
    assert!(
        deleted.iter().all(|entry| entry["mode"] == "trash"),
        "{deleted:?}"
    );
}
