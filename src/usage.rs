use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread;

use crossbeam_channel::{Receiver, Sender, unbounded};
use serde::{Deserialize, Serialize};

use crate::config::{Config, Excludes};
use crate::detect::{Category, Kind, Match, RuleInfo, Safety};
use crate::platform::dir::{Buffer, Dir, Stat};
use crate::platform::{self, MountTable};
use crate::protect::Protected;
use crate::scan::{self, Cancel, Candidate, Issue, IssueKind, Usage};

const MAX_THREADS: usize = 32;
const MAX_ISSUES: usize = 500;
const PROGRESS_EVERY: u64 = 256;
const LINK_SHARDS: usize = 16;

type LinkSet = HashSet<(u64, u64)>;

/// How much of the measured tree [`measure`] keeps. Everything it drops still counts in the
/// totals of the nearest kept folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsageOptions {
    pub max_depth: usize,
    pub max_children: usize,
    pub min_bytes: u64,
    pub one_file_system: bool,
}

impl Default for UsageOptions {
    fn default() -> Self {
        Self {
            max_depth: 5,
            max_children: 32,
            min_bytes: 1_000_000,
            one_file_system: true,
        }
    }
}

/// One folder or file of a usage tree. Totals cover the whole subtree, the node itself
/// included. `other_bytes` and `other_count` hold the direct children that are not kept as
/// nodes: smaller than `min_bytes`, past `max_children`, or below `max_depth`. A `protected`
/// node is view-only: a scan root, a mount point, the home folder or protected data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsageNode {
    pub path: PathBuf,
    pub name: String,
    pub allocated: u64,
    pub apparent: u64,
    pub files: u64,
    pub dirs: u64,
    pub is_dir: bool,
    pub protected: bool,
    pub other_bytes: u64,
    pub other_count: u64,
    pub children: Vec<UsageNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageTree {
    pub roots: Vec<UsageNode>,
    pub total_allocated: u64,
    pub total_apparent: u64,
    pub total_files: u64,
    pub total_dirs: u64,
    pub issues: Vec<Issue>,
    pub cancelled: bool,
}

impl PartialEq for UsageTree {
    fn eq(&self, other: &Self) -> bool {
        self.roots == other.roots
            && self.total_allocated == other.total_allocated
            && self.total_apparent == other.total_apparent
            && self.total_files == other.total_files
            && self.total_dirs == other.total_dirs
            && self.cancelled == other.cancelled
            && self.issues.len() == other.issues.len()
            && self
                .issues
                .iter()
                .zip(&other.issues)
                .all(|(a, b)| a.path == b.path && a.kind == b.kind && a.message == b.message)
    }
}

impl Eq for UsageTree {}

fn by_size(a: &UsageNode, b: &UsageNode) -> std::cmp::Ordering {
    b.allocated
        .cmp(&a.allocated)
        .then_with(|| a.name.cmp(&b.name))
}

fn name_of(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.to_string_lossy().into_owned(),
        |name| name.to_string_lossy().into_owned(),
    )
}

impl UsageNode {
    fn file(path: PathBuf, allocated: u64, apparent: u64) -> Self {
        Self {
            name: name_of(&path),
            path,
            allocated,
            apparent,
            files: 1,
            dirs: 0,
            is_dir: false,
            protected: false,
            other_bytes: 0,
            other_count: 0,
            children: Vec::new(),
        }
    }

    /// @name UsageNode::find
    /// @description Returns the node at `path` in this subtree, walking down the kept
    /// children by path prefix. `None` when the path lies outside this node or was rolled up
    /// into an "other" slice.
    ///
    /// @example
    /// let opened = tree.roots[0].find(&selected).unwrap_or(&tree.roots[0]);
    pub fn find(&self, path: &Path) -> Option<&UsageNode> {
        if !path.starts_with(&self.path) {
            return None;
        }
        let mut node = self;
        while node.path != path {
            node = node
                .children
                .iter()
                .find(|child| path.starts_with(&child.path))?;
        }
        Some(node)
    }

