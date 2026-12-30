use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::delete::{self, DeleteError, Guard, Mode, Target};
use crate::detect::{Category, Kind, RuleInfo, Safety};
use crate::platform;
use crate::scan::{self, Cancel, Candidate, Issue, IssueKind};

const FULL_DISK_ACCESS_MESSAGE: &str =
    "cannot read the trash; give this terminal or kuizer Full Disk Access in System Settings";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Folder {
    pub path: PathBuf,
    pub items: usize,
    pub layout: Layout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Layout {
    Freedesktop,
    Finder,
}

/// @name home_trash
/// @description Returns the current user's home trash path and layout for this platform.
///
/// @example
/// if let Some((path, layout)) = trashcan::home_trash() {
///     let folder = trashcan::inspect(&path, layout)?;
/// }
pub fn home_trash() -> Option<(PathBuf, Layout)> {
    #[cfg(target_os = "macos")]
    {
        Some((dirs::home_dir()?.join(".Trash"), Layout::Finder))
    }
    #[cfg(not(target_os = "macos"))]
    {
        Some((dirs::data_dir()?.join("Trash"), Layout::Freedesktop))
    }
}

fn issue_for(path: &Path, layout: Layout, error: &io::Error) -> Issue {
    let mut issue = Issue::from_io(path.to_path_buf(), error);
    if layout == Layout::Finder && issue.kind == IssueKind::PermissionDenied {
        issue.message = FULL_DISK_ACCESS_MESSAGE.to_owned();
    }
    issue
}

/// @name inspect
/// @description Inspects a trash directory without following symlinks and returns `Ok(Some(folder))`
/// when it contains at least one item.
///
/// @example
/// let folder = trashcan::inspect(&path, Layout::Freedesktop)?;
pub fn inspect(path: &Path, layout: Layout) -> Result<Option<Folder>, Issue> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(issue_for(path, layout, &error)),
    };
    if !metadata.file_type().is_dir() {
        return Ok(None);
    }
    let content_dir = match layout {
        Layout::Freedesktop => path.join("files"),
        Layout::Finder => path.to_path_buf(),
    };
    let entries = match fs::read_dir(&content_dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(issue_for(&content_dir, layout, &error)),
    };
    let mut items = 0usize;
    for entry in entries {
        let Ok(entry) = entry else {
            continue;
        };
        if layout == Layout::Finder && entry.file_name() == ".DS_Store" {
            continue;
        }
        items += 1;
    }
    if items == 0 {
        return Ok(None);
    }
    Ok(Some(Folder {
        path: path.to_path_buf(),
        items,
        layout,
    }))
}

/// @name entries
/// @description Measures each trash folder and builds the matching candidate rows.
///
/// @example
/// let rows = trashcan::entries(folders, &Cancel::new());
pub fn entries(folders: Vec<Folder>, cancel: &Cancel) -> Vec<(Folder, Candidate)> {
    let rule = Arc::new(RuleInfo {
        name: "trash".to_owned(),
        category: Category::Trash,
        safety: Safety::Safe,
        ecosystem: "trash".to_owned(),
    });
    folders
        .into_iter()
        .enumerate()
        .map(|(index, folder)| {
            let measured = scan::measure(&folder.path, cancel);
            let candidate = Candidate {
                id: (index + 1) as u64,
                path: folder.path.clone(),
                kind: Kind::Dir,
                rule: Arc::clone(&rule),
                project: None,
                usage: measured.usage,
                newest: measured.newest,
                identity: measured.identity,
                project_last_active: None,
            };
            (folder, candidate)
        })
        .collect()
}

/// @name roots
/// @description Returns the guard root directories for a trash folder so only children inside
/// them can ever be removed.
///
/// @example
/// let guard = Guard::new(&trashcan::roots(&folder));
pub fn roots(folder: &Folder) -> Vec<PathBuf> {
    match folder.layout {
        Layout::Freedesktop => freedesktop_roots(&folder.path, |path| path.is_dir()),
        Layout::Finder => vec![folder.path.clone()],
    }
}

fn freedesktop_roots(trash: &Path, keep: impl Fn(&Path) -> bool) -> Vec<PathBuf> {
    let mut roots = vec![trash.join("files"), trash.join("info")];
    let expunged = trash.join("expunged");
    if keep(&expunged) {
        roots.push(expunged);
    }
    roots
}

fn describes_kept_item(trash: &Path, child: &Path) -> bool {
    child.parent() == Some(trash.join("info").as_path())
        && child.extension() == Some(OsStr::new("trashinfo"))
        && child
            .file_stem()
            .is_some_and(|name| fs::symlink_metadata(trash.join("files").join(name)).is_ok())
}

