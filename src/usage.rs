use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs;
use std::hash::{BuildHasherDefault, Hasher};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};

use crate::big::LargeFile;
use crate::config::{Config, Excludes};
use crate::detect::{Category, Kind, Match, RuleInfo, Safety};
use crate::platform::dir::{Buffer, Dir, EntryKind, Stat};
use crate::platform::{self, MountTable};
use crate::protect::Protected;
use crate::scan::pool::{Local, Queue};
use crate::scan::{self, Cancel, Candidate, Issue, IssueKind, Usage};

const MAX_THREADS: usize = 32;
const MAX_ISSUES: usize = 500;
const PROGRESS_EVERY: u64 = 256;
const LINK_SHARDS: usize = 64;

#[derive(Default)]
struct Fx(u64);

impl Hasher for Fx {
    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.write_u64(u64::from(*byte));
        }
    }

    fn write_u64(&mut self, value: u64) {
        self.0 = (self.0.rotate_left(5) ^ value).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

type LinkSet = HashSet<(u64, u64), BuildHasherDefault<Fx>>;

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

/// Configuration for a unified single-pass [`measure_report`] walk that simultaneously computes
/// disk usage, large files, large folders, and walk diagnostics without walking the tree twice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeasureConfig {
    pub usage: UsageOptions,
    pub collect_large_files: bool,
    pub collect_large_folders: bool,
    pub large_min_size: u64,
    pub large_limit: usize,
}

impl Default for MeasureConfig {
    fn default() -> Self {
        Self {
            usage: UsageOptions::default(),
            collect_large_files: false,
            collect_large_folders: false,
            large_min_size: 250_000_000,
            large_limit: 200,
        }
    }
}

/// Performance and integrity counters captured during a single-pass filesystem walk.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WalkDiagnostics {
    pub elapsed: Duration,
    pub threads: usize,
    pub dirs_visited: u64,
    pub files_visited: u64,
    pub symlinks_skipped: u64,
    pub hardlinks_deduped: u64,
    pub hardlinks_saved_bytes: u64,
    pub excluded_entries: u64,
    pub skipped_mounts: u64,
    pub permission_denied: u64,
    pub io_errors: u64,
}

impl WalkDiagnostics {
    fn merge(&mut self, other: &Self) {
        self.dirs_visited += other.dirs_visited;
        self.files_visited += other.files_visited;
        self.symlinks_skipped += other.symlinks_skipped;
        self.hardlinks_deduped += other.hardlinks_deduped;
        self.hardlinks_saved_bytes += other.hardlinks_saved_bytes;
        self.excluded_entries += other.excluded_entries;
        self.skipped_mounts += other.skipped_mounts;
        self.permission_denied += other.permission_denied;
        self.io_errors += other.io_errors;
    }

    pub fn dirs_per_sec(&self) -> u64 {
        let secs = self.elapsed.as_secs_f64();
        if secs <= 0.0 {
            self.dirs_visited
        } else {
            (self.dirs_visited as f64 / secs) as u64
        }
    }

    pub fn files_per_sec(&self) -> u64 {
        let secs = self.elapsed.as_secs_f64();
        if secs <= 0.0 {
            self.files_visited
        } else {
            (self.files_visited as f64 / secs) as u64
        }
    }

    pub fn total_issues(&self) -> u64 {
        self.skipped_mounts + self.permission_denied + self.io_errors
    }
}

/// A non-protected folder holding a large share of disk space, discovered directly from the
/// single-pass usage walk so heavy folders made of many smaller files are surfaced too.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LargeFolder {
    pub path: PathBuf,
    pub allocated: u64,
    pub apparent: u64,
    pub files: u64,
    pub dirs: u64,
    pub modified: Option<SystemTime>,
    pub identity: Option<(u64, u64)>,
}

/// Full output of a unified [`measure_report`] pass.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageReport {
    pub tree: UsageTree,
    pub large_files: Vec<LargeFile>,
    pub large_folders: Vec<LargeFolder>,
    pub diagnostics: WalkDiagnostics,
}

