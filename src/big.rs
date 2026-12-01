use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

use crate::config::{Config, ConfigError};
use crate::delete::{self, DeleteError, Guard, Mode, Target};
use crate::detect::{Category, Kind, RuleInfo, Safety};
use crate::platform::{self, dir::EntryKind};
use crate::protect::Protected;
use crate::scan::walk::{Companion, FileEntry, Flow, Visitor};
use crate::scan::{self, Cancel, Candidate, Issue, Usage};
use crate::source::Source;
use crate::units::{ByteSize, Idle};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BigConfig {
    pub roots: Vec<PathBuf>,
    pub min_size: ByteSize,
    pub limit: usize,
    pub downloads: bool,
    pub downloads_age: Idle,
    pub downloads_min_size: ByteSize,
}

impl Default for BigConfig {
    fn default() -> Self {
        Self {
            roots: Vec::new(),
            min_size: ByteSize(250_000_000),
            limit: 200,
            downloads: true,
            downloads_age: Idle(Duration::from_secs(90 * 86_400)),
            downloads_min_size: ByteSize(10_000_000),
        }
    }
}

impl BigConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.min_size.0 == 0 {
            return Err(ConfigError::Invalid {
                key: "big.min_size".to_owned(),
                message: "must be greater than 0".to_owned(),
            });
        }
        if self.limit == 0 {
            return Err(ConfigError::Invalid {
                key: "big.limit".to_owned(),
                message: "must be at least 1".to_owned(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FileKind {
    Video,
    Archive,
    DiskImage,
    Installer,
    Audio,
    Model,
    Other,
}

impl FileKind {
    pub const ALL: [Self; 7] = [
        Self::Video,
        Self::Archive,
        Self::DiskImage,
        Self::Installer,
        Self::Audio,
        Self::Model,
        Self::Other,
    ];

    /// @name FileKind::classify
    /// @description Classifies `path` by its last extension, ignoring ASCII case, without
    /// reading the file. A compressed tarball such as `.tar.zst` is an archive.
    ///
    /// @example
    /// assert_eq!(FileKind::classify(Path::new("talk.MKV")), FileKind::Video);
    pub fn classify(path: &Path) -> Self {
        let Some(extension) = path.extension().and_then(|extension| extension.to_str()) else {
            return Self::Other;
        };
        match extension.to_ascii_lowercase().as_str() {
            "mp4" | "mkv" | "mov" | "webm" | "avi" | "m4v" | "wmv" | "flv" | "ts" => Self::Video,
            "zip" | "tar" | "gz" | "tgz" | "xz" | "txz" | "zst" | "bz2" | "7z" | "rar" => {
                Self::Archive
            }
            "iso" | "qcow2" | "img" | "vdi" | "vmdk" | "vhd" | "vhdx" | "dmg" | "raw" => {
                Self::DiskImage
            }
            "deb" | "rpm" | "appimage" | "pkg" | "flatpak" | "snap" | "apk" | "msi" => {
                Self::Installer
            }
            "wav" | "flac" | "mp3" | "aac" | "ogg" | "m4a" | "opus" => Self::Audio,
            "gguf" | "onnx" | "safetensors" | "pt" | "pth" | "ckpt" | "tflite" | "mlmodel" => {
                Self::Model
            }
            _ => Self::Other,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Video => "Video",
            Self::Archive => "Archive",
            Self::DiskImage => "Disk image",
            Self::Installer => "Installer",
            Self::Audio => "Audio",
            Self::Model => "AI model",
            Self::Other => "Other",
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Video => "video",
            Self::Archive => "archive",
            Self::DiskImage => "disk-image",
            Self::Installer => "installer",
            Self::Audio => "audio",
            Self::Model => "model",
            Self::Other => "other",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LargeFile {
    pub path: PathBuf,
    pub size: u64,
    pub allocated: u64,
    pub identity: Option<(u64, u64)>,
    pub modified: Option<SystemTime>,
}

#[derive(Debug, Default)]
pub struct Found {
    pub files: Vec<LargeFile>,
    pub issues: Vec<Issue>,
}

struct Large {
    min_size: u64,
    found: Vec<LargeFile>,
}

impl Visitor for Large {
    fn wants_files(&self) -> bool {
        true
    }

    fn wants_stat(&self) -> bool {
        true
    }

    fn issue(&mut self, _issue: Issue) -> Flow {
        Flow::Continue
    }

    fn entry(&mut self, entry: &FileEntry<'_>) -> Flow {
        if entry.kind != EntryKind::File {
            return Flow::Continue;
        }
        let Some(stat) = entry.stat else {
            return Flow::Continue;
        };
        if stat.len < self.min_size {
            return Flow::Continue;
        }
        self.found.push(LargeFile {
            path: entry.path().into_owned(),
            size: stat.len,
            allocated: stat.allocated,
            identity: Some((stat.device, stat.inode)),
            modified: stat.modified,
        });
        Flow::Continue
    }
}

impl Companion for Large {
    fn fork(&self) -> Self {
        Self {
            min_size: self.min_size,
            found: Vec::new(),
        }
    }

    fn merge(&mut self, other: Self) {
        self.found.extend(other.found);
    }
}

/// @name find
/// @description Walks `roots` outside artifacts, excludes, and protected app data, returning
/// every regular file of at least `min_size` apparent bytes, largest first. `on_progress` gets
/// the number of files seen so far about every 100ms.
///
/// @example
/// let found = big::find(&config, &roots, 500_000_000, |_| {})?;
pub fn find(
    config: &Config,
    roots: &[PathBuf],
    min_size: u64,
    on_progress: impl FnMut(u64),
) -> Result<Found, ConfigError> {
    find_cancellable(config, roots, min_size, &Cancel::new(), on_progress)
}

/// @name find_cancellable
/// @description Like `find`, on a parallel walk with the scan's rules that lists folders without
/// sizing the artifacts it passes, and stops within one folder once `cancel` is set, returning
/// what it found so far.
///
/// @example
/// let found = big::find_cancellable(&config, &roots, min_size, &cancel, |files| show(files))?;
pub fn find_cancellable(
    config: &Config,
    roots: &[PathBuf],
    min_size: u64,
    cancel: &Cancel,
    mut on_progress: impl FnMut(u64),
) -> Result<Found, ConfigError> {
    let large = Large {
        min_size,
        found: Vec::new(),
    };
    let (walk, walked) = scan::walk_with(config, roots, cancel.clone(), large)?;
    let (issues, _) =
        scan::collect_streaming(&walk, |progress| on_progress(progress.files), |_| {});
    let mut files = walked.recv().map(|large| large.found).unwrap_or_default();
    files.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.path.cmp(&b.path)));
    Ok(Found { files, issues })
}

/// @name downloads_dir
/// @description Returns the user's Downloads folder if this platform defines one.
///
/// @example
/// if let Some(dir) = big::downloads_dir() { println!("{}", dir.display()); }
pub fn downloads_dir() -> Option<PathBuf> {
    dirs::download_dir()
}

/// @name old_downloads
/// @description Inspects direct children of `dir` and returns files or folders whose newest
/// modification time is older than `now - age` and whose size is at least `min_size`.
///
/// @example
/// let old = big::old_downloads(&dir, Duration::from_secs(90 * 86_400), 10_000_000, SystemTime::now(), &Protected::for_user());
pub fn old_downloads(
    dir: &Path,
    age: Duration,
    min_size: u64,
    now: SystemTime,
    protected: &Protected,
) -> Vec<LargeFile> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let cancel = Cancel::new();
    let mut out = Vec::new();
    for entry in entries {
        let Ok(entry) = entry else {
            continue;
        };
        let path = entry.path();
        if protected.refuses(&path) {
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        let file_type = meta.file_type();
        if file_type.is_symlink() {
            continue;
        }
        let item = if file_type.is_file() {
            let size = meta.len();
            if size < min_size {
                continue;
            }
            let Some(modified) = meta.modified().ok() else {
                continue;
            };
            LargeFile {
                path,
                size,
                allocated: platform::allocated(&meta),
                identity: platform::identity(&meta),
                modified: Some(modified),
            }
        } else if file_type.is_dir() {
            let measured = scan::measure(&path, &cancel);
            if measured.usage.allocated < min_size {
                continue;
            }
            let Some(modified) = measured.newest else {
                continue;
            };
            LargeFile {
                path,
                size: measured.usage.apparent,
                allocated: measured.usage.allocated,
                identity: measured.identity,
                modified: Some(modified),
            }
        } else {
            continue;
        };
        let Some(modified) = item.modified else {
            continue;
        };
        let older = now
            .duration_since(modified)
            .is_ok_and(|elapsed| elapsed > age);
        if older {
            out.push(item);
        }
    }
    out.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.path.cmp(&b.path)));
    out
}

/// Rule name for large folders surfaced alongside large files and old downloads.
pub const LARGE_FOLDER_RULE: &str = "large-folder";

/// @name find_all_cancellable
/// @description Walks `roots` using the high-performance single-pass usage engine (no developer
/// artifact detector overhead), returning every non-protected regular file of at least
/// `min_size` apparent bytes, optional heavy folders, issues, and walk diagnostics.
///
/// @example
/// let report = big::find_all_cancellable(&config, &roots, 250_000_000, 200, true, &cancel, |_, _| {});
pub fn find_all_cancellable(
    config: &Config,
    roots: &[PathBuf],
    min_size: u64,
    limit: usize,
    include_folders: bool,
    cancel: &Cancel,
    on_progress: impl Fn(u64, u64) + Sync,
) -> crate::usage::UsageReport {
    let usage_options = if include_folders {
        crate::usage::UsageOptions {
            max_depth: config.scan.max_depth.unwrap_or(6),
            max_children: 32,
            min_bytes: min_size.min(1_000_000),
            one_file_system: config.scan.one_file_system,
        }
    } else {
        crate::usage::UsageOptions {
            max_depth: 0,
            max_children: 0,
            min_bytes: u64::MAX,
            one_file_system: config.scan.one_file_system,
        }
    };
    crate::usage::measure_report(
        roots,
        config,
        &crate::usage::MeasureConfig {
            usage: usage_options,
            collect_large_files: true,
            collect_large_folders: include_folders,
            large_min_size: min_size,
            large_limit: limit,
        },
        cancel,
        on_progress,
    )
}

/// @name candidates
/// @description Turns large files and old downloads into review-only candidates. A path present
/// in both lists appears once, classified as `old-download`.
///
/// @example
/// let rows = big::candidates(found.files, old);
pub fn candidates(large: Vec<LargeFile>, old: Vec<LargeFile>) -> Vec<Candidate> {
    candidates_with_folders(large, old, Vec::new())
}

/// @name candidates_with_folders
/// @description Turns large files, old downloads, and large folders into review-only
/// candidates sorted largest-first. Overlapping paths appear once, preferring `old-download`
/// over `large-file` and `large-folder`.
///
/// @example
/// let rows = big::candidates_with_folders(report.large_files, old, report.large_folders);
pub fn candidates_with_folders(
    large: Vec<LargeFile>,
    old: Vec<LargeFile>,
    folders: Vec<crate::usage::LargeFolder>,
) -> Vec<Candidate> {
    let large_rule = Arc::new(RuleInfo {
        name: "large-file".to_owned(),
        category: Category::Files,
        safety: Safety::Review,
        ecosystem: "files".to_owned(),
    });
    let download_rule = Arc::new(RuleInfo {
        name: "old-download".to_owned(),
        category: Category::Files,
        safety: Safety::Review,
        ecosystem: "files".to_owned(),
    });
    let folder_rule = Arc::new(RuleInfo {
        name: LARGE_FOLDER_RULE.to_owned(),
        category: Category::Files,
        safety: Safety::Review,
        ecosystem: "files".to_owned(),
    });
    let mut seen: HashSet<PathBuf> =
        HashSet::with_capacity(old.len() + large.len() + folders.len());
    let mut combined: Vec<(Candidate, u64)> =
        Vec::with_capacity(old.len() + large.len() + folders.len());

    let mut push_file = |item: LargeFile, rule: Arc<RuleInfo>| {
        if !seen.insert(item.path.clone()) {
            return;
        }
        let sort_key = item.size.max(item.allocated);
        let kind = if item.path.is_dir() {
            Kind::Dir
        } else {
            Kind::File
        };
        combined.push((
            Candidate {
                id: 0,
                path: item.path,
                kind,
                rule,
                project: None,
                usage: Usage {
                    allocated: item.allocated,
                    apparent: item.size,
                    entries: 1,
                    partial: false,
                },
                newest: item.modified,
                identity: item.identity,
                project_last_active: None,
            },
            sort_key,
        ));
    };

    for item in old {
        push_file(item, Arc::clone(&download_rule));
    }
    for item in large {
        push_file(item, Arc::clone(&large_rule));
    }
    for folder in folders {
        if !seen.insert(folder.path.clone()) {
            continue;
        }
        let sort_key = folder.allocated.max(folder.apparent);
        let entries = folder.files + folder.dirs.saturating_sub(1);
        combined.push((
            Candidate {
                id: 0,
                path: folder.path,
                kind: Kind::Dir,
                rule: Arc::clone(&folder_rule),
                project: None,
                usage: Usage {
                    allocated: folder.allocated,
                    apparent: folder.apparent,
                    entries,
                    partial: false,
                },
                newest: folder.modified,
                identity: folder.identity,
                project_last_active: None,
            },
            sort_key,
        ));
    }

    combined.sort_by(|(a, a_key), (b, b_key)| b_key.cmp(a_key).then_with(|| a.path.cmp(&b.path)));
    combined
        .into_iter()
        .enumerate()
        .map(|(index, (mut candidate, _))| {
            candidate.id = (index + 1) as u64;
            candidate
        })
        .collect()
}

/// @name refresh_folder
/// @description Re-measures a `large-folder` candidate with `scan::measure` right before removal
/// so its apparent size, newest timestamp, and inode identity match what `big::remove` verifies.
///
/// @example
/// big::refresh_folder(&mut candidate);
pub fn refresh_folder(candidate: &mut Candidate) {
    if candidate.kind == Kind::Dir && candidate.rule.name == LARGE_FOLDER_RULE {
        let measured = scan::measure(&candidate.path, &Cancel::new());
        candidate.usage = measured.usage;
        candidate.newest = measured.newest;
        candidate.identity = measured.identity;
    }
}

/// @name remove
/// @description Moves a selected large file or old download to the trash, or previews it in
/// dry-run mode. Refuses an item that is not marked `review`, then checks the guard and refuses
/// an item whose size or modification time changed since it was listed (a folder is measured
/// again). Personal files never get deleted permanently, whatever `delete.mode` says.
///
/// @example
/// big::remove(&guard, &candidate, Mode::Trash)?;
pub fn remove(guard: &Guard, candidate: &Candidate, mode: Mode) -> Result<(), DeleteError> {
    if candidate.rule.safety != Safety::Review {
        return Err(DeleteError::Tool(
            "large files and old downloads are only removed as review items".to_owned(),
        ));
    }
    let target = Target::from(candidate);
    guard.check_target(&target)?;
    if changed_since_listed(candidate)? {
        return Err(DeleteError::Tool(
            "the file changed since it was listed".to_owned(),
        ));
    }
    delete::delete(guard, &target, Source::Big.mode(mode))
}

fn changed_since_listed(candidate: &Candidate) -> Result<bool, DeleteError> {
    let meta = fs::symlink_metadata(&candidate.path)?;
    let (size, modified) = if meta.is_dir() {
        let measured = scan::measure(&candidate.path, &Cancel::new());
        (measured.usage.apparent, measured.newest)
    } else {
        (meta.len(), meta.modified().ok())
    };
    Ok(size != candidate.usage.apparent || modified.is_none() || modified != candidate.newest)
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::io::Write;

    use super::*;

    fn sparse_file(path: &Path, size: u64) -> File {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("parent");
        }
        let file = File::create(path).expect("create");
        file.set_len(size).expect("set_len");
        file
    }

    #[test]
    fn classifies_by_extension_ignoring_case() {
        let cases = [
            ("Videos/Talk.MKV", FileKind::Video),
            ("backup.tar.gz", FileKind::Archive),
            ("backup.TAR.XZ", FileKind::Archive),
            ("backup.tar.zst", FileKind::Archive),
            ("backup.tar.bz2", FileKind::Archive),
            ("disk.img.xz", FileKind::Archive),
            ("arch.iso", FileKind::DiskImage),
            ("Tool.AppImage", FileKind::Installer),
            ("take.Flac", FileKind::Audio),
            ("llama.GGUF", FileKind::Model),
            ("core.dump", FileKind::Other),
            ("zip", FileKind::Other),
            (".zip", FileKind::Other),
        ];
        for (path, kind) in cases {
            assert_eq!(FileKind::classify(Path::new(path)), kind, "{path}");
        }
    }

    #[test]
    fn finds_large_files_outside_artifacts() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let home = fs::canonicalize(tmp.path()).expect("canonicalize");
        let video = home.join("Videos/movie.mkv");
        sparse_file(&video, 600_000_000);
        fs::create_dir_all(home.join("web/node_modules/pkg")).expect("node_modules");
        fs::write(home.join("web/package.json"), b"{}").expect("package.json");
        sparse_file(&home.join("web/node_modules/pkg/blob.bin"), 600_000_000);
        sparse_file(&home.join("Videos/small.txt"), 1024);

        let found = find(&Config::default(), &[home], 500_000_000, |_| {}).expect("find");
        assert_eq!(found.files.len(), 1);
        assert_eq!(found.files[0].path, video);
        assert_eq!(found.files[0].size, 600_000_000);
    }

    #[test]
    fn old_downloads_respect_age_and_size() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let dir = fs::canonicalize(tmp.path()).expect("canonicalize");
        let now = SystemTime::now();
        let old_time = now - Duration::from_secs(120 * 86_400);

        let old_big = dir.join("installer.iso");
        sparse_file(&old_big, 20_000_000)
            .set_modified(old_time)
            .expect("set_modified");

        let new_big = dir.join("recent.iso");
        sparse_file(&new_big, 20_000_000);

        let old_small = dir.join("note.txt");
        sparse_file(&old_small, 1024)
            .set_modified(old_time)
            .expect("set_modified");

        #[cfg(unix)]
        std::os::unix::fs::symlink(&old_big, dir.join("link.iso")).expect("symlink");

        let found = old_downloads(
            &dir,
            Duration::from_secs(90 * 86_400),
            10_000_000,
            now,
            &Protected::for_user(),
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].path, old_big);
    }

    #[test]
    fn a_path_in_both_lists_is_one_old_download() {
        let path = PathBuf::from("/tmp/Downloads/archive.tar");
        let item = LargeFile {
            path: path.clone(),
            size: 700_000_000,
            allocated: 700_000_000,
            identity: Some((1, 2)),
            modified: Some(SystemTime::UNIX_EPOCH),
        };
        let rows = candidates(vec![item.clone()], vec![item]);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].path, path);
        assert_eq!(rows[0].rule.name, "old-download");
        assert_eq!(rows[0].rule.category, Category::Files);
        assert_eq!(rows[0].rule.safety, Safety::Review);
    }

    fn listed(path: &Path) -> Candidate {
        let meta = fs::symlink_metadata(path).expect("metadata");
        let item = LargeFile {
            path: path.to_path_buf(),
            size: meta.len(),
            allocated: platform::allocated(&meta),
            identity: platform::identity(&meta),
            modified: meta.modified().ok(),
        };
        candidates(vec![item], Vec::new()).remove(0)
    }

    #[test]
    fn a_file_that_changed_since_it_was_listed_is_refused() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = fs::canonicalize(tmp.path()).expect("canonicalize");
        let kept = root.join("kept.mkv");
        let grown = root.join("grown.mkv");
        let touched = root.join("touched.mkv");
        for path in [&kept, &grown, &touched] {
            fs::write(path, b"hello").expect("write");
        }
        let rows = [listed(&kept), listed(&grown), listed(&touched)];

        let mut file = fs::OpenOptions::new()
            .append(true)
            .open(&grown)
            .expect("open append");
        file.write_all(b"!").expect("append byte");
        drop(file);
        File::options()
            .write(true)
            .open(&touched)
            .expect("open")
            .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(86_400))
            .expect("set_modified");

        let guard = Guard::new(std::slice::from_ref(&root)).with_cwd(None);
        assert!(remove(&guard, &rows[0], Mode::DryRun).is_ok());
        for row in &rows[1..] {
            assert!(matches!(
                remove(&guard, row, Mode::DryRun),
                Err(DeleteError::Tool(_))
            ));
        }

        let mut relabelled = rows[0].clone();
        relabelled.rule = Arc::new(RuleInfo {
            safety: Safety::Safe,
            ..(*relabelled.rule).clone()
        });
        assert!(matches!(
            remove(&guard, &relabelled, Mode::DryRun),
            Err(DeleteError::Tool(_))
        ));
        assert!(kept.exists() && grown.exists() && touched.exists());
    }
}
