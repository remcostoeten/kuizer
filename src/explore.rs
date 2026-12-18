use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use crate::delete::Batch;
use crate::detect::Kind;
use crate::platform::{self, MountTable};
use crate::protect::Protected;
use crate::scan::{self, Cancel, Candidate, Usage};
use crate::usage::{self, EXPLORED, UsageNode, UsageTree};

/// Why an explorer entry may not be removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    Missing,
    Protected,
    Outside,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Missing => "it does not exist",
            Self::Protected => {
                "kuizer never removes a scanned folder, a mount point, the home folder or protected data"
            }
            Self::Outside => "kuizer only removes what lies inside the folders you measure",
        })
    }
}

/// @name removable
/// @description Builds the removal candidate for one measured entry, or `None` when it may not
/// be removed: the tree marks it protected, the protected paths refuse it, or it does not lie
/// strictly inside one of `roots`. Also returns the folder that holds it, which the delete
/// guard checks against. The candidate keeps the entry's current identity, so a folder swapped
/// for another one before removal is refused.
///
/// @example
/// let (candidate, root) = explore::removable(node, &roots, &config.delete.protected, id)?;
pub fn removable(
    node: &UsageNode,
    roots: &[PathBuf],
    protected: &[PathBuf],
    id: u64,
) -> Option<(Candidate, PathBuf)> {
    if refusal(node, roots, protected).is_some() {
        return None;
    }
    let parent = inside(&node.path, roots)?;
    Some((UsageTree::candidate_for(node, id), parent))
}

/// @name refusal
/// @description Why `removable` turns down one measured entry, or `None` when it accepts it:
/// `Protected` for an entry the tree or the protected paths guard and for a folder that holds a
/// scanned folder, `Outside` for an entry that does not lie inside one of `roots`.
///
/// @example
/// if let Some(refusal) = explore::refusal(node, &roots, &config.delete.protected) { tell(refusal); }
pub fn refusal(node: &UsageNode, roots: &[PathBuf], protected: &[PathBuf]) -> Option<Refusal> {
    if node.protected || refused(&node.path, protected) {
        return Some(Refusal::Protected);
    }
    if inside(&node.path, roots).is_some() {
        return None;
    }
    Some(if roots.iter().any(|root| root.starts_with(&node.path)) {
        Refusal::Protected
    } else {
        Refusal::Outside
    })
}

/// @name candidate_at
/// @description Measures `path` now and builds its removal candidate with the same checks as
/// `removable`, for a path typed on the command line instead of picked from a tree. A symlink
/// is removed as the link, never followed.
///
/// @example
/// let (candidate, root) = explore::candidate_at(&path, &roots, &config.delete.protected, 0)?;
pub fn candidate_at(
    path: &Path,
    roots: &[PathBuf],
    protected: &[PathBuf],
    id: u64,
) -> Result<(Candidate, PathBuf), Refusal> {
    let path = resolved(path).ok_or(Refusal::Missing)?;
    let metadata = fs::symlink_metadata(&path).map_err(|_| Refusal::Missing)?;
    if refused(&path, protected)
        || path.components().count() < 3
        || MountTable::load().is_mount_point(&path)
    {
        return Err(Refusal::Protected);
    }
    let parent = inside(&path, roots).ok_or_else(|| {
        if roots.iter().any(|root| root.starts_with(&path)) {
            Refusal::Protected
        } else {
            Refusal::Outside
        }
    })?;
    let (kind, usage, newest) = if metadata.is_dir() {
        let measured = scan::measure(&path, &Cancel::new());
        (Kind::Dir, measured.usage, measured.newest)
    } else {
        let usage = Usage {
            allocated: platform::allocated(&metadata),
            apparent: metadata.len(),
            entries: 1,
            partial: false,
        };
        (Kind::File, usage, metadata.modified().ok())
    };
    let candidate = Candidate {
        id,
        path,
        kind,
        rule: usage::usage_rule(),
        project: None,
        usage,
        newest,
        identity: platform::identity(&metadata),
        project_last_active: None,
    };
    Ok((candidate, parent))
}