/// One folder or file of a usage tree. Totals cover the whole subtree, the node itself
/// included. `other_bytes` and `other_count` hold the direct children that are not kept as
/// nodes: smaller than `min_bytes`, past `max_children`, or below `max_depth`. A `protected`
/// node is view-only: a scan root, a mount point, the home folder or protected data. `locked`
/// counts the folders in the subtree, the node itself included, that the walk was not allowed
/// to open, so their contents are missing from the totals.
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
    #[serde(default)]
    pub locked: u64,
    #[serde(default)]
    pub newest: Option<SystemTime>,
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

fn newer(a: Option<SystemTime>, b: Option<SystemTime>) -> Option<SystemTime> {
    match (a, b) {
        (Some(x), Some(y)) => Some(x.max(y)),
        (Some(x), None) | (None, Some(x)) => Some(x),
        (None, None) => None,
    }
}

fn name_of(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.to_string_lossy().into_owned(),
        |name| name.to_string_lossy().into_owned(),
    )
}

impl UsageNode {
    fn file(path: PathBuf, allocated: u64, apparent: u64, modified: Option<SystemTime>) -> Self {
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
            locked: 0,
            newest: modified,
            children: Vec::new(),
        }
    }

    /// @name UsageNode::unreadable
    /// @description Whether this is a folder the walk was not allowed to open, so none of its
    /// contents are counted. A folder that opened but holds such a folder is not unreadable
    /// itself; its `locked` count says how many it holds.
    ///
    /// @example
    /// if node.unreadable() { label.push_str(" [needs root]"); }
    pub const fn unreadable(&self) -> bool {
        self.is_dir && self.dirs == 1 && self.locked == 1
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
        self.locked = self.locked.saturating_sub(removed.locked);
    }
}

/// The rule name [`UsageTree::candidate_for`] gives disk explorer entries.
pub const EXPLORED: &str = "disk-usage";