/// @name remove
/// @description Permanently empties the trash folder represented by `candidate` through `guard`,
/// leaving the folder structure and `directorysizes` untouched. A symlink is unlinked and never
/// followed. The info record of an item that could not be removed stays, so it can still be
/// restored. `step` gets the entries done and in total before each one, and returning false
/// cancels, keeping the rest.
///
/// @example
/// trashcan::remove(&guard, &candidate, Mode::Permanent, &|_, _| true)?;
pub fn remove(
    guard: &Guard,
    candidate: &Candidate,
    mode: Mode,
    step: &dyn Fn(usize, usize) -> bool,
) -> Result<(), DeleteError> {
    if mode == Mode::DryRun {
        return Ok(());
    }
    let metadata = fs::symlink_metadata(&candidate.path).map_err(|_| {
        DeleteError::Tool("the trash folder changed since it was listed".to_owned())
    })?;
    if !metadata.file_type().is_dir() || platform::identity(&metadata) != candidate.identity {
        return Err(DeleteError::Tool(
            "the trash folder changed since it was listed".to_owned(),
        ));
    }
    let mut failed = 0usize;
    let mut first: Option<String> = None;
    let mut needs_root = true;

    let waiting = children(&candidate.path);
    let total = waiting.len();
    for (done, child) in waiting.into_iter().enumerate() {
        if !step(done, total) {
            return Err(DeleteError::Tool(format!(
                "cancelled, {} of {total} entries were left in the trash",
                total - done
            )));
        }
        let error = match child {
            Child::Remove(_, path, _) if describes_kept_item(&candidate.path, &path) => {
                continue;
            }
            Child::Remove(_, _, target) => match delete::delete(guard, &target, Mode::Permanent) {
                Ok(()) => continue,
                Err(error) => {
                    needs_root &= delete::elevated::needs_root(&error);
                    error.to_string()
                }
            },
            Child::Unreadable(error) => {
                needs_root &= error.kind() == io::ErrorKind::PermissionDenied;
                error.to_string()
            }
        };
        failed += 1;
        if first.is_none() {
            first = Some(error);
        }
    }

    if failed > 0 {
        let noun = if failed == 1 { "item" } else { "items" };
        let mut message = format!("{failed} {noun} could not be removed");
        if let Some(reason) = first {
            message.push_str(": ");
            message.push_str(&reason);
        }
        return Err(if needs_root {
            DeleteError::Permission(message)
        } else {
            DeleteError::Tool(message)
        });
    }

    Ok(())
}

enum Child {
    Remove(PathBuf, PathBuf, Target),
    Unreadable(io::Error),
}

/// @name leftovers
/// @description Lists what emptying the trash folder `candidate` would still remove, each with
/// the guard root it sits in, so the items a first attempt could not remove can be handed on.
///
/// @example
/// for (root, target) in trashcan::leftovers(&candidate) { request.push(&[root], &target); }
pub fn leftovers(candidate: &Candidate) -> Vec<(PathBuf, Target)> {
    children(&candidate.path)
        .into_iter()
        .filter_map(|child| match child {
            Child::Remove(root, _, target) => Some((root, target)),
            Child::Unreadable(_) => None,
        })
        .collect()
}