    /// @name UsageNode::drop_path
    /// @description Removes the kept descendant at `path`, after it was deleted, and subtracts
    /// its bytes and counts from every node between it and this one. Returns the allocated
    /// bytes it freed, or `None` when no kept descendant sits at `path`.
    ///
    /// @example
    /// if let Some(freed) = root.drop_path(&deleted) { status.freed += freed; }
    pub fn drop_path(&mut self, path: &Path) -> Option<u64> {
        self.take(path).map(|removed| removed.allocated)
    }

    fn take(&mut self, path: &Path) -> Option<UsageNode> {
        if path == self.path || !path.starts_with(&self.path) {
            return None;
        }
        let index = self
            .children
            .iter()
            .position(|child| path.starts_with(&child.path))?;
        let removed = if self.children[index].path == path {
            self.children.remove(index)
        } else {
            self.children[index].take(path)?
        };
        self.subtract(&removed);
        Some(removed)
    }

    fn subtract(&mut self, removed: &UsageNode) {
        self.allocated = self.allocated.saturating_sub(removed.allocated);
        self.apparent = self.apparent.saturating_sub(removed.apparent);
        self.files = self.files.saturating_sub(removed.files);
        self.dirs = self.dirs.saturating_sub(removed.dirs);
    }
}

fn usage_rule() -> Match {
    static RULE: OnceLock<Match> = OnceLock::new();
    Arc::clone(RULE.get_or_init(|| {
        Arc::new(RuleInfo {
            name: "disk-usage".to_owned(),
            category: Category::Files,
            safety: Safety::Review,
            ecosystem: "files".to_owned(),
        })
    }))
}

impl UsageTree {
    /// @name UsageTree::drop_paths
    /// @description Removes every deleted path from the tree, roots included, and subtracts
    /// what each one held from its ancestors and from the tree totals. Paths that are not kept
    /// nodes are ignored.
    ///
    /// @example
    /// tree.drop_paths(&report.removed.iter().map(|item| item.path.clone()).collect());
    pub fn drop_paths(&mut self, paths: &HashSet<PathBuf>) {
        for path in paths {
            let removed = match self.roots.iter().position(|root| root.path == *path) {
                Some(index) => Some(self.roots.remove(index)),
                None => self.roots.iter_mut().find_map(|root| root.take(path)),
            };
            if let Some(removed) = removed {
                self.total_allocated = self.total_allocated.saturating_sub(removed.allocated);
                self.total_apparent = self.total_apparent.saturating_sub(removed.apparent);
                self.total_files = self.total_files.saturating_sub(removed.files);
                self.total_dirs = self.total_dirs.saturating_sub(removed.dirs);
            }
        }
    }

    /// @name UsageTree::candidate_for
    /// @description Builds a review candidate for `node` with its current `lstat` identity and
    /// modification time, so a frontend can hand a folder or file from the explorer to
    /// `delete::run`, whose guard revalidates it. Protected nodes still get a candidate; the
    /// guard refuses them.
    ///
    /// @example
    /// let candidate = UsageTree::candidate_for(node, next_id);
    pub fn candidate_for(node: &UsageNode, id: u64) -> Candidate {
        let metadata = fs::symlink_metadata(&node.path).ok();
        let entries = if node.is_dir {
            node.files + node.dirs.saturating_sub(1)
        } else {
            1
        };
        Candidate {
            id,
            path: node.path.clone(),
            kind: if node.is_dir { Kind::Dir } else { Kind::File },
            rule: usage_rule(),
            project: None,
            usage: Usage {
                allocated: node.allocated,
                apparent: node.apparent,
                entries,
                partial: false,
            },
            newest: metadata
                .as_ref()
                .and_then(|metadata| metadata.modified().ok()),
            identity: metadata.as_ref().and_then(platform::identity),
            project_last_active: None,
        }
    }
}

#[derive(Default)]
struct Building {
    allocated: u64,
    apparent: u64,
    files: u64,
    dirs: u64,
    other_bytes: u64,
    other_count: u64,
    children: Vec<UsageNode>,
}

