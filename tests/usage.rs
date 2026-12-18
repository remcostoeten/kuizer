#![cfg(unix)]

mod support;

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use support::file;
use tempfile::TempDir;

fn command(home: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_kuizer"));
    command.args(args);
    if args.contains(&"usage") {
        command.arg("--no-whole-disk");
    }
    command
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("XDG_DATA_HOME", home.join(".local/share"))
        .env("XDG_CACHE_HOME", home.join(".cache"))
        .env("XDG_STATE_HOME", home.join(".local/state"))
        .env("NO_COLOR", "1")
        .stdin(Stdio::null());
    command
}

fn kuizer(home: &Path, args: &[&str]) -> Output {
    command(home, args).output().expect("runs kuizer")
}

fn stdout(output: &Output) -> String {
    assert!(output.status.success(), "{output:?}");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn json(output: &Output) -> serde_json::Value {
    serde_json::from_str(&stdout(output)).expect("valid usage JSON")
}

fn line<'a>(text: &'a str, name: &str) -> &'a str {
    text.lines()
        .find(|line| line.contains(name))
        .unwrap_or_else(|| panic!("no {name} in:\n{text}"))
}

fn child<'a>(node: &'a serde_json::Value, name: &str) -> &'a serde_json::Value {
    node["children"]
        .as_array()
        .expect("children")
        .iter()
        .find(|child| child["name"] == name)
        .unwrap_or_else(|| panic!("no {name} in {node}"))
}

struct Fixture {
    tmp: TempDir,
    home: PathBuf,
    root: PathBuf,
}

impl Fixture {
    fn root_arg(&self) -> &str {
        self.root.to_str().expect("utf8")
    }
}

fn setup() -> Fixture {
    let tmp = TempDir::new().expect("tempdir");
    let base = fs::canonicalize(tmp.path()).expect("canonicalize");
    let home = base.join("home");
    let root = base.join("tree");
    fs::create_dir_all(&home).expect("home");
    file(&root, "media/nested/clip.bin", 3_000_000);
    file(&root, "media/cover.bin", 1_500_000);
    file(&root, "notes/todo.txt", 100);
    Fixture { tmp, home, root }
}

#[test]
fn prints_a_tree_with_shares_rollups_and_a_footer() {
    let fixture = setup();
    let args = ["usage", fixture.root_arg()];
    let text = stdout(&kuizer(&fixture.home, &args));
    assert!(line(&text, "SIZE").contains("SHARE"));
    assert!(line(&text, "tree/").contains("100.0%"));
    assert!(line(&text, "media/").contains('%'));
    assert!(line(&text, "clip.bin").contains("MiB"));
    assert!(line(&text, "other (").contains('%'));
    assert!(!text.contains("todo.txt"), "{text}");
    assert!(line(&text, "on disk").contains("3 files and 4 folders"));
    assert!(fixture.root.join("media/nested/clip.bin").exists());

    let quiet = stdout(&kuizer(&fixture.home, &["-q", "du", fixture.root_arg()]));
    assert!(quiet.contains("clip.bin"), "{quiet}");
    assert!(!quiet.contains("on disk"), "{quiet}");
}

#[test]
fn json_holds_the_totals_and_the_tree() {
    let fixture = setup();
    let args = ["--json", "usage", fixture.root_arg()];
    let report = json(&kuizer(&fixture.home, &args));
    assert_eq!(report["version"], 2);
    assert_eq!(report["command"], "usage");
    assert_eq!(report["roots"][0], fixture.root_arg());
    assert_eq!(report["files"], 3);
    assert_eq!(report["dirs"], 4);
    assert_eq!(report["cancelled"], false);
    assert!(report["issues"].as_array().expect("issues").is_empty());
    let top = &report["tree"][0];
    assert_eq!(top["allocated"], report["allocated"]);
    assert_eq!(top["apparent"], report["apparent"]);
    let clip = child(child(child(top, "media"), "nested"), "clip.bin");
    assert_eq!(clip["apparent"], 3_000_000);
    assert_eq!(clip["is_dir"], false);
}