/// @name refresh
/// @description Measures explorer entries in `batch` again right before their removal. The
/// large file remover refuses an entry whose size or newest change differs from what was
/// listed, and a tree measurement may be minutes old. Other candidates are left alone.
///
/// @example
/// let batches = batches.into_iter().map(explore::refresh).collect();
pub fn refresh(mut batch: Batch) -> Batch {
    for candidate in &mut batch.candidates {
        if candidate.rule.name == crate::big::LARGE_FOLDER_RULE {
            crate::big::refresh_folder(candidate);
            continue;
        }
        if candidate.rule.name != EXPLORED {
            continue;
        }
        let Ok(metadata) = fs::symlink_metadata(&candidate.path) else {
            continue;
        };
        if metadata.is_dir() {
            let measured = scan::measure(&candidate.path, &Cancel::new());
            candidate.usage.apparent = measured.usage.apparent;
            candidate.newest = measured.newest;
        } else {
            candidate.usage.apparent = metadata.len();
            candidate.newest = metadata.modified().ok();
        }
    }
    batch
}

/// @name depth_below
/// @description How many levels the deepest of `roots` sits below the walked folder that holds
/// it, so a whole-disk walk can keep as much detail under the scanned folders as a walk of the
/// scanned folders alone.
///
/// @example
/// let max_depth = UsageOptions::default().max_depth + explore::depth_below(&roots, &walked);
pub fn depth_below(roots: &[PathBuf], walked: &[PathBuf]) -> usize {
    roots
        .iter()
        .filter_map(|root| {
            walked
                .iter()
                .find(|top| root.starts_with(top))
                .map(|top| root.components().count() - top.components().count())
        })
        .max()
        .unwrap_or(0)
}

fn refused(path: &Path, protected: &[PathBuf]) -> bool {
    Protected::protects_system_path(path)
        || Protected::for_user().with_paths(protected).refuses(path)
}

fn inside(path: &Path, roots: &[PathBuf]) -> Option<PathBuf> {
    let parent = path.parent()?;
    roots
        .iter()
        .any(|root| parent.starts_with(root))
        .then(|| parent.to_path_buf())
}

fn resolved(path: &Path) -> Option<PathBuf> {
    let absolute = std::path::absolute(path).ok()?;
    let name = absolute.file_name()?;
    let parent = fs::canonicalize(absolute.parent()?).ok()?;
    Some(parent.join(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, bytes: usize) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, vec![b'x'; bytes]).unwrap();
    }

    #[test]
    fn refusal_names_why_a_measured_entry_stays() {
        let dir = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(dir.path()).unwrap();
        let root = base.join("root");
        write(&root.join("cache/blob.bin"), 4096);
        write(&base.join("outside/file.bin"), 10);
        let tree = usage::measure(
            std::slice::from_ref(&base),
            &crate::config::Config::default(),
            &usage::UsageOptions {
                min_bytes: 0,
                ..usage::UsageOptions::default()
            },
            &Cancel::new(),
            |_, _| {},
        );
        let node = |path: PathBuf| tree.roots[0].find(&path).unwrap().clone();
        let roots = vec![root.clone()];
        let protected = vec![root.join("keep")];

        assert_eq!(refusal(&node(root.join("cache")), &roots, &protected), None);
        assert!(removable(&node(root.join("cache")), &roots, &protected, 1).is_some());
        assert_eq!(
            refusal(&node(root.clone()), &roots, &protected),
            Some(Refusal::Protected)
        );
        assert_eq!(
            refusal(&node(base.join("outside")), &roots, &protected),
            Some(Refusal::Outside)
        );
        let mut kept = node(root.join("cache"));
        kept.protected = true;
        assert_eq!(refusal(&kept, &roots, &protected), Some(Refusal::Protected));
    }

    #[test]
    fn candidate_at_offers_only_entries_strictly_inside_a_root() {
        let dir = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap().join("root");
        write(&root.join("cache/blob.bin"), 4096);
        write(&root.join("keep/data.bin"), 10);
        let outside = fs::canonicalize(dir.path()).unwrap().join("outside");
        write(&outside.join("file.bin"), 10);
        let roots = vec![root.clone()];
        let protected = vec![root.join("keep")];

        let (candidate, parent) = candidate_at(&root.join("cache"), &roots, &protected, 7).unwrap();
        assert_eq!(candidate.path, root.join("cache"));
        assert_eq!(candidate.kind, Kind::Dir);
        assert_eq!(candidate.rule.name, EXPLORED);
        assert!(candidate.usage.apparent >= 4096);
        assert!(candidate.identity.is_some());
        assert_eq!(parent, root);

        let refusal = |path: &Path| candidate_at(path, &roots, &protected, 0).unwrap_err();
        assert_eq!(refusal(&root), Refusal::Protected);
        assert_eq!(refusal(&root.join("keep")), Refusal::Protected);
        assert_eq!(refusal(&outside.join("file.bin")), Refusal::Outside);
        assert_eq!(refusal(&root.join("gone")), Refusal::Missing);
    }
}