impl Building {
    fn other(&mut self, allocated: u64) {
        self.other_bytes += allocated;
        self.other_count += 1;
    }

    fn fold(&mut self, keep: usize) {
        if self.children.len() <= keep {
            return;
        }
        self.children.sort_unstable_by(by_size);
        for dropped in self.children.drain(keep..) {
            self.other_bytes += dropped.allocated;
            self.other_count += 1;
        }
    }

    fn spill(&mut self, max_children: usize) {
        if self.children.len() > max_children.saturating_mul(2) {
            self.fold(max_children);
        }
    }

    fn merge(&mut self, mut local: Building, max_children: usize) {
        self.allocated += local.allocated;
        self.apparent += local.apparent;
        self.files += local.files;
        self.dirs += local.dirs;
        self.other_bytes += local.other_bytes;
        self.other_count += local.other_count;
        self.children.append(&mut local.children);
        self.spill(max_children);
    }
}

enum Parent {
    Root(usize),
    Dir(Arc<Pending>),
}

struct Pending {
    path: PathBuf,
    depth: usize,
    device: u64,
    parent: Parent,
    outstanding: AtomicUsize,
    state: Mutex<Building>,
}

impl Pending {
    fn new(path: PathBuf, stat: &Stat, depth: usize, parent: Parent) -> Self {
        Self {
            path,
            depth,
            device: stat.device,
            parent,
            outstanding: AtomicUsize::new(1),
            state: Mutex::new(Building {
                allocated: stat.allocated,
                apparent: stat.len,
                dirs: 1,
                ..Building::default()
            }),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Building> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

enum Message {
    Dir(Arc<Pending>),
    Stop,
}

#[derive(Default)]
struct Scratch {
    buffer: Buffer,
    names: Vec<u8>,
    ranges: Vec<(usize, usize)>,
    local: Building,
    dirs: u64,
    bytes: u64,
}

struct ViewOnly {
    protected: Protected,
    anchors: Vec<PathBuf>,
}

impl ViewOnly {
    fn covers(&self, path: &Path, mounts: &MountTable) -> bool {
        path.components().count() < 3
            || Protected::protects_system_path(path)
            || self.anchors.iter().any(|anchor| anchor.starts_with(path))
            || mounts.is_mount_point(path)
            || self.protected.refuses(path)
    }
}

struct Engine<'a, F> {
    options: &'a UsageOptions,
    config: &'a Config,
    excludes: Excludes,
    mounts: MountTable,
    view_only: ViewOnly,
    cancel: &'a Cancel,
    on_progress: F,
    threads: usize,
    links: Box<[Mutex<LinkSet>]>,
    issues: Mutex<Vec<Issue>>,
    issue_count: AtomicUsize,
    dirs_seen: AtomicU64,
    bytes_seen: AtomicU64,
    pending: AtomicUsize,
    sender: Sender<Message>,
    receiver: Receiver<Message>,
    results: Mutex<Vec<Option<UsageNode>>>,
}

impl<F: Fn(u64, u64) + Sync> Engine<'_, F> {
    fn issue(&self, issue: Issue) {
        if self.issue_count.fetch_add(1, Ordering::Relaxed) < MAX_ISSUES {
            self.issues
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(issue);
        }
    }

    fn first_link(&self, key: (u64, u64)) -> bool {
        self.links[(key.1 as usize) % LINK_SHARDS]
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key)
    }

    fn excluded_mount(&self, path: &Path) -> bool {
        self.config
            .scan
            .excluded_mounts
            .iter()
            .any(|mount| path.starts_with(mount))
            || self.mounts.fs_type(path).is_some_and(|fs_type| {
                self.config
                    .scan
                    .excluded_fs_types
                    .iter()
                    .any(|excluded| excluded == fs_type)
            })
    }

    fn excluded(&self, dir: &Path, name: &OsStr) -> bool {
        self.excludes.name(name)
            || (self.excludes.matches_paths() && self.excludes.full_path(&dir.join(name)))
    }

