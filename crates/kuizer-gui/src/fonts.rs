//! Keeps the start of the app from reading every font on the system. GPUI opens each installed
//! font before the first window, which takes seconds on a cold disk with thousands of fonts, while
//! kuizer only needs system fonts for characters its bundled fonts lack. After the window opens,
//! fontconfig names the few fonts that cover those characters, and the next start loads only them.

use std::ffi::{OsStr, OsString};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const CONFIG_VARIABLE: &str = "FONTCONFIG_FILE";
const CONFIG_NAME: &str = "fonts.conf";
const EXTENSIONS: [&str; 4] = ["ttf", "ttc", "otf", "otc"];

fn folder() -> Option<PathBuf> {
    Some(dirs::cache_dir()?.join("kuizer").join("fonts"))
}

/// @name narrowed
/// @description Runs `start`, which creates the GPUI application, with only the fonts the last run
/// picked. Without such a pick, or when the user points fontconfig at their own file, GPUI reads
/// every installed font as usual. Call it before anything starts a thread.
///
/// @example
/// let application = narrowed(Application::new);
pub fn narrowed<T>(start: impl FnOnce() -> T) -> T {
    let config = folder()
        .map(|folder| folder.join(CONFIG_NAME))
        .filter(|config| config.is_file() && std::env::var_os(CONFIG_VARIABLE).is_none());
    let Some(config) = config else {
        return start();
    };
    // SAFETY: no other thread runs yet.
    unsafe { std::env::set_var(CONFIG_VARIABLE, config) };
    let started = start();
    // SAFETY: GPUI's threads are up but idle, and removing a variable never frees its memory.
    unsafe { std::env::remove_var(CONFIG_VARIABLE) };
    started
}

/// @name refresh
/// @description Asks fontconfig which installed fonts together cover every character and saves
/// them for the next start. Does nothing when `fc-match` is missing. Run it off the UI thread.
///
/// @example
/// cx.background_spawn(async { refresh() }).detach();
pub fn refresh() {
    let Some(folder) = folder() else {
        return;
    };
    let Some(covering) = listed("fc-match", &["-s", "-f", "%{file}\\n", "sans"]) else {
        return;
    };
    let mut fonts = usable(&covering);
    if let Some(installed) = listed(
        "fc-list",
        &["-f", "%{file}\\n", ":style=Regular", "family", "file"],
    ) {
        fonts.extend(preferred(&installed));
    }
    fonts.sort();
    fonts.dedup();
    if fonts.is_empty() {
        return;
    }
    if let Err(error) = save(&folder, &fonts) {
        eprintln!("kuizer-gui: cannot save the font list: {error}");
    }
}

fn listed(program: &str, arguments: &[&str]) -> Option<Vec<u8>> {
    let output = Command::new(program)
        .args(arguments)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    output.status.success().then_some(output.stdout)
}

/// The Noto Sans fonts in regular weight or with a variable one, which GPUI tries first for each
/// script.
fn preferred(installed: &[u8]) -> Vec<PathBuf> {
    let mut fonts = usable(installed);
    fonts.retain(|path| {
        path.file_stem()
            .and_then(OsStr::to_str)
            .and_then(|name| name.strip_prefix("NotoSans"))
            .is_some_and(|rest| rest.ends_with("-Regular") || !rest.contains('-'))
    });
    fonts
}

fn usable(listed: &[u8]) -> Vec<PathBuf> {
    listed
        .split(|byte| *byte == b'\n')
        .map(|line| PathBuf::from(OsString::from_vec(line.to_vec())))
        .filter(|path| extension(path).is_some() && path.is_file())
        .collect()
}

fn extension(path: &Path) -> Option<&'static str> {
    let found = path.extension()?;
    EXTENSIONS
        .into_iter()
        .find(|known| found.eq_ignore_ascii_case(OsStr::new(known)))
}

/// Links `fonts` into a folder of their own and points the config at it. The config is replaced
/// in one step, so a start that happens meanwhile sees the old pick or the new one. The old pick
/// stays until the next change, because the running app still opens fonts through its links.
fn save(folder: &Path, fonts: &[PathBuf]) -> io::Result<()> {
    let mut hasher = DefaultHasher::new();
    fonts.hash(&mut hasher);
    let name = format!("{:016x}", hasher.finish());
    let links = folder.join(&name);
    let config = folder.join(CONFIG_NAME);
    let text = config_text(&links);
    let saved = std::fs::read(&config).unwrap_or_default();
    if links.is_dir() && saved == text {
        return Ok(());
    }
    let fresh = folder.join(format!("{name}.{}", std::process::id()));
    std::fs::create_dir_all(&fresh)?;
    for (index, font) in fonts.iter().enumerate() {
        let extension = extension(font).unwrap_or(EXTENSIONS[0]);
        std::os::unix::fs::symlink(font, fresh.join(format!("{index}.{extension}")))?;
    }
    if links.is_dir() {
        std::fs::remove_dir_all(&links)?;
    }
    std::fs::rename(&fresh, &links)?;
    let draft = folder.join(format!("{CONFIG_NAME}.{}", std::process::id()));
    std::fs::write(&draft, text)?;
    std::fs::rename(&draft, &config)?;
    for entry in std::fs::read_dir(folder)?.flatten() {
        let path = entry.path();
        let in_use = path == links || config_text(&path) == saved;
        if !in_use && entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            std::fs::remove_dir_all(path)?;
        }
    }
    Ok(())
}

fn config_text(links: &Path) -> Vec<u8> {
    let mut text = b"<?xml version=\"1.0\"?>\n<fontconfig><dir>".to_vec();
    for byte in links.as_os_str().as_bytes() {
        match byte {
            b'&' => text.extend_from_slice(b"&amp;"),
            b'<' => text.extend_from_slice(b"&lt;"),
            other => text.push(*other),
        }
    }
    text.extend_from_slice(b"</dir></fontconfig>\n");
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_pick_keeps_the_one_in_use_and_drops_older_ones() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("a & b");
        let font = |name: &str| {
            let path = dir.path().join(name);
            std::fs::write(&path, name).unwrap();
            path
        };
        let (latin, kana, web) = (font("latin.ttf"), font("kana.TTC"), font("web.woff2"));
        let listed = [&kana, &latin, &web, &dir.path().join("gone.ttf")]
            .map(|path| path.display().to_string())
            .join("\n");
        let fonts = usable(listed.as_bytes());
        assert_eq!(fonts, [kana.clone(), latin.clone()]);
        let picks = || {
            std::fs::read_dir(&folder)
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .filter(|path| path.is_dir())
                .collect::<Vec<PathBuf>>()
        };

        save(&folder, &fonts).unwrap();
        let first = picks().remove(0);
        save(&folder, std::slice::from_ref(&latin)).unwrap();
        assert!(
            first.join("0.ttc").is_file(),
            "the running app still reads it"
        );
        save(&folder, std::slice::from_ref(&kana)).unwrap();

        assert!(!first.exists());
        assert_eq!(picks().len(), 2);
        assert!(kana.is_file() && latin.is_file(), "links go, fonts stay");
        let config = std::fs::read_to_string(folder.join(CONFIG_NAME)).unwrap();
        assert!(config.contains("a &amp; b/"));
    }
}