fn children(trash: &Path) -> Vec<Child> {
    let layout = if trash.join("files").is_dir() {
        Layout::Freedesktop
    } else {
        Layout::Finder
    };
    let target_roots = match layout {
        Layout::Freedesktop => freedesktop_roots(trash, |_| true),
        Layout::Finder => vec![trash.to_path_buf()],
    };
    let mut found = Vec::new();
    for root in target_roots {
        let entries = match fs::read_dir(&root) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => {
                found.push(Child::Unreadable(error));
                continue;
            }
        };
        let mut paths: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .filter(|entry| !(layout == Layout::Finder && entry.file_name() == ".DS_Store"))
            .map(|entry| entry.path())
            .collect();
        paths.sort();
        for child in paths {
            match fs::symlink_metadata(&child) {
                Ok(meta) => {
                    let identity = platform::identity(&meta);
                    let target = if meta.file_type().is_symlink() {
                        Target::link(child.clone(), identity)
                    } else {
                        Target::new(child.clone(), identity)
                    };
                    found.push(Child::Remove(root.clone(), child, target));
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => found.push(Child::Unreadable(error)),
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_freedesktop_trash(root: &Path) -> PathBuf {
        let trash = root.join("Trash");
        fs::create_dir_all(trash.join("files/dir")).expect("files/dir");
        fs::create_dir_all(trash.join("info")).expect("info");
        fs::write(trash.join("files/a.txt"), b"hello").expect("a.txt");
        fs::write(trash.join("files/dir/b"), b"world").expect("dir/b");
        fs::write(trash.join("info/a.txt.trashinfo"), b"[Trash Info]\n").expect("a.trashinfo");
        fs::write(trash.join("info/dir.trashinfo"), b"[Trash Info]\n").expect("dir.trashinfo");
        fs::write(trash.join("directorysizes"), b"0 0 dir\n").expect("directorysizes");
        trash
    }

    #[test]
    fn inspects_a_freedesktop_trash() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let trash = make_freedesktop_trash(tmp.path());
        let folder = inspect(&trash, Layout::Freedesktop)
            .expect("inspect")
            .expect("non-empty");
        assert_eq!(folder.items, 2);
        assert_eq!(folder.layout, Layout::Freedesktop);

        let empty = tmp.path().join("EmptyTrash");
        fs::create_dir_all(empty.join("files")).expect("empty files");
        assert_eq!(inspect(&empty, Layout::Freedesktop).expect("empty"), None);

        #[cfg(unix)]
        {
            let link = tmp.path().join("LinkTrash");
            std::os::unix::fs::symlink(&trash, &link).expect("symlink");
            assert!(
                inspect(&link, Layout::Freedesktop)
                    .expect("symlink")
                    .is_none()
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn remove_empties_files_info_and_expunged_and_never_follows_links() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let base = fs::canonicalize(tmp.path()).expect("canonicalize");
        let outside = base.join("outside.txt");
        fs::write(&outside, b"keep me").expect("outside");

        let trash = make_freedesktop_trash(&base);
        let link = trash.join("files/outside-link");
        std::os::unix::fs::symlink(&outside, &link).expect("symlink");
        let record = trash.join("info/outside-link.trashinfo");
        fs::write(&record, b"[Trash Info]\n").expect("outside-link.trashinfo");
        fs::create_dir_all(trash.join("expunged/95674160/pkg")).expect("expunged");
        fs::write(trash.join("expunged/95674160/pkg/index.js"), b"stuck").expect("stuck");

        let folder = inspect(&trash, Layout::Freedesktop)
            .expect("inspect")
            .expect("folder");
        let rows = entries(vec![folder.clone()], &Cancel::new());
        let candidate = &rows[0].1;
        let guard = Guard::new(&roots(&folder)).with_cwd(None);

        remove(&guard, candidate, Mode::Trash, &|_, _| true).expect("empties the trash");

        assert_eq!(fs::read_dir(trash.join("files")).expect("files").count(), 0);
        assert_eq!(fs::read_dir(trash.join("info")).expect("info").count(), 0);
        assert_eq!(fs::read(&outside).expect("outside"), b"keep me");
        assert!(trash.join("directorysizes").exists());
        assert_eq!(
            fs::read_dir(trash.join("expunged"))
                .expect("expunged")
                .count(),
            0
        );
    }

    #[test]
    fn remove_refuses_a_swapped_folder() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let base = fs::canonicalize(tmp.path()).expect("canonicalize");
        let trash = make_freedesktop_trash(&base);
        let folder = inspect(&trash, Layout::Freedesktop)
            .expect("inspect")
            .expect("folder");
        let mut rows = entries(vec![folder.clone()], &Cancel::new());
        rows[0].1.identity = Some((0, 0));
        let guard = Guard::new(&roots(&folder)).with_cwd(None);

        let err =
            remove(&guard, &rows[0].1, Mode::Permanent, &|_, _| true).expect_err("swapped folder");
        assert!(err.to_string().contains("changed"), "unexpected: {err}");
        assert!(trash.join("files/a.txt").exists());
    }

    #[test]
    fn a_cancelled_emptying_keeps_the_rest() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let base = fs::canonicalize(tmp.path()).expect("canonicalize");
        let trash = make_freedesktop_trash(&base);
        let folder = inspect(&trash, Layout::Freedesktop)
            .expect("inspect")
            .expect("folder");
        let rows = entries(vec![folder.clone()], &Cancel::new());
        let guard = Guard::new(&roots(&folder)).with_cwd(None);

        let err = remove(&guard, &rows[0].1, Mode::Permanent, &|_, _| {
            trash.join("files/a.txt").exists()
        })
        .expect_err("cancelled");

        assert!(err.to_string().contains("cancelled"), "unexpected: {err}");
        assert!(trash.join("files/dir/b").exists());
        assert!(trash.join("info/dir.trashinfo").exists());
    }
}