    fn skips_dir(&self, path: &Path, stat: &Stat, device: u64) -> bool {
        if self
            .config
            .scan
            .excluded_mounts
            .iter()
            .any(|mount| mount == path)
        {
            return true;
        }
        if stat.device == device {
            return false;
        }
        let other_filesystem = self.options.one_file_system;
        if other_filesystem || self.excluded_mount(path) {
            self.issue(Issue {
                path: path.to_path_buf(),
                kind: IssueKind::SkippedMount,
                message: if other_filesystem {
                    "on another filesystem".to_owned()
                } else {
                    "on an excluded mount or filesystem type".to_owned()
                },
            });
            return true;
        }
        false
    }

    fn flush(&self, scratch: &mut Scratch) {
        let dirs = std::mem::take(&mut scratch.dirs);
        let bytes = std::mem::take(&mut scratch.bytes);
        (self.on_progress)(
            self.dirs_seen.fetch_add(dirs, Ordering::Relaxed) + dirs,
            self.bytes_seen.fetch_add(bytes, Ordering::Relaxed) + bytes,
        );
    }

    fn spawn(&self, parent: &Arc<Pending>, path: PathBuf, stat: &Stat, stack: &mut Vec<Message>) {
        self.pending.fetch_add(1, Ordering::Relaxed);
        parent.outstanding.fetch_add(1, Ordering::Relaxed);
        let child = Arc::new(Pending::new(
            path,
            stat,
            parent.depth + 1,
            Parent::Dir(Arc::clone(parent)),
        ));
        if self.sender.len() < self.threads {
            let _ = self.sender.send(Message::Dir(child));
        } else {
            stack.push(Message::Dir(child));
        }
    }

    fn list(&self, pending: Arc<Pending>, scratch: &mut Scratch, stack: &mut Vec<Message>) {
        if !self.cancel.is_cancelled() {
            match Dir::open(&pending.path, pending.depth == 0) {
                Err(error) => self.issue(Issue::from_io(pending.path.clone(), &error)),
                Ok(dir) => self.read(&pending, &dir, scratch, stack),
            }
        }
        scratch.dirs += 1;
        if scratch.dirs >= PROGRESS_EVERY {
            self.flush(scratch);
        }
        pending.lock().merge(
            std::mem::take(&mut scratch.local),
            self.options.max_children,
        );
        self.complete(pending);
    }

    fn read(
        &self,
        pending: &Arc<Pending>,
        dir: &Dir,
        scratch: &mut Scratch,
        stack: &mut Vec<Message>,
    ) {
        let Scratch {
            buffer,
            names,
            ranges,
            local,
            bytes,
            ..
        } = scratch;
        names.clear();
        ranges.clear();
        let read = dir.read(buffer, |name, _, _| {
            let start = names.len();
            names.extend_from_slice(name.as_bytes());
            ranges.push((start, names.len()));
        });
        if let Err(error) = read {
            self.issue(Issue::from_io(pending.path.clone(), &error));
        }
        let keeps = pending.depth < self.options.max_depth;
        for (start, end) in ranges.iter() {
            let name = OsStr::from_bytes(&names[*start..*end]);
            if self.excluded(&pending.path, name) {
                continue;
            }
            let stat = match dir.stat_at(name) {
                Ok(stat) => stat,
                Err(error) => {
                    self.issue(Issue::from_io(pending.path.join(name), &error));
                    continue;
                }
            };
            if stat.kind.is_dir() {
                let path = pending.path.join(name);
                if !self.skips_dir(&path, &stat, pending.device) {
                    *bytes += stat.allocated;
                    self.spawn(pending, path, &stat, stack);
                }
                continue;
            }
            local.files += 1;
            let first = stat.shared_inode().is_none_or(|key| self.first_link(key));
            let (allocated, apparent) = if first {
                (stat.allocated, stat.len)
            } else {
                (0, 0)
            };
            local.allocated += allocated;
            local.apparent += apparent;
            *bytes += allocated;
            if keeps && first && allocated >= self.options.min_bytes {
                local.children.push(UsageNode::file(
                    pending.path.join(name),
                    allocated,
                    apparent,
                ));
                local.spill(self.options.max_children);
            } else {
                local.other(allocated);
            }
        }
    }

