use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::{App, Load, Overlay};
use crate::delete::{Batch, Mode};
use crate::explore::{self, Refusal};
use crate::output::display_path;
use crate::source::Source;
use crate::units::ByteSize;
use crate::usage::{UsageNode, UsageTree};

pub const LOCKED: &str = "only an administrator may open this folder, so its size is not counted";

#[derive(Debug, Default)]
pub struct DiskList {
    pub load: Load,
    pub dirs: u64,
    pub bytes: u64,
    pub tree: Option<UsageTree>,
    pub roots: Vec<PathBuf>,
    pub protected: Vec<PathBuf>,
    pub folder: Option<PathBuf>,
    pub problem: Option<String>,
    pub rows: Vec<usize>,
    pub cursor: usize,
    pub removing: Option<PathBuf>,
}

#[derive(Debug)]
pub struct Removed {
    pub path: PathBuf,
    pub mode: Mode,
    pub bytes: u64,
    pub result: Result<(), String>,
    pub history_error: Option<String>,
}

pub fn refusal_text(refusal: Refusal) -> &'static str {
    match refusal {
        Refusal::Protected => {
            "protected, kuizer never removes a scanned folder, a mount point, the home folder or protected data"
        }
        Refusal::Outside => {
            "outside the scanned folders, kuizer only removes what lies inside the folders you scanned"
        }
        Refusal::Missing => "gone, it no longer exists",
    }
}

fn find<'a>(tree: &'a UsageTree, path: &Path) -> Option<&'a UsageNode> {
    tree.roots.iter().find_map(|root| root.find(path))
}

impl DiskList {
    fn single_root(&self) -> Option<&Path> {
        let tree = self.tree.as_ref()?;
        (tree.roots.len() == 1).then(|| tree.roots[0].path.as_path())
    }

    pub fn level(&self) -> Option<&UsageNode> {
        let tree = self.tree.as_ref()?;
        match self.folder.as_deref().and_then(|folder| find(tree, folder)) {
            Some(node) => Some(node),
            None if tree.roots.len() == 1 => tree.roots.first(),
            None => None,
        }
    }

    pub fn children(&self) -> &[UsageNode] {
        match (self.level(), &self.tree) {
            (Some(node), _) => &node.children,
            (None, Some(tree)) => &tree.roots,
            (None, None) => &[],
        }
    }

    pub fn current(&self) -> Option<&UsageNode> {
        self.children().get(*self.rows.get(self.cursor)?)
    }

    pub fn nested(&self) -> bool {
        self.folder.is_some()
    }

    fn settle_folder(&mut self) {
        let Some(tree) = self.tree.as_ref() else {
            self.folder = None;
            return;
        };
        let top = self.single_root();
        self.folder = self.folder.as_deref().and_then(|folder| {
            folder
                .ancestors()
                .find(|path| find(tree, path).is_some_and(|node| node.is_dir))
                .filter(|path| Some(*path) != top)
                .map(Path::to_path_buf)
        });
    }
}

impl App {
    pub fn set_disk(&mut self, tree: UsageTree, roots: Vec<PathBuf>) {
        let list = &mut self.disk;
        list.load = Load::Done;
        list.problem = None;
        list.folder = match roots.as_slice() {
            [root] => Some(root.clone()),
            _ => None,
        };
        list.tree = Some(tree);
        list.roots = roots;
        list.cursor = 0;
        self.rebuild_disk();
    }

    pub fn disk_failed(&mut self, problem: String) {
        self.disk.load = Load::Done;
        self.disk.problem = Some(problem);
    }

    pub(super) fn rebuild_disk(&mut self) {
        let needle = self.filter.to_lowercase();
        let list = &mut self.disk;
        list.settle_folder();
        let rows: Vec<usize> = list
            .children()
            .iter()
            .enumerate()
            .filter(|(_, node)| needle.is_empty() || node.name.to_lowercase().contains(&needle))
            .map(|(index, _)| index)
            .collect();
        list.rows = rows;
        list.cursor = list.cursor.min(list.rows.len().saturating_sub(1));
    }

    fn show_disk_folder(&mut self, folder: Option<PathBuf>, cursor_on: Option<&Path>) {
        self.disk.folder = folder;
        self.disk.cursor = 0;
        if !self.filter.is_empty() {
            self.set_filter(String::new());
        }
        self.rebuild_disk();
        let list = &self.disk;
        let children = list.children();
        if let Some(position) = cursor_on.and_then(|path| {
            list.rows
                .iter()
                .position(|&index| children[index].path == path)
        }) {
            self.disk.cursor = position;
        }
    }