pub(crate) fn usage_rule() -> Match {
    static RULE: OnceLock<Match> = OnceLock::new();
    Arc::clone(RULE.get_or_init(|| {
        Arc::new(RuleInfo {
            name: EXPLORED.to_owned(),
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
            newest: node.newest.or_else(|| {
                metadata
                    .as_ref()
                    .and_then(|metadata| metadata.modified().ok())
            }),
            identity: metadata.as_ref().and_then(platform::identity),
            project_last_active: None,
        }
    }

    /// @name UsageTree::large_folders
    /// @description Extracts the largest non-protected folders of at least `min_bytes` from this
    /// tree, drilling past wrapper folders whose space mostly lives inside deeper large
    /// subfolders so each entry points directly at where the space sits.
    ///
    /// @example
    /// let folders = tree.large_folders(250_000_000, 50);
    pub fn large_folders(&self, min_bytes: u64, limit: usize) -> Vec<LargeFolder> {
        let mut out = Vec::new();
        for root in &self.roots {
            collect_large_folders(root, min_bytes, &mut out);
        }
        finish_large_folders(out, limit)
    }

    /// @name UsageTree::large_folders_within
    /// @description Like [`UsageTree::large_folders`], but only inside `within`, for a tree
    /// measured from higher up than the folders the user chose, such as the whole disk.
    ///
    /// @example
    /// let folders = tree.large_folders_within(&roots, 250_000_000, 50);
    pub fn large_folders_within(
        &self,
        within: &[PathBuf],
        min_bytes: u64,
        limit: usize,
    ) -> Vec<LargeFolder> {
        let mut out = Vec::new();
        for path in within {
            if let Some(node) = self.roots.iter().find_map(|root| root.find(path)) {
                collect_large_folders(node, min_bytes, &mut out);
            }
        }
        finish_large_folders(out, limit)
    }
}

fn finish_large_folders(mut out: Vec<LargeFolder>, limit: usize) -> Vec<LargeFolder> {
    out.sort_unstable_by(|a, b| {
        b.allocated
            .cmp(&a.allocated)
            .then_with(|| a.path.cmp(&b.path))
    });
    out.truncate(limit);
    for folder in &mut out {
        folder.identity = fs::symlink_metadata(&folder.path)
            .ok()
            .and_then(|meta| platform::identity(&meta));
    }
    out
}

fn collect_large_folders(node: &UsageNode, min_bytes: u64, out: &mut Vec<LargeFolder>) {
    if !node.is_dir || node.allocated < min_bytes {
        return;
    }
    let heavy_children: Vec<&UsageNode> = node
        .children
        .iter()
        .filter(|child| child.is_dir && child.allocated >= min_bytes)
        .collect();
    if node.protected {
        for child in heavy_children {
            collect_large_folders(child, min_bytes, out);
        }
        return;
    }
    let child_bytes: u64 = heavy_children.iter().map(|child| child.allocated).sum();
    let has_cleanable_child = heavy_children.iter().any(|child| !child.protected);
    if has_cleanable_child && child_bytes.saturating_mul(10) >= node.allocated.saturating_mul(7) {
        for child in heavy_children {
            collect_large_folders(child, min_bytes, out);
        }
    } else {
        // Avoid duplicating folders whose space is almost entirely held by direct large files
        // already reported individually as `large-file` items.
        let large_file_bytes: u64 = node
            .children
            .iter()
            .filter(|child| !child.is_dir && child.apparent.max(child.allocated) >= min_bytes)
            .map(|child| child.allocated)
            .sum();
        if large_file_bytes.saturating_mul(100) >= node.allocated.saturating_mul(85) {
            return;
        }
        out.push(LargeFolder {
            path: node.path.clone(),
            allocated: node.allocated,
            apparent: node.apparent,
            files: node.files,
            dirs: node.dirs,
            modified: node.newest,
            identity: None,
        });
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
    locked: u64,
    newest: Option<SystemTime>,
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
        self.locked += local.locked;
        self.newest = newer(self.newest, local.newest);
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
    own_allocated: u64,
    own_apparent: u64,
    own_modified: Option<SystemTime>,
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
            own_allocated: stat.allocated,
            own_apparent: stat.len,
            own_modified: stat.modified,
            parent,
            outstanding: AtomicUsize::new(1),
            state: Mutex::new(Building::default()),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Building> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

struct DirEntry {
    start: usize,
    end: usize,
    inode: u64,
}

#[derive(Default)]
struct Scratch {
    buffer: Buffer,
    names: Vec<u8>,
    entries: Vec<DirEntry>,
    local: Building,
    large_files: Vec<LargeFile>,
    diag: WalkDiagnostics,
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
    options: &'a MeasureConfig,
    nested_roots: Vec<PathBuf>,
    config: &'a Config,
    excludes: Excludes,
    mounts: MountTable,
    view_only: ViewOnly,
    cancel: &'a Cancel,
    on_progress: F,
    links: Box<[Mutex<LinkSet>]>,
    issues: Mutex<Vec<Issue>>,
    issue_count: AtomicUsize,
    dirs_seen: AtomicU64,
    bytes_seen: AtomicU64,
    queue: Queue<Arc<Pending>>,
    results: Mutex<Vec<Option<UsageNode>>>,
    large_files: Mutex<Vec<LargeFile>>,
    diagnostics: Mutex<WalkDiagnostics>,
}

impl<F: Fn(u64, u64) + Sync> Engine<'_, F> {
    fn issue(&self, issue: Issue, diag: Option<&mut WalkDiagnostics>) {
        if let Some(diag) = diag {
            match issue.kind {
                IssueKind::PermissionDenied => diag.permission_denied += 1,
                IssueKind::SkippedMount => diag.skipped_mounts += 1,
                IssueKind::Vanished
                | IssueKind::Io
                | IssueKind::InvalidRoot
                | IssueKind::Protected => diag.io_errors += 1,
            }
        }
        if self.issue_count.fetch_add(1, Ordering::Relaxed) < MAX_ISSUES {
            self.issues
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(issue);
        }
    }

    fn first_link(&self, key: (u64, u64)) -> bool {
        self.links[(key.1 as usize) & (LINK_SHARDS - 1)]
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

    fn skips_dir(&self, path: &Path, stat: &Stat, device: u64, diag: &mut WalkDiagnostics) -> bool {
        if self
            .config
            .scan
            .excluded_mounts
            .iter()
            .any(|mount| mount == path)
        {
            diag.excluded_entries += 1;
            return true;
        }
        if stat.device == device {
            return false;
        }
        if self.nested_roots.iter().any(|root| root == path) {
            return true;
        }
        let other_filesystem = self.options.usage.one_file_system;
        if other_filesystem || self.excluded_mount(path) {
            self.issue(
                Issue {
                    path: path.to_path_buf(),
                    kind: IssueKind::SkippedMount,
                    message: if other_filesystem {
                        "on another filesystem".to_owned()
                    } else {
                        "on an excluded mount or filesystem type".to_owned()
                    },
                },
                Some(diag),
            );
            return true;
        }
        false
    }

    fn flush(&self, scratch: &mut Scratch) {
        let dirs = std::mem::take(&mut scratch.dirs);
        let bytes = std::mem::take(&mut scratch.bytes);
        if dirs == 0 && bytes == 0 {
            return;
        }
        (self.on_progress)(
            self.dirs_seen.fetch_add(dirs, Ordering::Relaxed) + dirs,
            self.bytes_seen.fetch_add(bytes, Ordering::Relaxed) + bytes,
        );
    }

    fn spawn(
        &self,
        parent: &Arc<Pending>,
        path: PathBuf,
        stat: &Stat,
        local: &mut Local<'_, Arc<Pending>>,
    ) {
        parent.outstanding.fetch_add(1, Ordering::Relaxed);
        let child = Arc::new(Pending::new(
            path,
            stat,
            parent.depth + 1,
            Parent::Dir(Arc::clone(parent)),
        ));
        local.push(child);
    }

    fn list(
        &self,
        pending: Arc<Pending>,
        scratch: &mut Scratch,
        local_queue: &mut Local<'_, Arc<Pending>>,
    ) {
        let spawned = if !self.cancel.is_cancelled() {
            match Dir::open(&pending.path, pending.depth == 0) {
                Err(error) => {
                    if error.kind() == std::io::ErrorKind::PermissionDenied {
                        scratch.local.locked += 1;
                    }
                    self.issue(
                        Issue::from_io(pending.path.clone(), &error),
                        Some(&mut scratch.diag),
                    );
                    0
                }
                Ok(dir) => self.read(&pending, &dir, scratch, local_queue),
            }
        } else {
            0
        };
        scratch.dirs += 1;
        scratch.diag.dirs_visited += 1;
        if scratch.dirs >= PROGRESS_EVERY {
            self.flush(scratch);
        }
        let built = std::mem::take(&mut scratch.local);
        if spawned == 0 {
            // Leaf fast-path: no child holds a reference to `pending`, so skip locking
            // `pending.state` and decrementing `pending.outstanding` completely.
            let node = self.finish_building(&pending, built);
            self.deliver(&pending.parent, node);
        } else {
            pending.lock().merge(built, self.options.usage.max_children);
            self.complete(pending);
        }
    }

    fn read(
        &self,
        pending: &Arc<Pending>,
        dir: &Dir,
        scratch: &mut Scratch,
        local_queue: &mut Local<'_, Arc<Pending>>,
    ) -> usize {
        let Scratch {
            buffer,
            names,
            entries,
            local,
            large_files,
            diag,
            bytes,
            ..
        } = scratch;
        names.clear();
        entries.clear();
        let read = dir.read(buffer, |name, _, inode| {
            if self.excluded(&pending.path, name) {
                diag.excluded_entries += 1;
                return;
            }
            let start = names.len();
            names.extend_from_slice(name.as_bytes());
            entries.push(DirEntry {
                start,
                end: names.len(),
                inode,
            });
        });
        if let Err(error) = read {
            self.issue(Issue::from_io(pending.path.clone(), &error), Some(diag));
        }
        if entries.len() > 1 {
            entries.sort_unstable_by_key(|entry| entry.inode);
        }
        let keeps = pending.depth < self.options.usage.max_depth;
        let max_children = self.options.usage.max_children;
        let min_bytes = self.options.usage.min_bytes;
        let collect_large = self.options.collect_large_files;
        let large_min_size = self.options.large_min_size;
        let mut spawned = 0usize;

        for entry in entries.iter() {
            let name = OsStr::from_bytes(&names[entry.start..entry.end]);
            let stat = match dir.stat_at(name) {
                Ok(stat) => stat,
                Err(error) => {
                    self.issue(Issue::from_io(pending.path.join(name), &error), Some(diag));
                    continue;
                }
            };
            if stat.kind.is_dir() {
                let path = pending.path.join(name);
                if !self.skips_dir(&path, &stat, pending.device, diag) {
                    *bytes += stat.allocated;
                    self.spawn(pending, path, &stat, local_queue);
                    spawned += 1;
                }
                continue;
            }
            if stat.kind == EntryKind::Symlink {
                diag.symlinks_skipped += 1;
            }
            local.files += 1;
            diag.files_visited += 1;
            let first = stat.shared_inode().is_none_or(|key| self.first_link(key));
            let (allocated, apparent) = if first {
                (stat.allocated, stat.len)
            } else {
                diag.hardlinks_deduped += 1;
                diag.hardlinks_saved_bytes += stat.allocated;
                (0, 0)
            };
            local.allocated += allocated;
            local.apparent += apparent;
            local.newest = newer(local.newest, stat.modified);
            *bytes += allocated;

            let mut joined_path: Option<PathBuf> = None;
            if collect_large && first && stat.kind == EntryKind::File && stat.len >= large_min_size
            {
                let path = pending.path.join(name);
                if !self.view_only.protected.refuses(&path) {
                    large_files.push(LargeFile {
                        path: path.clone(),
                        size: stat.len,
                        allocated: stat.allocated,
                        identity: Some((stat.device, stat.inode)),
                        modified: stat.modified,
                    });
                }
                joined_path = Some(path);
            }

            if keeps && first && allocated >= min_bytes {
                let path = joined_path.unwrap_or_else(|| pending.path.join(name));
                local
                    .children
                    .push(UsageNode::file(path, allocated, apparent, stat.modified));
                local.spill(max_children);
            } else {
                local.other(allocated);
            }
        }
        spawned
    }

    fn finish_building(&self, pending: &Pending, mut state: Building) -> UsageNode {
        state.allocated += pending.own_allocated;
        state.apparent += pending.own_apparent;
        state.dirs += 1;
        state.newest = newer(state.newest, pending.own_modified);
        state.fold(self.options.usage.max_children);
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
            locked: state.locked,
            newest: state.newest,
            children: state.children,
        }
    }

    fn finish(&self, pending: &Pending) -> UsageNode {
        let state = std::mem::take(&mut *pending.lock());
        self.finish_building(pending, state)
    }

    fn adopt(&self, parent: &Pending, node: UsageNode) {
        let mut state = parent.lock();
        state.allocated += node.allocated;
        state.apparent += node.apparent;
        state.files += node.files;
        state.dirs += node.dirs;
        state.locked += node.locked;
        state.newest = newer(state.newest, node.newest);
        if parent.depth < self.options.usage.max_depth
            && (node.allocated >= self.options.usage.min_bytes || node.locked > 0)
        {
            state.children.push(node);
            state.spill(self.options.usage.max_children);
        } else {
            state.other(node.allocated);
        }
    }

    fn deliver(&self, parent: &Parent, node: UsageNode) {
        match parent {
            Parent::Root(slot) => {
                self.results.lock().unwrap_or_else(PoisonError::into_inner)[*slot] = Some(node);
            }
            Parent::Dir(parent) => {
                self.adopt(parent, node);
                self.complete(Arc::clone(parent));
            }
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
        let mut local = self.queue.local();
        while let Some(pending) = local.next() {
            self.list(pending, &mut scratch, &mut local);
            local.done();
        }
        self.flush(&mut scratch);
        if !scratch.large_files.is_empty() {
            self.large_files
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .append(&mut scratch.large_files);
        }
        self.diagnostics
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .merge(&scratch.diag);
    }
}

/// @name measure_report
/// @description Performs a single work-stealing, inode-sorted parallel walk over `roots` to
/// produce a [`UsageTree`], optional large files and large folders, and [`WalkDiagnostics`]
/// without walking the filesystem more than once.
///
/// @example
/// let report = usage::measure_report(&[home], &config, &MeasureConfig::default(), &cancel, |_, _| {});
pub fn measure_report(
    roots: &[PathBuf],
    config: &Config,
    options: &MeasureConfig,
    cancel: &Cancel,
    on_progress: impl Fn(u64, u64) + Sync,
) -> UsageReport {
    let started = Instant::now();
    let roots = walk_roots(roots, options.usage.one_file_system);
    let threads = scan::scan_threads(config, &roots).clamp(1, MAX_THREADS);
    let excludes = config
        .excludes()
        .unwrap_or_else(|_| Excludes::usable(&config.scan.exclude, &[]));
    let mut anchors: Vec<PathBuf> = dirs::home_dir().into_iter().collect();
    anchors.extend(platform::home_dir());
    let mounts = MountTable::load();

    let mut initial_results = vec![None; roots.len()];
    let mut initial_issues = Vec::new();
    let mut initial_diag = WalkDiagnostics {
        threads,
        ..WalkDiagnostics::default()
    };
    let mut seeds = Vec::with_capacity(roots.len());
    for (slot, root) in roots.iter().enumerate() {
        let stat = match fs::symlink_metadata(root) {
            Ok(metadata) => Stat::from_metadata(&metadata),
            Err(error) => {
                let issue = Issue::from_io(root.to_path_buf(), &error);
                match issue.kind {
                    IssueKind::PermissionDenied => initial_diag.permission_denied += 1,
                    IssueKind::SkippedMount => initial_diag.skipped_mounts += 1,
                    IssueKind::Vanished
                    | IssueKind::Io
                    | IssueKind::InvalidRoot
                    | IssueKind::Protected => initial_diag.io_errors += 1,
                }
                if initial_issues.len() < MAX_ISSUES {
                    initial_issues.push(issue);
                }
                continue;
            }
        };
        let excluded_mount = config
            .scan
            .excluded_mounts
            .iter()
            .any(|mount| root.starts_with(mount))
            || mounts.fs_type(root).is_some_and(|fs_type| {
                config
                    .scan
                    .excluded_fs_types
                    .iter()
                    .any(|excluded| excluded == fs_type)
            });
        if excluded_mount {
            initial_diag.skipped_mounts += 1;
            if initial_issues.len() < MAX_ISSUES {
                initial_issues.push(Issue {
                    path: root.to_path_buf(),
                    kind: IssueKind::SkippedMount,
                    message: "root is on an excluded mount or filesystem type".to_owned(),
                });
            }
            continue;
        }
        if stat.kind.is_dir() {
            seeds.push(Arc::new(Pending::new(
                root.to_path_buf(),
                &stat,
                0,
                Parent::Root(slot),
            )));
        } else {
            let mut node =
                UsageNode::file(root.to_path_buf(), stat.allocated, stat.len, stat.modified);
            node.protected = true;
            initial_results[slot] = Some(node);
            initial_diag.files_visited += 1;
        }
    }

    let mut effective = options.clone();
    if effective.collect_large_folders {
        effective.usage.min_bytes = effective.usage.min_bytes.min(effective.large_min_size);
    }

    let has_seeds = !seeds.is_empty();
    let initial_issue_count = initial_issues.len();
    let nested_roots = roots
        .iter()
        .filter(|root| {
            roots
                .iter()
                .any(|other| other != *root && root.starts_with(other))
        })
        .cloned()
        .collect();
    let engine = Engine {
        options: &effective,
        nested_roots,
        config,
        excludes,
        mounts,
        view_only: ViewOnly {
            protected: Protected::for_user().with_paths(&config.delete.protected),
            anchors,
        },
        cancel,
        on_progress,
        links: (0..LINK_SHARDS)
            .map(|_| Mutex::new(LinkSet::default()))
            .collect(),
        issues: Mutex::new(initial_issues),
        issue_count: AtomicUsize::new(initial_issue_count),
        dirs_seen: AtomicU64::new(0),
        bytes_seen: AtomicU64::new(0),
        queue: Queue::new(seeds),
        results: Mutex::new(initial_results),
        large_files: Mutex::new(Vec::new()),
        diagnostics: Mutex::new(initial_diag),
    };

    if has_seeds {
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
        results,
        issues,
        large_files,
        diagnostics,
        ..
    } = engine;
    let roots: Vec<UsageNode> = results
        .into_inner()
        .unwrap_or_else(PoisonError::into_inner)
        .into_iter()
        .flatten()
        .collect();
    let tree = UsageTree {
        total_allocated: roots.iter().map(|root| root.allocated).sum(),
        total_apparent: roots.iter().map(|root| root.apparent).sum(),
        total_files: roots.iter().map(|root| root.files).sum(),
        total_dirs: roots.iter().map(|root| root.dirs).sum(),
        roots,
        issues: issues.into_inner().unwrap_or_else(PoisonError::into_inner),
        cancelled: cancel.is_cancelled(),
    };
    let mut large_files = large_files
        .into_inner()
        .unwrap_or_else(PoisonError::into_inner);
    large_files.sort_unstable_by(|a, b| b.size.cmp(&a.size).then_with(|| a.path.cmp(&b.path)));
    let large_folders = if options.collect_large_folders {
        tree.large_folders(options.large_min_size, options.large_limit)
    } else {
        Vec::new()
    };
    let mut diagnostics = diagnostics
        .into_inner()
        .unwrap_or_else(PoisonError::into_inner);
    diagnostics.elapsed = started.elapsed();

    UsageReport {
        tree,
        large_files,
        large_folders,
        diagnostics,
    }
}

fn walk_roots(roots: &[PathBuf], one_file_system: bool) -> Vec<PathBuf> {
    let mut resolved: Vec<PathBuf> = roots
        .iter()
        .map(|root| fs::canonicalize(root).unwrap_or_else(|_| root.clone()))
        .collect();
    resolved.sort();
    resolved.dedup();
    let device = |path: &Path| fs::metadata(path).ok().map(|meta| platform::device(&meta));
    let mut kept: Vec<PathBuf> = Vec::with_capacity(resolved.len());
    for root in resolved {
        let reached = kept.iter().any(|parent| {
            root.starts_with(parent) && (!one_file_system || device(parent) == device(&root))
        });
        if !reached {
            kept.push(root);
        }
    }
    kept
}

/// @name disk_roots
/// @description The top of every filesystem that holds one of `roots`: its mount point, or
/// where no mount table is known, the highest folder on the same device. Measuring these
/// instead of `roots` covers the whole disk, so the totals add up to what the disk reports as
/// used, apart from what the user cannot read.
///
/// @example
/// let tops = usage::disk_roots(&[home]);
pub fn disk_roots(roots: &[PathBuf]) -> Vec<PathBuf> {
    disk_roots_in(roots, &MountTable::load())
}

fn disk_roots_in(roots: &[PathBuf], mounts: &MountTable) -> Vec<PathBuf> {
    let mut tops: Vec<PathBuf> = Vec::with_capacity(roots.len());
    for root in roots {
        let root = fs::canonicalize(root).unwrap_or_else(|_| root.clone());
        let top = mounts
            .mount_point(&root)
            .map(Path::to_path_buf)
            .or_else(|| top_of_device(&root))
            .unwrap_or(root);
        if !tops.contains(&top) {
            tops.push(top);
        }
    }
    tops
}

fn top_of_device(path: &Path) -> Option<PathBuf> {
    let device = platform::device(&fs::metadata(path).ok()?);
    path.ancestors()
        .take_while(|ancestor| {
            fs::metadata(ancestor).is_ok_and(|meta| platform::device(&meta) == device)
        })
        .last()
        .map(Path::to_path_buf)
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
    measure_report(
        roots,
        config,
        &MeasureConfig {
            usage: options.clone(),
            ..MeasureConfig::default()
        },
        cancel,
        on_progress,
    )
    .tree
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

    #[test]
    fn measure_report_collects_large_files_folders_and_diagnostics_in_one_pass() {
        let tmp = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        write(&root.join("media/clip.bin"), 200_000);
        // Folder full of many smaller files whose aggregate exceeds min_size.
        for index in 0..30 {
            write(&root.join(format!("photos/img_{index:02}.bin")), 10_000);
        }
        // Hardlink and symlink to verify diagnostics accounting.
        fs::hard_link(
            root.join("media/clip.bin"),
            root.join("media/clip-link.bin"),
        )
        .unwrap();
        symlink(root.join("media"), root.join("media-link")).unwrap();

        let report = measure_report(
            std::slice::from_ref(&root),
            &Config::default(),
            &MeasureConfig {
                usage: all_kept(),
                collect_large_files: true,
                collect_large_folders: true,
                large_min_size: 150_000,
                large_limit: 50,
            },
            &Cancel::new(),
            |_, _| {},
        );

        // Exactly one large file (hardlink deduped, not double-reported).
        assert_eq!(report.large_files.len(), 1);
        assert_eq!(report.large_files[0].size, 200_000);

        // `photos` is a genuine heavy folder (many small files, no single dominant child);
        // `media` is dominated by a single large file `clip.bin` (>85%) so it is NOT redundantly listed.
        assert!(
            report
                .large_folders
                .iter()
                .any(|folder| folder.path == root.join("photos")),
            "expected photos in {:?}",
            report.large_folders
        );
        assert!(
            !report
                .large_folders
                .iter()
                .any(|folder| folder.path == root.join("media")),
            "single-file wrapper folder should not duplicate large file: {:?}",
            report.large_folders
        );

        assert!(report.diagnostics.dirs_visited >= 3);
        assert_eq!(report.diagnostics.hardlinks_deduped, 1);
        assert!(report.diagnostics.hardlinks_saved_bytes > 0);
        assert_eq!(report.diagnostics.symlinks_skipped, 1);
    }

    #[test]
    fn counts_folders_it_may_not_open_up_to_the_root() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        let locked = root.join("a/locked");
        write(&locked.join("secret.bin"), 4_000);
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        let readable = fs::read_dir(&locked).is_ok();
        let options = UsageOptions {
            min_bytes: 1_000_000,
            ..all_kept()
        };
        let tree = run(&root, &options, &Config::default());
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
        if readable {
            return;
        }
        assert_eq!(tree.roots[0].locked, 1);
        let a = tree.roots[0].find(&root.join("a")).unwrap();
        assert_eq!(a.locked, 1);
        assert!(tree.roots[0].find(&locked).unwrap().unreadable());
    }

    #[test]
    fn disk_roots_are_the_mount_points_holding_the_roots() {
        let mounts = MountTable::from_mounts(vec![
            platform::Mount {
                point: PathBuf::from("/"),
                fs_type: "ext4".to_owned(),
            },
            platform::Mount {
                point: PathBuf::from("/mnt/data"),
                fs_type: "ext4".to_owned(),
            },
        ]);
        let roots = [
            PathBuf::from("/nonexistent-kuizer/home/me"),
            PathBuf::from("/nonexistent-kuizer/home/me/work"),
            PathBuf::from("/mnt/data/games"),
        ];
        assert_eq!(
            disk_roots_in(&roots, &mounts),
            [PathBuf::from("/"), PathBuf::from("/mnt/data")]
        );
    }
}