    fn finish(&self, pending: &Pending) -> UsageNode {
        let mut state = std::mem::take(&mut *pending.lock());
        state.fold(self.options.max_children);
        state.children.sort_unstable_by(by_size);
        for child in &mut state.children {
            child.protected = self.view_only.covers(&child.path, &self.mounts);
        }
        UsageNode {
            path: pending.path.clone(),
            name: name_of(&pending.path),
            allocated: state.allocated,
            apparent: state.apparent,
            files: state.files,
            dirs: state.dirs,
            is_dir: true,
            protected: matches!(pending.parent, Parent::Root(_)),
            other_bytes: state.other_bytes,
            other_count: state.other_count,
            children: state.children,
        }
    }

    fn adopt(&self, parent: &Pending, node: UsageNode) {
        let mut state = parent.lock();
        state.allocated += node.allocated;
        state.apparent += node.apparent;
        state.files += node.files;
        state.dirs += node.dirs;
        if parent.depth < self.options.max_depth && node.allocated >= self.options.min_bytes {
            state.children.push(node);
            state.spill(self.options.max_children);
        } else {
            state.other(node.allocated);
        }
    }

    fn complete(&self, mut pending: Arc<Pending>) {
        loop {
            if pending.outstanding.fetch_sub(1, Ordering::AcqRel) != 1 {
                return;
            }
            let node = self.finish(&pending);
            let next = match &pending.parent {
                Parent::Root(slot) => {
                    self.results.lock().unwrap_or_else(PoisonError::into_inner)[*slot] = Some(node);
                    return;
                }
                Parent::Dir(parent) => {
                    self.adopt(parent, node);
                    Arc::clone(parent)
                }
            };
            pending = next;
        }
    }

    fn work(&self) {
        let mut scratch = Scratch::default();
        let mut stack = Vec::new();
        loop {
            let message = match stack.pop() {
                Some(message) => message,
                None => match self.receiver.recv() {
                    Ok(message) => message,
                    Err(_) => break,
                },
            };
            let Message::Dir(pending) = message else {
                break;
            };
            self.list(pending, &mut scratch, &mut stack);
            if self.pending.fetch_sub(1, Ordering::AcqRel) == 1 {
                for _ in 0..self.threads {
                    let _ = self.sender.send(Message::Stop);
                }
            }
        }
        self.flush(&mut scratch);
    }

    fn root(&self, slot: usize, root: &Path) -> Option<Arc<Pending>> {
        let stat = match fs::symlink_metadata(root) {
            Ok(metadata) => Stat::from_metadata(&metadata),
            Err(error) => {
                self.issue(Issue::from_io(root.to_path_buf(), &error));
                return None;
            }
        };
        if self.excluded_mount(root) {
            self.issue(Issue {
                path: root.to_path_buf(),
                kind: IssueKind::SkippedMount,
                message: "root is on an excluded mount or filesystem type".to_owned(),
            });
            return None;
        }
        if stat.kind.is_dir() {
            return Some(Arc::new(Pending::new(
                root.to_path_buf(),
                &stat,
                0,
                Parent::Root(slot),
            )));
        }
        let mut node = UsageNode::file(root.to_path_buf(), stat.allocated, stat.len);
        node.protected = true;
        self.results.lock().unwrap_or_else(PoisonError::into_inner)[slot] = Some(node);
        None
    }
}