    pub fn open_disk_folder(&mut self) {
        let Some(node) = self.disk.current() else {
            return;
        };
        if node.unreadable() {
            self.message = Some(format!("{}: {LOCKED}", node.name));
            return;
        }
        if !node.is_dir {
            self.message = Some(format!("{} is a file, not a folder", node.name));
            return;
        }
        if node.children.is_empty() {
            self.message = Some(format!(
                "{} holds nothing big enough to list on its own",
                node.name
            ));
            return;
        }
        let path = node.path.clone();
        self.show_disk_folder(Some(path), None);
    }

    pub fn disk_up(&mut self) {
        let Some(folder) = self.disk.folder.clone() else {
            self.message = Some("already at the top of the disk".to_owned());
            return;
        };
        let parent = folder.parent().map(Path::to_path_buf).filter(|parent| {
            self.disk
                .tree
                .as_ref()
                .is_some_and(|tree| find(tree, parent).is_some())
        });
        self.show_disk_folder(parent, Some(&folder));
    }

    pub fn ask_remove(&mut self) {
        if self.disk.removing.is_some() {
            self.message = Some("wait until the running removal finishes".to_owned());
            return;
        }
        let Some(node) = self.disk.current() else {
            self.message = Some("nothing to remove".to_owned());
            return;
        };
        let list = &self.disk;
        if let Some(refusal) = explore::refusal(node, &list.roots, &list.protected) {
            self.message = Some(format!("{} is {}", node.name, refusal_text(refusal)));
            return;
        }
        self.overlay = Overlay::Remove {
            path: node.path.clone(),
            bytes: node.allocated,
            confirm: false,
        };
    }

    pub fn toggle_remove_focus(&mut self) {
        if let Overlay::Remove { confirm, .. } = &mut self.overlay {
            *confirm = !*confirm;
        }
    }

    pub fn answer_remove(&mut self) -> Option<Batch> {
        let Overlay::Remove { path, confirm, .. } =
            std::mem::replace(&mut self.overlay, Overlay::None)
        else {
            return None;
        };
        if !confirm || self.disk.removing.is_some() {
            return None;
        }
        let list = &self.disk;
        let node = list.tree.as_ref().and_then(|tree| find(tree, &path))?;
        let Some((candidate, root)) = explore::removable(node, &list.roots, &list.protected, 0)
        else {
            self.message = Some(format!(
                "{} is {}",
                node.name,
                refusal_text(
                    explore::refusal(node, &list.roots, &list.protected)
                        .unwrap_or(Refusal::Protected)
                )
            ));
            return None;
        };
        self.message = Some(if Source::Big.mode(self.mode) == Mode::Trash {
            format!("moving {} to the trash…", node.name)
        } else {
            format!("deleting {}…", node.name)
        });
        self.disk.removing = Some(path);
        Some(Batch {
            source: Source::Big,
            roots: vec![root],
            candidates: vec![candidate],
        })
    }

    pub fn remove_done(&mut self, done: Removed) {
        self.disk.removing = None;
        let shown = display_path(&done.path);
        let mut message = match done.result {
            Ok(()) => {
                if let Some(tree) = self.disk.tree.as_mut() {
                    tree.drop_paths(&HashSet::from([done.path]));
                }
                match done.mode {
                    Mode::Permanent => self.freed += done.bytes,
                    Mode::Trash => self.trashed += done.bytes,
                    Mode::DryRun => {}
                }
                if done.mode != Mode::DryRun {
                    self.history.stale = true;
                }
                let what = match done.mode {
                    Mode::Trash => "moved to the trash",
                    Mode::Permanent => "deleted",
                    Mode::DryRun => "would be removed",
                };
                format!("{shown} ({}) {what}", ByteSize(done.bytes))
            }
            Err(error) => format!("could not remove {shown}: {error}"),
        };
        if let Some(error) = done.history_error {
            message.push_str(&format!("; history: {error}"));
        }
        self.message = Some(message);
        self.rebuild_disk();
        if self.overlay == Overlay::Quit && self.unfinished() == 0 {
            self.overlay = Overlay::None;
            self.message = Some(format!("removal finished, {} quits", self.quit_key()));
        }
    }

    pub fn remove_unavailable(&mut self) {
        self.disk.removing = None;
        self.message = Some("remove worker unavailable, nothing was removed".to_owned());
    }
}
