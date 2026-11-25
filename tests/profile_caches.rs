#![cfg(target_os = "linux")]

use std::fs;
use std::path::PathBuf;

use kuizer::caches::{self, Locations};
use kuizer::catalog::CatalogConfig;
use kuizer::protect::Protected;

fn touch(path: PathBuf) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create parent dirs");
    }
    fs::write(path, b"data").expect("write file");
}

#[test]
fn finds_only_allowlisted_profile_caches() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let home = tmp.path();

    touch(home.join(".config/google-chrome/Local State"));
    touch(home.join(".config/google-chrome/Default/Preferences"));
    touch(home.join(".config/google-chrome/Default/Network/Cookies"));
    touch(home.join(".config/google-chrome/Default/GPUCache/data_0"));
    touch(home.join(".config/google-chrome/Default/Code Cache/js/a"));
    touch(home.join(".config/google-chrome/Default/IndexedDB/x"));
    touch(home.join(".cache/google-chrome/Default/Cache/Cache_Data/f_1"));

    touch(home.join(".config/discord/Local State"));
    touch(home.join(".config/discord/Cookies"));
    touch(home.join(".config/discord/Preferences"));
    touch(home.join(".config/discord/Cache/Cache_Data/f_1"));
    touch(home.join(".config/discord/Local Storage/leveldb/x"));

    let found = caches::find(
        &Locations::under(home),
        &Protected::new(Some(home)),
        &CatalogConfig {
            unknown_caches: false,
            ..CatalogConfig::default()
        },
    );
    let mut paths: Vec<PathBuf> = found.into_iter().map(|cache| cache.path).collect();
    paths.sort();

    let mut expected = vec![
        home.join(".cache/google-chrome/Default/Cache"),
        home.join(".config/discord/Cache"),
        home.join(".config/google-chrome/Default/Code Cache"),
        home.join(".config/google-chrome/Default/GPUCache"),
    ];
    expected.sort();

    assert_eq!(paths, expected);
    for path in &paths {
        let text = path.to_string_lossy();
        for forbidden in [
            "Cookies",
            "IndexedDB",
            "Local Storage",
            "Preferences",
            "Local State",
        ] {
            assert!(
                !text.contains(forbidden),
                "unexpected profile data path `{text}` containing `{forbidden}`"
            );
        }
    }
}