#[test]
fn depth_and_min_size_roll_entries_into_their_folder() {
    let fixture = setup();
    let shallow = ["--json", "usage", "--depth", "1", fixture.root_arg()];
    let report = json(&kuizer(&fixture.home, &shallow));
    let media = child(&report["tree"][0], "media");
    assert!(media["children"].as_array().expect("children").is_empty());
    assert_eq!(media["other_count"], 2);
    assert_eq!(media["files"], 2);

    let large = ["usage", "--min-size", "2MB", fixture.root_arg()];
    let text = stdout(&kuizer(&fixture.home, &large));
    assert!(text.contains("clip.bin"), "{text}");
    assert!(!text.contains("cover.bin"), "{text}");

    let one = ["--json", "usage", "--limit", "1", fixture.root_arg()];
    let report = json(&kuizer(&fixture.home, &one));
    let media = child(&report["tree"][0], "media");
    assert_eq!(media["children"].as_array().expect("children").len(), 1);
    assert_eq!(media["other_count"], 1);
}

#[test]
fn apparent_shows_file_lengths() {
    let fixture = setup();
    let sparse = fixture.root.join("disk.img");
    File::create(&sparse)
        .and_then(|file| file.set_len(50_000_000))
        .expect("sparse file");
    let base = ["usage", "--min-size", "0", fixture.root_arg()];
    let allocated = stdout(&kuizer(&fixture.home, &base));
    assert!(!line(&allocated, "disk.img").contains("47.7 MiB"));

    let apparent = [&base[..], &["--apparent"][..]].concat();
    let text = stdout(&kuizer(&fixture.home, &apparent));
    assert!(line(&text, "disk.img").contains("47.7 MiB"), "{text}");
    assert!(line(&text, " apparent (").contains("on disk)"), "{text}");
}

#[test]
fn labels_protected_folders() {
    let fixture = setup();
    let config = fixture.home.join("protect.toml");
    let kept = fixture.root.join("media");
    fs::write(&config, format!("[delete]\nprotected = [{kept:?}]\n")).expect("config");
    let args = [
        "--config",
        config.to_str().expect("utf8"),
        "usage",
        fixture.root_arg(),
    ];
    let text = stdout(&kuizer(&fixture.home, &args));
    assert!(line(&text, "media/").contains("[protected]"), "{text}");
    assert!(line(&text, "nested/").contains("[protected]"), "{text}");
    assert!(!line(&text, "cover.bin").contains("[protected]"), "{text}");

    let json_args = [&["--json"][..], &args[..]].concat();
    let report = json(&kuizer(&fixture.home, &json_args));
    assert_eq!(child(&report["tree"][0], "media")["protected"], true);

    let unprotected = stdout(&kuizer(&fixture.home, &["usage", fixture.root_arg()]));
    assert!(
        !line(&unprotected, "media/").contains("[protected]"),
        "{unprotected}"
    );
}

#[test]
fn measures_the_current_directory_without_a_path() {
    let fixture = setup();
    let output = command(&fixture.home, &["--json", "usage"])
        .current_dir(fixture.root.join("media"))
        .output()
        .expect("runs kuizer");
    let report = json(&output);
    assert_eq!(
        report["roots"],
        serde_json::json!([fixture.root.join("media")])
    );
    assert_eq!(report["files"], 2);
}

#[test]
fn rejects_json_lines_and_paths_that_are_not_directories() {
    let fixture = setup();
    let lines = ["--json-lines", "usage", fixture.root_arg()];
    let output = kuizer(&fixture.home, &lines);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("--json-lines"));

    for path in [
        fixture.tmp.path().join("missing"),
        fixture.root.join("media/cover.bin"),
    ] {
        let output = kuizer(&fixture.home, &["usage", path.to_str().expect("utf8")]);
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn remove_previews_entries_inside_the_measured_folder_and_refuses_the_rest() {
    let fixture = setup();
    let media = fixture.root.join("media");
    let preview = kuizer(
        &fixture.home,
        &[
            "usage",
            fixture.root_arg(),
            "--remove",
            media.to_str().expect("utf8"),
            "--dry-run",
        ],
    );
    assert!(preview.status.success(), "{preview:?}");
    assert!(stdout(&preview).contains("Dry run, nothing was removed"));
    assert!(media.join("cover.bin").exists());

    for refused in [fixture.root.clone(), fixture.home.clone()] {
        let output = kuizer(
            &fixture.home,
            &[
                "usage",
                fixture.root_arg(),
                "--remove",
                refused.to_str().expect("utf8"),
                "-y",
            ],
        );
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        assert!(refused.exists());
    }
}