/// @name measure
/// @description Measures where the disk space under `roots` sits and returns it as a tree of
/// folders and files, largest first, for a treemap or a drill-down explorer. Walks on up to 32
/// threads, never follows symlinks, counts hard links once, honors `scan.exclude`, excluded
/// mounts and filesystem types, and stays on one filesystem when `one_file_system` is set.
/// Protected folders are measured too and marked view-only. Small, numerous and deep entries
/// are rolled up into their parent's totals and "other" slice, so memory stays bounded.
/// `on_progress` gets the folders and bytes seen so far, from any worker thread. A cancelled
/// measurement returns the partial tree with `cancelled` set.
///
/// @example
/// let tree = usage::measure(&[home], &config, &UsageOptions::default(), &cancel, |dirs, bytes| {
///     progress.store(dirs, bytes);
/// });
pub fn measure(
    roots: &[PathBuf],
    config: &Config,
    options: &UsageOptions,
    cancel: &Cancel,
    on_progress: impl Fn(u64, u64) + Sync,
) -> UsageTree {
    let roots = scan::normalize_roots(roots);
    let threads = scan::scan_threads(config, &roots).clamp(1, MAX_THREADS);
    let excludes = config
        .excludes()
        .unwrap_or_else(|_| Excludes::usable(&config.scan.exclude, &[]));
    let mut anchors: Vec<PathBuf> = dirs::home_dir().into_iter().collect();
    anchors.extend(platform::home_dir());
    let (sender, receiver) = unbounded();
    let engine = Engine {
        options,
        config,
        excludes,
        mounts: MountTable::load(),
        view_only: ViewOnly {
            protected: Protected::for_user().with_paths(&config.delete.protected),
            anchors,
        },
        cancel,
        on_progress,
        threads,
        links: (0..LINK_SHARDS)
            .map(|_| Mutex::new(HashSet::new()))
            .collect(),
        issues: Mutex::new(Vec::new()),
        issue_count: AtomicUsize::new(0),
        dirs_seen: AtomicU64::new(0),
        bytes_seen: AtomicU64::new(0),
        pending: AtomicUsize::new(0),
        sender,
        receiver,
        results: Mutex::new(vec![None; roots.len()]),
    };
    let seeds: Vec<Arc<Pending>> = roots
        .iter()
        .enumerate()
        .filter_map(|(slot, root)| engine.root(slot, root))
        .collect();
    if !seeds.is_empty() {
        engine.pending.store(seeds.len(), Ordering::Release);
        for seed in seeds {
            let _ = engine.sender.send(Message::Dir(seed));
        }
        thread::scope(|scope| {
            for index in 1..threads {
                let spawned = thread::Builder::new()
                    .name(format!("kuizer-usage-{index}"))
                    .spawn_scoped(scope, || engine.work());
                if spawned.is_err() {
                    break;
                }
            }
            engine.work();
        });
    }
    let Engine {
        results, issues, ..
    } = engine;
    let roots: Vec<UsageNode> = results
        .into_inner()
        .unwrap_or_else(PoisonError::into_inner)
        .into_iter()
        .flatten()
        .collect();
    UsageTree {
        total_allocated: roots.iter().map(|root| root.allocated).sum(),
        total_apparent: roots.iter().map(|root| root.apparent).sum(),
        total_files: roots.iter().map(|root| root.files).sum(),
        total_dirs: roots.iter().map(|root| root.dirs).sum(),
        roots,
        issues: issues.into_inner().unwrap_or_else(PoisonError::into_inner),
        cancelled: cancel.is_cancelled(),
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::{MetadataExt, symlink};

    use super::*;
    use crate::delete::Guard;

    fn write(path: &Path, bytes: usize) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, vec![b'x'; bytes]).unwrap();
    }

    fn by_std_fs(path: &Path) -> (u64, u64, u64, u64) {
        let root = fs::symlink_metadata(path).unwrap();
        let mut seen = HashSet::new();
        let (mut allocated, mut apparent, mut files, mut dirs) =
            (root.blocks() * 512, root.len(), 0, 1);
        let mut stack = vec![path.to_path_buf()];
        while let Some(dir) = stack.pop() {
            for entry in fs::read_dir(&dir).unwrap() {
                let entry = entry.unwrap();
                let metadata = fs::symlink_metadata(entry.path()).unwrap();
                if metadata.is_dir() {
                    dirs += 1;
                    stack.push(entry.path());
                } else {
                    files += 1;
                    if metadata.nlink() > 1 && !seen.insert((metadata.dev(), metadata.ino())) {
                        continue;
                    }
                }
                allocated += metadata.blocks() * 512;
                apparent += metadata.len();
            }
        }
        (allocated, apparent, files, dirs)
    }

    fn totals(node: &UsageNode) -> (u64, u64, u64, u64) {
        (node.allocated, node.apparent, node.files, node.dirs)
    }

    fn run(root: &Path, options: &UsageOptions, config: &Config) -> UsageTree {
        measure(
            &[root.to_path_buf()],
            config,
            options,
            &Cancel::new(),
            |_, _| {},
        )
    }

    fn all_kept() -> UsageOptions {
        UsageOptions {
            max_depth: 16,
            max_children: 1024,
            min_bytes: 0,
            one_file_system: true,
        }
    }

    #[test]
    fn measures_nested_tree_and_rolls_up_beyond_max_depth() {
        let tmp = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        write(&root.join("a/b/c/d/deep.bin"), 70_000);
        write(&root.join("a/b/mid.bin"), 9_000);
        write(&root.join("a/top.bin"), 3_000);
        write(&root.join("e/f/g.bin"), 120_000);
        let mut config = Config::default();
        config.scan.size_threads = 4;
        let options = UsageOptions {
            max_depth: 1,
            ..all_kept()
        };
        let tree = run(&root, &options, &config);
        assert!(!tree.cancelled);
        let top = &tree.roots[0];
        assert_eq!(totals(top), by_std_fs(&root));
        assert_eq!(tree.total_allocated, top.allocated);
        let a = top.find(&root.join("a")).unwrap();
        assert_eq!(totals(a), by_std_fs(&root.join("a")));
        assert!(a.children.is_empty());
        assert_eq!(a.other_count, 2);
        assert!(top.find(&root.join("a/b")).is_none());
        let deeper = run(&root, &all_kept(), &config);
        assert_eq!(
            totals(deeper.roots[0].find(&root.join("a/b/c")).unwrap()),
            by_std_fs(&root.join("a/b/c"))
        );
    }

    #[test]
    fn prunes_small_children_into_other_without_losing_totals() {
        let tmp = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        for index in 0..5 {
            write(
                &root.join(format!("big{index}.bin")),
                200_000 + index * 10_000,
            );
        }
        for index in 0..40 {
            write(&root.join(format!("small/{index}.txt")), 10);
            write(&root.join(format!("tiny{index}.txt")), 10);
        }
        let options = UsageOptions {
            max_children: 2,
            min_bytes: 150_000,
            ..all_kept()
        };
        let tree = run(&root, &options, &Config::default());
        let top = &tree.roots[0];
        assert_eq!(totals(top), by_std_fs(&root));
        let names: Vec<&str> = top
            .children
            .iter()
            .map(|child| child.name.as_str())
            .collect();
        assert_eq!(names, ["big4.bin", "big3.bin"]);
        assert_eq!(top.other_count, 3 + 40 + 1);
        let own = fs::symlink_metadata(&root).unwrap().blocks() * 512;
        let kept: u64 = top.children.iter().map(|child| child.allocated).sum();
        assert_eq!(own + kept + top.other_bytes, top.allocated);
    }

    #[test]
    fn never_follows_symlinks_and_deduplicates_hardlinks() {
        let tmp = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        write(&root.join("store/blob.bin"), 300_000);
        fs::create_dir_all(root.join("app")).unwrap();
        fs::hard_link(root.join("store/blob.bin"), root.join("app/blob.bin")).unwrap();
        symlink(&root, root.join("app/loop")).unwrap();
        let outside = tempfile::tempdir().unwrap();
        write(&outside.path().join("huge.bin"), 500_000);
        symlink(outside.path(), root.join("app/elsewhere")).unwrap();
        let tree = run(&root, &all_kept(), &Config::default());
        let top = &tree.roots[0];
        assert_eq!(totals(top), by_std_fs(&root));
        assert_eq!(top.files, 4);
        assert_eq!(top.dirs, 3);
        let blob = fs::metadata(root.join("store/blob.bin")).unwrap().blocks() * 512;
        let linked = top.find(&root.join("store")).unwrap().allocated
            + top.find(&root.join("app")).unwrap().allocated;
        let dirs: u64 = ["store", "app"]
            .iter()
            .map(|dir| fs::symlink_metadata(root.join(dir)).unwrap().blocks() * 512)
            .sum();
        let links: u64 = ["app/loop", "app/elsewhere"]
            .iter()
            .map(|link| fs::symlink_metadata(root.join(link)).unwrap().blocks() * 512)
            .sum();
        assert_eq!(linked, dirs + blob + links);
    }

    #[test]
    fn marks_protected_and_root_nodes_non_deletable() {
        let tmp = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        write(&root.join("keep/data.bin"), 50_000);
        write(&root.join("free/data.bin"), 50_000);
        let mut config = Config::default();
        config.delete.protected = vec![root.join("keep")];
        let tree = run(&root, &all_kept(), &config);
        let top = &tree.roots[0];
        assert!(top.protected);
        let keep = top.find(&root.join("keep")).unwrap();
        assert!(keep.protected);
        assert!(keep.find(&root.join("keep/data.bin")).unwrap().protected);
        let free = top.find(&root.join("free")).unwrap();
        assert!(!free.protected);
        let candidate = UsageTree::candidate_for(free, 7);
        assert_eq!(candidate.kind, Kind::Dir);
        assert_eq!(candidate.rule.safety, Safety::Review);
        assert_eq!(candidate.rule.category, Category::Files);
        assert_eq!(candidate.usage.entries, 1);
        let guard =
            Guard::new(std::slice::from_ref(&root)).with_protected(&config.delete.protected);
        assert!(guard.check(&candidate.path, candidate.identity).is_ok());
        let kept = UsageTree::candidate_for(keep, 8);
        assert!(guard.check(&kept.path, kept.identity).is_err());
    }

    #[test]
    fn drop_paths_updates_ancestor_totals_and_removes_node() {
        let tmp = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        write(&root.join("a/b/c.bin"), 80_000);
        write(&root.join("a/d.bin"), 20_000);
        let mut tree = run(&root, &all_kept(), &Config::default());
        let before = tree.clone();
        let removed = totals(tree.roots[0].find(&root.join("a/b")).unwrap());
        let a_before = totals(tree.roots[0].find(&root.join("a")).unwrap());
        tree.drop_paths(&HashSet::from([root.join("a/b"), root.join("missing")]));
        let top = &tree.roots[0];
        assert!(top.find(&root.join("a/b")).is_none());
        assert!(top.find(&root.join("a/b/c.bin")).is_none());
        let a = top.find(&root.join("a")).unwrap();
        assert_eq!(a.allocated, a_before.0 - removed.0);
        assert_eq!(a.files, a_before.2 - removed.2);
        assert_eq!(a.dirs, a_before.3 - removed.3);
        assert_eq!(tree.total_allocated, before.total_allocated - removed.0);
        assert_eq!(tree.total_files, before.total_files - 1);
        assert_eq!(top.allocated, before.roots[0].allocated - removed.0);
        let mut again = tree.clone();
        assert_eq!(
            again.roots[0].drop_path(&root.join("a/d.bin")),
            Some(a.children[0].allocated)
        );
        assert_eq!(again.roots[0].drop_path(&root), None);
    }

    #[test]
    fn respects_cancellation() {
        let tmp = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        for index in 0..20 {
            write(&root.join(format!("{index}/file.bin")), 10_000);
        }
        let cancel = Cancel::new();
        cancel.cancel();
        let tree = measure(
            std::slice::from_ref(&root),
            &Config::default(),
            &all_kept(),
            &cancel,
            |_, _| {},
        );
        assert!(tree.cancelled);
        assert_eq!(tree.roots.len(), 1);
        assert_eq!(tree.total_files, 0);
        assert!(tree.roots[0].children.is_empty());
    }
}
