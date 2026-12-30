use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

pub use kuizer::caches::guard_roots as cache_roots;
pub use kuizer::delete::Batch;
pub use kuizer::source::Source;

use kuizer::big::{self, LargeFile};
use kuizer::caches::{self, KnownCache, Locations};
use kuizer::config::{Config, DeleteConfig, DeleteMode, Excludes};
use kuizer::delete::{Executor, Removal, Status};
use kuizer::detect::Category;
use kuizer::docker;
use kuizer::dupes::{self, Duplicates, Options};
use kuizer::explore;
use kuizer::history::restore::Status as RestoreStatus;
use kuizer::history::{self, Action, History, TrashSnapshot, TrashView};
use kuizer::platform::{self, display_path};
use kuizer::protect::Protected;
use kuizer::repos::{self, Repository};
use kuizer::scan::{self, Cancel, Candidate, Issue, Progress, SortKey, Summary, sort_candidates};
use kuizer::system;
use kuizer::toolchains::{self, Toolchain};
use kuizer::trashcan;
use kuizer::usage::{self, MeasureConfig, UsageOptions, UsageTree, WalkDiagnostics};

use crate::activity::{self, Found, Step, Tracker, grouped, plural};
use crate::start::ScanOptions;
use crate::stats::HistoryStats;
use crate::theme;

pub const CANCELLED: &str = "cancelled";

/// One section of a scan that arrives on its own: the parts run side by side and each is
/// shown the moment it is done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Part {
    Artifacts,
    Caches,
    Toolchains,
    Docker,
    Repos,
    Trash,
    System,
    Big,
    Usage,
    History,
}

impl Part {
    /// @name Part::expected
    /// @description The parts a scan with these options delivers. Parts the options turn off
    /// never arrive, so nothing waits for them.
    ///
    /// @example
    /// let pending = Part::expected(&options);
    pub fn expected(options: &ScanOptions) -> HashSet<Part> {
        [
            (true, Self::Artifacts),
            (options.caches, Self::Caches),
            (options.toolchains, Self::Toolchains),
            (options.docker, Self::Docker),
            (options.repos, Self::Repos),
            (options.trash, Self::Trash),
            (options.system, Self::System),
            (options.big, Self::Big),
            (options.usage, Self::Usage),
            (true, Self::History),
        ]
        .into_iter()
        .filter_map(|(on, part)| on.then_some(part))
        .collect()
    }

    pub fn source(self) -> Option<Source> {
        match self {
            Self::Artifacts => Some(Source::Artifact),
            Self::Caches => Some(Source::Cache),
            Self::Toolchains => Some(Source::Toolchain),
            Self::Docker => Some(Source::Docker),
            Self::Trash => Some(Source::Trash),
            Self::Big => Some(Source::Big),
            Self::System => Some(Source::System),
            Self::Repos | Self::Usage | Self::History => None,
        }
    }
}

/// What a running scan hands to the window: a batch of artifacts found so far while the folder
/// walk runs, or a finished part that replaces its section of the report.
pub enum Loaded {
    Found(Vec<Candidate>),
    Artifacts {
        candidates: Vec<Candidate>,
        issues: Vec<Issue>,
        summary: Summary,
        disks: Vec<Disk>,
    },
    ArtifactsDone {
        issues: Vec<Issue>,
        summary: Summary,
        disks: Vec<Disk>,
    },
    Caches(Vec<(KnownCache, Candidate)>),
    Toolchains(Vec<(Toolchain, Candidate)>),
    Docker {
        entries: Vec<(docker::Item, Candidate)>,
        issues: Vec<String>,
    },
    Repos(Vec<Repository>),
    Trash {
        entries: Vec<(trashcan::Folder, Candidate)>,
        issues: Vec<Issue>,
    },
    System {
        entries: Vec<(system::Item, Candidate)>,
        issues: Vec<String>,
    },
    Big(Vec<Candidate>),
    Usage(Option<UsageTree>),
    Diagnostics(WalkDiagnostics),
    History(Result<HistoryView, String>),
}

impl Loaded {
    pub fn part(&self) -> Option<Part> {
        match self {
            Self::Found(_) | Self::Diagnostics(_) => None,
            Self::Artifacts { .. } | Self::ArtifactsDone { .. } => Some(Part::Artifacts),
            Self::Caches(_) => Some(Part::Caches),
            Self::Toolchains(_) => Some(Part::Toolchains),
            Self::Docker { .. } => Some(Part::Docker),
            Self::Repos(_) => Some(Part::Repos),
            Self::Trash { .. } => Some(Part::Trash),
            Self::System { .. } => Some(Part::System),
            Self::Big(_) => Some(Part::Big),
            Self::Usage(_) => Some(Part::Usage),
            Self::History(_) => Some(Part::History),
        }
    }

    /// @name Loaded::without
    /// @description Leaves out the items of this part that sit under an excluded path or were
    /// deleted while the scan ran, so a running scan never brings them back. Filtering each part
    /// as it arrives costs only its own items, not the whole report on every update.
    ///
    /// @example
    /// loaded.without(&excluded, &gone);
    pub fn without(&mut self, excluded: &[PathBuf], gone: &HashMap<Source, HashSet<PathBuf>>) {
        let source = match self {
            Self::Found(_) | Self::Artifacts { .. } | Self::ArtifactsDone { .. } => {
                Some(Source::Artifact)
            }
            Self::Caches(_) => Some(Source::Cache),
            Self::Toolchains(_) => Some(Source::Toolchain),
            Self::Docker { .. } => Some(Source::Docker),
            Self::Trash { .. } => Some(Source::Trash),
            Self::Big(_) => Some(Source::Big),
            Self::System { .. } => Some(Source::System),
            Self::Repos(_) | Self::Usage(_) | Self::Diagnostics(_) | Self::History(_) => None,
        };
        let deleted = source.and_then(|source| gone.get(&source));
        if excluded.is_empty() && deleted.is_none_or(HashSet::is_empty) {
            return;
        }
        let stays = |path: &Path| {
            !deleted.is_some_and(|deleted| deleted.contains(path))
                && !excluded.iter().any(|excluded| path.starts_with(excluded))
        };
        match self {
            Self::Found(candidates) => candidates.retain(|candidate| stays(&candidate.path)),
            Self::Artifacts {
                candidates, issues, ..
            } => {
                candidates.retain(|candidate| stays(&candidate.path));
                issues.retain(|issue| stays(&issue.path));
            }
            Self::ArtifactsDone { issues, .. } => issues.retain(|issue| stays(&issue.path)),
            Self::Caches(caches) => caches.retain(|(_, candidate)| stays(&candidate.path)),
            Self::Toolchains(toolchains) => {
                toolchains.retain(|(_, candidate)| stays(&candidate.path));
            }
            Self::Docker { entries, .. } => entries.retain(|(_, candidate)| {
                !deleted.is_some_and(|deleted| deleted.contains(&candidate.path))
            }),
            Self::Repos(repos) => repos.retain(|repository| stays(&repository.root)),
            Self::Trash { entries, .. } => entries.retain(|(_, candidate)| stays(&candidate.path)),
            Self::Big(candidates) => candidates.retain(|candidate| stays(&candidate.path)),
            Self::System { entries, .. } => entries.retain(|(_, candidate)| {
                !deleted.is_some_and(|deleted| deleted.contains(&candidate.path))
            }),
            Self::Usage(tree) => {
                if let Some(tree) = tree {
                    let mut dropped: HashSet<PathBuf> = gone
                        .values()
                        .flat_map(|paths| paths.iter().cloned())
                        .collect();
                    dropped.extend(excluded.iter().cloned());
                    tree.drop_paths(&dropped);
                }
            }
            Self::Diagnostics(_) | Self::History(_) => {}
        }
    }
}

pub struct Disk {
    pub mount: Option<PathBuf>,
    pub available: Option<u64>,
    pub total: Option<u64>,
}

pub use kuizer::history::TrashState;

pub struct HistoryView {
    pub history: std::sync::Arc<History>,
    pub trash: TrashSnapshot,
    pub stats: HistoryStats,
}

impl HistoryView {
    /// @name HistoryView::new
    /// @description Holds a history with its trash snapshot and works out the trash states and
    /// totals the history tab shows right away, so a view built on the history thread leaves
    /// nothing for render to compute.
    ///
    /// @example
    /// let view = HistoryView::new(history, TrashSnapshot::read(&history));
    pub fn new(history: History, trash: TrashSnapshot) -> Self {
        let stats = HistoryStats::of(&history, &trash);
        Self {
            history: std::sync::Arc::new(history),
            trash,
            stats,
        }
    }

    pub fn load() -> Result<Self, String> {
        let path = history::default_path().map_err(|error| error.to_string())?;
        let history = history::load(&path).map_err(|error| error.to_string())?;
        let trash = TrashSnapshot::read(&history);
        Ok(Self::new(history, trash))
    }

    pub fn trash_state(&self, run: usize) -> TrashState {
        self.stats
            .trash
            .get(run)
            .copied()
            .unwrap_or(TrashState::NotTrashed)
    }

    pub fn delete_runs(&self) -> impl DoubleEndedIterator<Item = &history::Run> {
        self.history
            .runs
            .iter()
            .filter(|run| run.action == Action::Delete)
    }
}

pub struct Report {
    pub roots: Vec<PathBuf>,
    pub options: ScanOptions,
    pub candidates: Vec<Candidate>,
    pub issues: Vec<Issue>,
    pub summary: Summary,
    pub caches: Vec<(KnownCache, Candidate)>,
    pub toolchains: Vec<(Toolchain, Candidate)>,
    pub docker: Vec<(docker::Item, Candidate)>,
    pub docker_issues: Vec<String>,
    pub repos: Vec<Repository>,
    pub trash: Vec<(trashcan::Folder, Candidate)>,
    pub trash_issues: Vec<Issue>,
    pub system: Vec<(system::Item, Candidate)>,
    pub system_issues: Vec<String>,
    pub big: Vec<Candidate>,
    pub usage: Option<UsageTree>,
    pub walk_diagnostics: Option<WalkDiagnostics>,
    pub duplicates: Option<Duplicates>,
    pub history: Result<HistoryView, String>,
    pub disks: Vec<Disk>,
    pub scanned: SystemTime,
}

pub struct Bucket<K> {
    pub key: K,
    pub bytes: u64,
    pub count: usize,
}

impl Report {
    /// @name Report::empty
    /// @description A report with nothing in it yet, for the parts of a scan to fill in as they
    /// finish.
    ///
    /// @example
    /// let mut report = Report::empty(&roots, &options);
    /// Whether `path` lies in one of the scanned folders.
    pub fn holds(&self, path: &Path) -> bool {
        self.roots.iter().any(|root| path.starts_with(root))
    }

    pub fn empty(roots: &[PathBuf], options: &ScanOptions) -> Self {
        Self {
            roots: roots.to_vec(),
            options: options.clone(),
            candidates: Vec::new(),
            issues: Vec::new(),
            summary: Summary {
                progress: Progress::default(),
                duration: Duration::ZERO,
                cancelled: false,
            },
            caches: Vec::new(),
            toolchains: Vec::new(),
            docker: Vec::new(),
            docker_issues: Vec::new(),
            repos: Vec::new(),
            trash: Vec::new(),
            trash_issues: Vec::new(),
            system: Vec::new(),
            system_issues: Vec::new(),
            big: Vec::new(),
            usage: None,
            walk_diagnostics: None,
            duplicates: None,
            history: Err(String::new()),
            disks: Vec::new(),
            scanned: SystemTime::now(),
        }
    }

    /// @name Report::apply
    /// @description Stores what a scan delivered. A batch of found artifacts joins the list,
    /// largest first; a finished part replaces its section. Returns what the section held
    /// before, so the caller can drop it where it does not hold up the window.
    ///
    /// @example
    /// let old = report.apply(Loaded::Caches(caches));
    pub fn apply(&mut self, loaded: Loaded) -> Loaded {
        match loaded {
            Loaded::Found(batch) => {
                self.candidates.extend(batch);
                Loaded::Found(Vec::new())
            }
            Loaded::Artifacts {
                candidates,
                issues,
                summary,
                disks,
            } => Loaded::Artifacts {
                candidates: std::mem::replace(&mut self.candidates, candidates),
                issues: std::mem::replace(&mut self.issues, issues),
                summary: std::mem::replace(&mut self.summary, summary),
                disks: std::mem::replace(&mut self.disks, disks),
            },
            Loaded::ArtifactsDone {
                issues,
                summary,
                disks,
            } => {
                sort_candidates(&mut self.candidates, SortKey::Size);
                Loaded::Artifacts {
                    candidates: Vec::new(),
                    issues: std::mem::replace(&mut self.issues, issues),
                    summary: std::mem::replace(&mut self.summary, summary),
                    disks: std::mem::replace(&mut self.disks, disks),
                }
            }
            Loaded::Caches(caches) => Loaded::Caches(std::mem::replace(&mut self.caches, caches)),
            Loaded::Toolchains(toolchains) => {
                Loaded::Toolchains(std::mem::replace(&mut self.toolchains, toolchains))
            }
            Loaded::Docker { entries, issues } => Loaded::Docker {
                entries: std::mem::replace(&mut self.docker, entries),
                issues: std::mem::replace(&mut self.docker_issues, issues),
            },
            Loaded::Repos(repos) => Loaded::Repos(std::mem::replace(&mut self.repos, repos)),
            Loaded::Trash { entries, issues } => Loaded::Trash {
                entries: std::mem::replace(&mut self.trash, entries),
                issues: std::mem::replace(&mut self.trash_issues, issues),
            },
            Loaded::System { entries, issues } => Loaded::System {
                entries: std::mem::replace(&mut self.system, entries),
                issues: std::mem::replace(&mut self.system_issues, issues),
            },
            Loaded::Big(big) => Loaded::Big(std::mem::replace(&mut self.big, big)),
            Loaded::Usage(usage) => Loaded::Usage(std::mem::replace(&mut self.usage, usage)),
            Loaded::Diagnostics(diagnostics) => {
                self.walk_diagnostics = Some(diagnostics);
                Loaded::Found(Vec::new())
            }
            Loaded::History(history) => {
                Loaded::History(std::mem::replace(&mut self.history, history))
            }
        }
    }

    /// @name Report::into_parts
    /// @description Splits a report into its sections, so a saved scan can fill in only the
    /// sections a fresh scan has not delivered yet.
    ///
    /// @example
    /// for part in saved.into_parts() { report.apply(part); }
    pub fn into_parts(self) -> Vec<Loaded> {
        vec![
            Loaded::Artifacts {
                candidates: self.candidates,
                issues: self.issues,
                summary: self.summary,
                disks: self.disks,
            },
            Loaded::Caches(self.caches),
            Loaded::Toolchains(self.toolchains),
            Loaded::Docker {
                entries: self.docker,
                issues: self.docker_issues,
            },
            Loaded::Repos(self.repos),
            Loaded::Trash {
                entries: self.trash,
                issues: self.trash_issues,
            },
            Loaded::System {
                entries: self.system,
                issues: self.system_issues,
            },
            Loaded::Big(self.big),
            Loaded::Usage(self.usage),
            Loaded::History(self.history),
        ]
    }

    /// The removable items of one section of the report.
    pub fn section(&self, source: Source) -> Box<dyn Iterator<Item = &Candidate> + '_> {
        match source {
            Source::Artifact => Box::new(self.candidates.iter()),
            Source::Cache => Box::new(self.caches.iter().map(|(_, candidate)| candidate)),
            Source::Toolchain => Box::new(self.toolchains.iter().map(|(_, candidate)| candidate)),
            Source::Docker => Box::new(self.docker.iter().map(|(_, candidate)| candidate)),
            Source::Trash => Box::new(self.trash.iter().map(|(_, candidate)| candidate)),
            Source::Big => Box::new(self.big.iter()),
            Source::System => Box::new(self.system.iter().map(|(_, candidate)| candidate)),
        }
    }

    #[cfg(test)]
    pub fn total(&self, safety: Option<kuizer::detect::Safety>) -> u64 {
        self.candidates
            .iter()
            .filter(|candidate| safety.is_none_or(|safety| candidate.rule.safety == safety))
            .map(|candidate| candidate.usage.allocated)
            .sum()
    }

    pub fn by_category(&self) -> Vec<Bucket<Category>> {
        let mut buckets: Vec<Bucket<Category>> = Category::ALL
            .iter()
            .map(|&key| Bucket {
                key,
                bytes: 0,
                count: 0,
            })
            .collect();
        for candidate in &self.candidates {
            if let Some(bucket) = buckets
                .iter_mut()
                .find(|bucket| bucket.key == candidate.rule.category)
            {
                bucket.bytes += candidate.usage.allocated;
                bucket.count += 1;
            }
        }
        buckets.retain(|bucket| bucket.count > 0);
        buckets.sort_by_key(|bucket| std::cmp::Reverse(bucket.bytes));
        buckets
    }

    /// @name Report::drop_paths
    /// @description Removes everything at or below any of `paths` from every list, the way a
    /// scan with those paths excluded would. Duplicate groups left with a single copy are dropped.
    ///
    /// @example
    /// report.drop_paths(&[PathBuf::from("/p/site/node_modules")]);
    pub fn drop_paths(&mut self, paths: &[PathBuf]) {
        if paths.is_empty() {
            return;
        }
        let gone = |path: &Path| paths.iter().any(|excluded| path.starts_with(excluded));
        self.candidates.retain(|candidate| !gone(&candidate.path));
        self.caches.retain(|(_, candidate)| !gone(&candidate.path));
        self.toolchains
            .retain(|(_, candidate)| !gone(&candidate.path));
        self.repos.retain(|repository| !gone(&repository.root));
        self.trash.retain(|(_, candidate)| !gone(&candidate.path));
        self.big.retain(|candidate| !gone(&candidate.path));
        if let Some(usage) = &mut self.usage {
            usage.drop_paths(&paths.iter().cloned().collect());
        }
        self.issues.retain(|issue| !gone(&issue.path));
        self.trash_issues.retain(|issue| !gone(&issue.path));
        if let Some(duplicates) = &mut self.duplicates {
            drop_duplicate_paths(duplicates, paths);
        }
    }

    /// @name Report::remove
    /// @description Drops the items at these exact paths, per list, as a finished deletion
    /// does to the report on screen.
    ///
    /// @example
    /// report.remove(&HashMap::from([(Source::Artifact, HashSet::from([path]))]));
    pub fn remove(&mut self, gone: &HashMap<Source, HashSet<PathBuf>>) {
        let stays = |source: Source, candidate: &Candidate| {
            !gone
                .get(&source)
                .is_some_and(|paths| paths.contains(&candidate.path))
        };
        if gone.contains_key(&Source::Artifact) {
            self.candidates
                .retain(|candidate| stays(Source::Artifact, candidate));
        }
        self.caches
            .retain(|(_, candidate)| stays(Source::Cache, candidate));
        self.toolchains
            .retain(|(_, candidate)| stays(Source::Toolchain, candidate));
        self.docker
            .retain(|(_, candidate)| stays(Source::Docker, candidate));
        self.trash
            .retain(|(_, candidate)| stays(Source::Trash, candidate));
        self.big.retain(|candidate| stays(Source::Big, candidate));
        self.system
            .retain(|(_, candidate)| stays(Source::System, candidate));
        if let Some(usage) = &mut self.usage {
            let dropped: HashSet<PathBuf> = gone
                .iter()
                .filter(|(source, _)| !matches!(source, Source::Docker | Source::System))
                .flat_map(|(_, paths)| paths.iter().cloned())
                .collect();
            usage.drop_paths(&dropped);
        }
    }

    pub fn by_project(&self) -> Vec<Bucket<PathBuf>> {
        let mut projects: BTreeMap<&Path, (u64, usize)> = BTreeMap::new();
        for candidate in &self.candidates {
            let entry = projects
                .entry(candidate.project.as_deref().unwrap_or(&candidate.path))
                .or_default();
            entry.0 += candidate.usage.allocated;
            entry.1 += 1;
        }
        let mut buckets: Vec<Bucket<PathBuf>> = projects
            .into_iter()
            .map(|(key, (bytes, count))| Bucket {
                key: key.to_path_buf(),
                bytes,
                count,
            })
            .collect();
        buckets.sort_by_key(|bucket| std::cmp::Reverse(bucket.bytes));
        buckets
    }
}

/// @name drop_duplicate_paths
/// @description Removes the copies at or below any of `paths` from a duplicate search result,
/// drops groups left with a single copy and orders the rest by what they free, largest first.
/// Cheap to call with no paths, so a result can be filtered on a worker thread first.
///
/// @example
/// drop_duplicate_paths(&mut found, &[PathBuf::from("/p/site/node_modules")]);
pub fn drop_duplicate_paths(duplicates: &mut Duplicates, paths: &[PathBuf]) {
    if paths.is_empty() {
        return;
    }
    let gone = |path: &Path| paths.iter().any(|excluded| path.starts_with(excluded));
    for group in &mut duplicates.groups {
        group.members.retain(|member| !gone(&member.path));
    }
    duplicates.groups.retain(|group| group.members.len() > 1);
    duplicates
        .groups
        .sort_by_key(|group| std::cmp::Reverse(group.reclaimable()));
}

/// @name short_path
/// @description Shows a path relative to the scan root that holds it, so long roots are not
/// repeated on every row. Paths under the home directory root keep their `~` form.
///
/// @example
/// assert_eq!(short_path(Path::new("/p/a/dist"), &[PathBuf::from("/p")]), "a/dist");
pub fn short_path(path: &Path, roots: &[PathBuf]) -> String {
    let home = platform::home_dir();
    roots
        .iter()
        .filter(|root| Some(root.as_path()) != home.as_deref())
        .find_map(|root| {
            path.strip_prefix(root)
                .ok()
                .filter(|rest| !rest.as_os_str().is_empty())
        })
        .map_or_else(|| display_path(path), display_path)
}

/// @name roots_label
/// @description Names the scanned folders in a few words: the path of a single folder, "your
/// home folder" for the home directory, or how many folders there are.
///
/// @example
/// assert_eq!(roots_label(&[PathBuf::from("/p")]), "/p");
pub fn roots_label(roots: &[PathBuf]) -> String {
    match roots {
        [root] if platform::home_dir().as_ref() == Some(root) => "your home folder".to_owned(),
        [root] => display_path(root),
        _ => format!("{} folders", roots.len()),
    }
}

/// @name load
/// @description Gathers everything the dashboard shows: project artifacts, toolchain pins and
/// large files from one folder walk, global caches, installed toolchains, git repositories,
/// Docker objects, the trash, system package caches, old downloads, the cleanup history and free
/// disk space.
/// The start screen's options decide which of these run. History, caches, toolchains, Docker,
/// the trash, system caches and old downloads start with the walk and run beside it;
/// repositories and the large-file search start when it ends, so neither slows the walk, and
/// toolchains wait for its pins before they are delivered, because a pinned version is never
/// safe to remove.
/// Artifacts go to `emit` in batches while the walk runs, and every part goes to `emit` the
/// moment it is done. Progress goes through `tracker`, and the work stops once `cancel` is set.
///
/// @example
/// let tracker = Tracker::new(|_| {});
/// load(&config, &roots, &options, &Cancel::new(), &tracker, &|loaded| show(loaded))?;
pub fn load(
    config: &Config,
    roots: &[PathBuf],
    options: &ScanOptions,
    cancel: &Cancel,
    tracker: &Tracker,
    emit: &(dyn Fn(Loaded) + Sync),
) -> Result<(), String> {
    let config = &options.apply(config);
    let scans_artifacts = options.artifacts;
    let runs_usage_pass = options.usage || options.big;
    let pin_search = scans_artifacts && options.toolchains && config.toolchains.pins;
    let include_dev_caches = options.scans_developer_caches(config);
    let started = Instant::now();
    let artifact_scan = if scans_artifacts {
        Some(
            repos::start_scan(config, roots, cancel.clone(), None, pin_search)
                .map_err(|error| error.to_string())?,
        )
    } else {
        None
    };
    tracker.update_now(|activity| {
        for step in Step::ALL {
            if step.enabled(options) && !matches!(step, Step::Repos) {
                activity.begin(step, None);
            }
        }
    });
    let finished = AtomicBool::new(false);
    let result = thread::scope(|scope| {
        let ticker = spawn_part(scope, "pulse", || {
            while !finished.load(Ordering::Relaxed) {
                thread::park_timeout(Duration::from_millis(100));
                tracker.flush();
            }
        });
        spawn_part(scope, "history", || {
            let history = HistoryView::load();
            tracker.update_now(|activity| {
                activity.finish(
                    Step::History,
                    started.elapsed(),
                    match &history {
                        Ok(view) => plural(view.delete_runs().count(), "cleanup"),
                        Err(_) => "Cannot read it".to_owned(),
                    },
                );
            });
            emit(Loaded::History(history));
        });
        if options.docker {
            spawn_part(scope, "docker", || {
                let listing = docker::list(
                    &config.docker.engines,
                    config.docker.timeout(),
                    config.docker.recent_hours,
                );
                tracker.update_now(|activity| {
                    activity.finish(
                        Step::Docker,
                        started.elapsed(),
                        plural(listing.items.len(), "object"),
                    );
                });
                emit(Loaded::Docker {
                    entries: docker::entries(listing.items),
                    issues: listing.issues,
                });
            });
        }
        if options.caches {
            spawn_part(scope, "caches", || {
                let caches = measure_caches(config, include_dev_caches, cancel, tracker);
                let bytes = caches.iter().map(|(_, c)| c.usage.allocated).sum();
                tracker.update_now(|activity| {
                    activity.finish(
                        Step::Caches,
                        started.elapsed(),
                        format!("{}, {}", plural(caches.len(), "cache"), theme::bytes(bytes)),
                    );
                });
                emit(Loaded::Caches(caches));
            });
        }
        if options.trash {
            spawn_part(scope, "trash", || {
                let (entries, issues) = measure_trash(config, cancel);
                let items = entries.iter().map(|(folder, _)| folder.items).sum();
                let bytes = entries.iter().map(|(_, c)| c.usage.allocated).sum();
                tracker.update_now(|activity| {
                    activity.finish(
                        Step::Trash,
                        started.elapsed(),
                        format!("{}, {}", plural(items, "item"), theme::bytes(bytes)),
                    );
                });
                emit(Loaded::Trash { entries, issues });
            });
        }
        if options.system {
            spawn_part(scope, "system", || {
                let listing = system::for_user(&config.system);
                let entries = system::entries(listing.items);
                let bytes = entries.iter().map(|(_, c)| c.usage.allocated).sum();
                tracker.update_now(|activity| {
                    activity.finish(
                        Step::System,
                        started.elapsed(),
                        format!("{}, {}", plural(entries.len(), "item"), theme::bytes(bytes)),
                    );
                });
                emit(Loaded::System {
                    entries,
                    issues: listing.issues,
                });
            });
        }
        let usage_pass = runs_usage_pass.then(|| {
            spawn_part(scope, "usage", move || {
                let whole_disk = options.usage && config.scan.whole_disk;
                let walked = if whole_disk {
                    usage::disk_roots(roots)
                } else {
                    roots.to_vec()
                };
                let usage_opts = if options.usage {
                    let defaults = UsageOptions::default();
                    UsageOptions {
                        max_depth: defaults.max_depth + explore::depth_below(roots, &walked),
                        one_file_system: config.scan.one_file_system,
                        ..defaults
                    }
                } else {
                    UsageOptions {
                        max_depth: config.scan.max_depth.unwrap_or(6),
                        max_children: 32,
                        min_bytes: config.big.min_size.0.min(1_000_000),
                        one_file_system: config.scan.one_file_system,
                    }
                };
                let mut report = usage::measure_report(
                    &walked,
                    config,
                    &MeasureConfig {
                        usage: usage_opts,
                        collect_large_files: options.big,
                        collect_large_folders: options.big && !whole_disk,
                        large_min_size: config.big.min_size.0,
                        large_limit: config.big.limit,
                    },
                    cancel,
                    |dirs, bytes| {
                        tracker.update(|activity| activity.measured(Step::Usage, dirs, bytes));
                    },
                );
                if whole_disk && options.big {
                    report
                        .large_files
                        .retain(|file| roots.iter().any(|root| file.path.starts_with(root)));
                    report.large_folders = report.tree.large_folders_within(
                        roots,
                        config.big.min_size.0,
                        config.big.limit,
                    );
                }
                let issues = if scans_artifacts {
                    Vec::new()
                } else {
                    report
                        .tree
                        .issues
                        .iter()
                        .filter(|issue| roots.iter().any(|root| issue.path.starts_with(root)))
                        .cloned()
                        .collect()
                };
                let diagnostics = report.diagnostics.clone();
                emit(Loaded::Diagnostics(diagnostics.clone()));
                if options.usage {
                    tracker.update_now(|activity| {
                        activity.finish(
                            Step::Usage,
                            started.elapsed(),
                            format!(
                                "{} in {} folders",
                                theme::bytes(report.tree.total_allocated),
                                grouped(report.tree.total_dirs)
                            ),
                        );
                    });
                    emit(Loaded::Usage(Some(report.tree)));
                }
                (
                    std::mem::take(&mut report.large_files),
                    std::mem::take(&mut report.large_folders),
                    issues,
                    diagnostics,
                )
            })
        });
        let downloads = (options.big && config.big.downloads)
            .then(|| spawn_part(scope, "downloads", || old_downloads(config)));
        let toolchains = options.toolchains.then(|| {
            spawn_part(scope, "toolchains", || {
                measure_toolchains(config, cancel, tracker)
            })
        });

        let (pins, artifact_roots) = if let Some((handle, walked)) = artifact_scan {
            let collected = walk(&handle, tracker, emit);
            let walked = walked.recv();
            if cancel.is_cancelled() {
                finished.store(true, Ordering::Relaxed);
                ticker.thread().unpark();
                return Err(CANCELLED.to_owned());
            }
            let Ok(walked) = walked else {
                finished.store(true, Ordering::Relaxed);
                ticker.thread().unpark();
                return Err("the scan stopped before finishing".to_owned());
            };
            let (pins, found_repos) = (walked.pins, walked.repositories);
            let (issues, summary, found, artifact_bytes, artifact_roots) = collected;
            let dirs = summary.progress.dirs;
            emit(Loaded::ArtifactsDone {
                issues,
                summary,
                disks: disks(roots),
            });
            tracker.update_now(|activity| {
                activity.finish(
                    Step::Folders,
                    started.elapsed(),
                    format!(
                        "{} found, {} in {} folders",
                        plural(found, "item"),
                        theme::bytes(artifact_bytes),
                        grouped(dirs)
                    ),
                );
                if options.repos {
                    activity.begin(Step::Repos, Some(found_repos.len()));
                }
            });

            if options.repos {
                spawn_part(scope, "repos", move || {
                    let checked = found_repos.len();
                    let inspected =
                        repos::inspect_all_collecting(found_repos, &config.git, cancel, |root| {
                            tracker.update(|activity| activity.advance(Step::Repos, root));
                        });
                    let failed = inspected.issues.len();
                    let repos = inspected.repositories;
                    tracker.update_now(|activity| {
                        activity.finish(
                            Step::Repos,
                            started.elapsed(),
                            if failed == 0 {
                                format!(
                                    "{} of {} worth cleaning",
                                    repos.len(),
                                    plural(checked, "repository")
                                )
                            } else {
                                format!(
                                    "{} of {} worth cleaning, {failed} could not be read",
                                    repos.len(),
                                    plural(checked, "repository")
                                )
                            },
                        );
                    });
                    emit(Loaded::Repos(repos));
                });
            }
            (pins, artifact_roots)
        } else {
            (None, Vec::new())
        };

        let usage_result = usage_pass.and_then(|handle| handle.join().ok());
        if cancel.is_cancelled() {
            finished.store(true, Ordering::Relaxed);
            ticker.thread().unpark();
            return Err(CANCELLED.to_owned());
        }

        if options.big {
            let (mut large, mut folders) = usage_result
                .as_ref()
                .map(|(files, folders, _, _)| (files.clone(), folders.clone()))
                .unwrap_or_default();
            if !artifact_roots.is_empty() {
                large.retain(|item| !artifact_roots.iter().any(|art| item.path.starts_with(art)));
                folders.retain(|folder| {
                    !artifact_roots
                        .iter()
                        .any(|art| folder.path.starts_with(art))
                });
            }
            let old = downloads
                .and_then(|downloads| downloads.join().ok())
                .unwrap_or_default();
            let big = big::candidates_with_folders(large, old, folders);
            let bytes = big.iter().map(|c| c.usage.allocated).sum();
            tracker.update_now(|activity| {
                activity.finish(
                    Step::Big,
                    started.elapsed(),
                    format!("{}, {}", plural(big.len(), "item"), theme::bytes(bytes)),
                );
            });
            emit(Loaded::Big(big));
        }

        if !scans_artifacts {
            let (issues, summary) = match usage_result {
                Some((_, _, issues, diag)) => (
                    issues,
                    Summary {
                        progress: Progress {
                            dirs: diag.dirs_visited,
                            files: diag.files_visited,
                            ..Progress::default()
                        },
                        duration: diag.elapsed,
                        cancelled: cancel.is_cancelled(),
                    },
                ),
                None => (
                    Vec::new(),
                    Summary {
                        progress: Progress::default(),
                        duration: started.elapsed(),
                        cancelled: cancel.is_cancelled(),
                    },
                ),
            };
            emit(Loaded::ArtifactsDone {
                issues,
                summary,
                disks: disks(roots),
            });
        }

        if let Some(measured) = toolchains {
            let mut toolchains = measured.join().unwrap_or_default();
            if let Some(pins) = &pins {
                toolchains::apply_pins_measured(&mut toolchains, &pins.pins);
            }
            let bytes = toolchains.iter().map(|(_, c)| c.usage.allocated).sum();
            tracker.update_now(|activity| {
                activity.finish(
                    Step::Toolchains,
                    started.elapsed(),
                    format!(
                        "{}, {}",
                        plural(toolchains.len(), "version"),
                        theme::bytes(bytes)
                    ),
                );
            });
            emit(Loaded::Toolchains(toolchains));
        }
        finished.store(true, Ordering::Relaxed);
        ticker.thread().unpark();
        Ok(())
    });
    if cancel.is_cancelled() {
        return Err(CANCELLED.to_owned());
    }
    result
}

fn spawn_part<'scope, T: Send + 'scope>(
    scope: &'scope thread::Scope<'scope, '_>,
    name: &str,
    work: impl FnOnce() -> T + Send + 'scope,
) -> thread::ScopedJoinHandle<'scope, T> {
    thread::Builder::new()
        .name(format!("kuizer-gui-{name}"))
        .spawn_scoped(scope, work)
        .expect("spawn scan part thread")
}

#[derive(Default)]
struct Streamed {
    batch: Vec<Candidate>,
    artifact_roots: Vec<PathBuf>,
    found: u64,
    bytes: u64,
    total_found: usize,
    total_bytes: u64,
    largest: Vec<Found>,
}

fn walk(
    handle: &scan::Scan,
    tracker: &Tracker,
    emit: &(dyn Fn(Loaded) + Sync),
) -> (Vec<Issue>, Summary, usize, u64, Vec<PathBuf>) {
    let streamed = RefCell::new(Streamed::default());
    let (issues, summary) = scan::collect_streaming(
        handle,
        |progress| {
            let (found, bytes, batch) = {
                let mut streamed = streamed.borrow_mut();
                let (found, bytes) = (streamed.found, streamed.bytes);
                streamed.found = 0;
                streamed.bytes = 0;
                let batch =
                    (!streamed.batch.is_empty()).then(|| std::mem::take(&mut streamed.batch));
                (found, bytes, batch)
            };
            tracker.update(|activity| {
                activity.walked = progress;
                activity.touch(Step::Folders, handle.current());
                activity.merge(found, bytes, &streamed.borrow().largest);
            });
            if let Some(batch) = batch {
                emit(Loaded::Found(batch));
            }
        },
        |candidate| {
            let batch = {
                let mut guard = streamed.borrow_mut();
                let streamed = &mut *guard;
                let bytes = candidate.usage.allocated;
                streamed.artifact_roots.push(candidate.path.clone());
                streamed.batch.push(candidate);
                streamed.found += 1;
                streamed.bytes += bytes;
                streamed.total_found += 1;
                streamed.total_bytes += bytes;
                let candidate = streamed.batch.last().expect("just added");
                if activity::beats(&streamed.largest, bytes) {
                    activity::keep(
                        &mut streamed.largest,
                        Found {
                            path: candidate.path.clone(),
                            name: candidate.rule.name.clone(),
                            bytes,
                        },
                    );
                }
                (streamed.batch.len() >= 256).then(|| std::mem::take(&mut streamed.batch))
            };
            if let Some(batch) = batch {
                emit(Loaded::Found(batch));
            }
        },
    );
    let mut streamed = streamed.into_inner();
    if !streamed.batch.is_empty() {
        emit(Loaded::Found(std::mem::take(&mut streamed.batch)));
    }
    (
        issues,
        summary,
        streamed.total_found,
        streamed.total_bytes,
        streamed.artifact_roots,
    )
}

fn disks(roots: &[PathBuf]) -> Vec<Disk> {
    scan::mount_spaces(roots, &[])
        .into_iter()
        .map(|space| Disk {
            mount: Some(space.mount),
            available: Some(space.available),
            total: Some(space.total),
        })
        .collect()
}

fn measure_caches(
    config: &Config,
    include_developer: bool,
    cancel: &Cancel,
    tracker: &Tracker,
) -> Vec<(KnownCache, Candidate)> {
    let found: Vec<KnownCache> = Locations::for_user()
        .map(|locations| {
            caches::find_excluding_with_developer(
                &locations,
                &Protected::for_user(),
                &config.catalog,
                &config.usable_excludes(),
                include_developer,
            )
        })
        .unwrap_or_default();
    tracker.update_now(|activity| activity.begin(Step::Caches, Some(found.len())));
    caches::measure_threaded(found, cancel, scan::size_threads(config), |candidate| {
        tracker.update(|activity| {
            activity.advance(Step::Caches, &candidate.path);
            if candidate.usage.entries > 0 {
                activity.record(
                    &candidate.path,
                    &candidate.rule.name,
                    candidate.usage.allocated,
                );
            }
        });
    })
}

/// @name trash_listing
/// @description Measures the home trash again on its own, so the Trash section can follow a
/// cleanup that moved items there without a full scan.
///
/// @example
/// let loaded = model::trash_listing(&config, &options);
pub fn trash_listing(config: &Config, options: &ScanOptions) -> Loaded {
    let (entries, issues) = measure_trash(&options.apply(config), &Cancel::new());
    Loaded::Trash { entries, issues }
}

fn measure_trash(
    config: &Config,
    cancel: &Cancel,
) -> (Vec<(trashcan::Folder, Candidate)>, Vec<Issue>) {
    let Some((path, layout)) = trashcan::home_trash() else {
        return (Vec::new(), Vec::new());
    };
    match trashcan::inspect(&path, layout) {
        Ok(Some(folder)) if !excluded(&config.usable_excludes(), &folder.path) => {
            (trashcan::entries(vec![folder], cancel), Vec::new())
        }
        Ok(_) => (Vec::new(), Vec::new()),
        Err(issue) => (Vec::new(), vec![issue]),
    }
}

fn old_downloads(config: &Config) -> Vec<LargeFile> {
    let Some(dir) = big::downloads_dir().filter(|dir| dir.is_dir()) else {
        return Vec::new();
    };
    let mut old = big::old_downloads(
        &dir,
        config.big.downloads_age.0,
        config.big.downloads_min_size.0,
        SystemTime::now(),
        &Protected::for_user(),
    );
    let excludes = config.usable_excludes();
    old.retain(|item| !excluded(&excludes, &item.path));
    old
}

fn excluded(excludes: &Excludes, path: &Path) -> bool {
    path.ancestors().any(|dir| excludes.path(dir))
}

fn measure_toolchains(
    config: &Config,
    cancel: &Cancel,
    tracker: &Tracker,
) -> Vec<(Toolchain, Candidate)> {
    let found: Vec<Toolchain> = toolchains::Locations::for_user()
        .map(|locations| {
            toolchains::find_excluding(
                &locations,
                &config.toolchains.tools,
                &config.usable_excludes(),
            )
        })
        .unwrap_or_default();
    tracker.update_now(|activity| activity.begin(Step::Toolchains, Some(found.len())));
    toolchains::measure_with_threads(found, cancel, scan::size_threads(config), |candidate| {
        tracker.update(|activity| {
            activity.advance(Step::Toolchains, &candidate.path);
            activity.record(
                &candidate.path,
                &candidate.rule.name,
                candidate.usage.allocated,
            );
        });
    })
}

/// @name find_duplicates
/// @description Finds duplicate files under the roots with the start screen's options laid
/// over the config, on request rather than as part of every scan. Groups are the same as a
/// scan that collects files during its walk would find. Setting `cancel` stops the walk and the
/// hashing within one file or one MiB of reading and returns no groups.
///
/// @example
/// let found = find_duplicates(&config, &roots, &options, &cancel, |stage| show(stage))?;
pub fn find_duplicates(
    config: &Config,
    roots: &[PathBuf],
    options: &ScanOptions,
    cancel: &Cancel,
    on_stage: impl FnMut(dupes::Stage),
) -> Result<Duplicates, String> {
    let config = options.apply(config);
    dupes::find_cancellable(
        &config,
        roots,
        Options::from_config(&config),
        cancel,
        on_stage,
    )
    .map_err(|error| error.to_string())
}

pub struct Outcome {
    pub removals: Vec<(Source, Removal)>,
    pub mode: DeleteMode,
    pub history_error: Option<String>,
}

impl Outcome {
    pub fn removed(&self) -> impl Iterator<Item = &(Source, Removal)> {
        self.removals
            .iter()
            .filter(|(_, removal)| removal.status == Status::Removed)
    }

    pub fn trashed(&self, source: Source) -> bool {
        source.trashed(self.mode)
    }

    pub fn failed(&self) -> impl Iterator<Item = &(Source, Removal)> {
        self.removals
            .iter()
            .filter(|(_, removal)| removal.status == Status::Failed)
    }
}

/// How far a running cleanup is. The worker writes it and the progress bar reads it.
#[derive(Debug, Default)]
pub struct Tally {
    done: AtomicUsize,
    freed: AtomicU64,
    entries_done: AtomicUsize,
    entries: AtomicUsize,
}

impl Tally {
    fn record(&self, source: Source, removal: &Removal) {
        if removal.status == Status::Removed {
            self.freed
                .fetch_add(removal.candidate.usage.allocated, Ordering::Relaxed);
        }
        if source == Source::Trash {
            self.entries.store(0, Ordering::Relaxed);
        }
        self.done.fetch_add(1, Ordering::Relaxed);
    }

    fn step(&self, done: usize, total: usize) {
        self.entries_done.store(done, Ordering::Relaxed);
        self.entries.store(total, Ordering::Relaxed);
    }

    /// @name Tally::done
    /// @description How many items are finished, removed or not.
    ///
    /// @example
    /// let label = format!("{} of {total}", tally.done());
    pub fn done(&self) -> usize {
        self.done.load(Ordering::Relaxed)
    }

    /// @name Tally::freed
    /// @description The bytes of the items removed so far.
    ///
    /// @example
    /// let freed = theme::bytes(tally.freed());
    pub fn freed(&self) -> u64 {
        self.freed.load(Ordering::Relaxed)
    }

    /// @name Tally::share
    /// @description The share of `total` items that is finished, counting the entries of the
    /// one being emptied, or `None` while there is nothing to measure yet.
    ///
    /// @example
    /// let share = tally.share(cleaning_items);
    #[allow(clippy::cast_precision_loss, reason = "a bar needs no more precision")]
    pub fn share(&self, total: usize) -> Option<f32> {
        let entries = self.entries.load(Ordering::Relaxed);
        let within = if entries == 0 {
            0.0
        } else {
            self.entries_done.load(Ordering::Relaxed) as f32 / entries as f32
        };
        let done = self.done() as f32 + within;
        (done > 0.0 && total > 0).then(|| (done / total as f32).min(1.0))
    }
}

/// @name clean
/// @description Removes every selected item through the shared executor the way `delete.mode`
/// asks: for good, or with artifacts, caches and large files moved to the trash. Toolchains and Docker objects
/// are always deleted for good. System package caches run their package tool's own cleanup
/// through a second executor, which asks for administrator rights with `pkexec` only, never
/// `sudo`, because the window has no terminal. Each batch is checked against its own guard right
/// before acting, exactly like the CLI. Trashed items are recorded as their own run in the
/// history file, so a restore of that run never lists items that cannot come back.
///
/// The runs the clean recorded are added to `history`, the history and trash snapshot on screen,
/// in memory, and the view it returns is built here, off the UI thread. Without a history on
/// screen, or when the history file could not be written, the history is read again instead.
///
/// @example
/// let (outcome, view) = clean(batches, &config.delete, &config.docker.engines, &config.system, Some((history, trash)), &stop);
pub fn clean(
    batches: Vec<Batch>,
    delete: &DeleteConfig,
    engines: &[String],
    system_config: &system::SystemConfig,
    history: Option<(std::sync::Arc<History>, TrashSnapshot)>,
    stop: &std::sync::Arc<std::sync::atomic::AtomicBool>,
    tally: &std::sync::Arc<Tally>,
) -> (Outcome, Result<HistoryView, String>) {
    let (system_batches, batches): (Vec<Batch>, Vec<Batch>) = batches
        .into_iter()
        .partition(|batch| batch.source == Source::System);
    let mut roots: Vec<PathBuf> = batches
        .iter()
        .flat_map(|batch| batch.roots.iter().cloned())
        .collect();
    roots.sort();
    roots.dedup();
    let mode = delete.mode.into();
    let mut removals = Vec::new();
    let mut finished = Vec::new();
    if !batches.is_empty() {
        let executor = Executor::new(&roots, delete)
            .with_engines(engines)
            .with_session(system::Session::graphical_only())
            .with_stop(std::sync::Arc::clone(stop))
            .with_steps({
                let tally = std::sync::Arc::clone(tally);
                std::sync::Arc::new(move |done, total| tally.step(done, total))
            });
        removals.extend(
            executor
                .run(batches, mode, |source, removal| {
                    tally.record(source, removal)
                })
                .removals,
        );
        finished.push(executor.finish());
    }
    if !system_batches.is_empty() {
        let system_config = system_config.clone();
        let tools = system::Tools::for_user();
        let session = system::Session::graphical_only();
        let remover: kuizer::delete::Remover = std::sync::Arc::new(move |_, candidate, mode| {
            system::remove_with(candidate, mode, &system_config, &tools, &session)
        });
        let executor = Executor::new(&[], delete)
            .with_remover(remover)
            .with_stop(std::sync::Arc::clone(stop));
        removals.extend(
            executor
                .run(system_batches, mode, |source, removal| {
                    tally.record(source, removal)
                })
                .removals,
        );
        finished.push(executor.finish());
    }
    let finished: Result<Vec<history::Run>, history::HistoryError> =
        finished.into_iter().try_fold(Vec::new(), |mut all, runs| {
            all.extend(runs?);
            Ok(all)
        });
    let (view, history_error) = match (finished, history) {
        (Ok(runs), Some((history, mut trash))) => {
            let mut history = std::sync::Arc::unwrap_or_clone(history);
            for run in runs {
                trash.record(&mut history, run);
            }
            (Ok(HistoryView::new(history, trash)), None)
        }
        (Ok(_), None) => (HistoryView::load(), None),
        (Err(error), _) => (HistoryView::load(), Some(error.to_string())),
    };
    let outcome = Outcome {
        removals,
        mode: delete.mode,
        history_error,
    };
    (outcome, view)
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Restored {
    pub items: usize,
    pub bytes: u64,
    pub problems: Vec<(PathBuf, String)>,
    pub history_error: Option<String>,
}

/// @name restore
/// @description Puts one cleanup run back from the trash, exactly like `kuizer restore s4`, for the
/// items that are still in the trash and not restored yet, and records the restore. Lists the
/// trash once and updates `history` in memory, so the view it returns is current without reading
/// the history file again. The view is `None` when the run or the trash cannot be found.
///
/// @example
/// let (restored, view) = restore(Arc::clone(&view.history), 4);
pub fn restore(
    history: std::sync::Arc<History>,
    session: u64,
) -> (Result<Restored, String>, Option<HistoryView>) {
    let id = format!("s{session}");
    let Some(run) = history.runs.iter().position(|run| run.id == session) else {
        return (Err(format!("the history has no cleanup {id}")), None);
    };
    let mut listing = match TrashView::list() {
        Ok(listing) => listing,
        Err(error) => return (Err(error.to_string()), None),
    };
    let mut history = std::sync::Arc::unwrap_or_clone(history);
    let trash = listing.snapshot(&history);
    let targets = history::restorable(&history, &trash, run);
    if targets.is_empty() {
        let view = HistoryView::new(history, trash);
        return (
            Err(format!("nothing from {id} is still in the trash")),
            Some(view),
        );
    }
    let restore = history::restore::restore_listed(&history, &targets, false, &mut listing);
    let restored = Restored {
        items: restore.count(RestoreStatus::Restored),
        bytes: restore.bytes(RestoreStatus::Restored),
        problems: restore
            .outcomes
            .iter()
            .filter(|outcome| outcome.status != RestoreStatus::Restored)
            .map(|outcome| {
                (
                    outcome.path.clone(),
                    outcome.reason.clone().unwrap_or_default(),
                )
            })
            .collect(),
        history_error: restore
            .record_into(&mut history)
            .err()
            .map(|error| error.to_string()),
    };
    let trash = listing.snapshot(&history);
    (Ok(restored), Some(HistoryView::new(history, trash)))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use kuizer::detect::{Kind, RuleInfo, Safety};
    use kuizer::scan::Usage;

    use super::*;

    fn candidate(id: u64, path: &str, safety: Safety) -> Candidate {
        Candidate {
            id,
            path: PathBuf::from(path),
            kind: Kind::Dir,
            rule: Arc::new(RuleInfo {
                name: "node_modules".to_owned(),
                category: Category::Dependencies,
                safety,
                ecosystem: "node".to_owned(),
            }),
            project: None,
            usage: Usage {
                allocated: id * 10,
                ..Usage::default()
            },
            newest: None,
            identity: None,
            project_last_active: None,
        }
    }

    #[test]
    fn duplicates_on_request_match_the_ones_a_scan_walk_collects() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("photos");
        for (folder, size) in [
            ("a", 8192),
            ("b", 8192),
            ("c", 9000),
            ("d", 9000),
            ("e", 5000),
        ] {
            std::fs::create_dir_all(root.join(folder)).unwrap();
            std::fs::write(root.join(folder).join("same.bin"), vec![b'z'; size]).unwrap();
        }
        std::fs::create_dir_all(root.join("site/node_modules")).unwrap();
        std::fs::write(root.join("site/package.json"), "{}").unwrap();
        std::fs::write(root.join("site/node_modules/same.bin"), vec![b'z'; 8192]).unwrap();
        let config = Config::default();
        let roots = scan::normalize_roots(&[root]);
        let options = ScanOptions::from_config(&config);
        let groups = |found: Duplicates| -> Vec<Vec<PathBuf>> {
            found
                .groups
                .into_iter()
                .map(|group| {
                    group
                        .members
                        .into_iter()
                        .map(|member| member.path)
                        .collect()
                })
                .collect()
        };

        let lazy =
            groups(find_duplicates(&config, &roots, &options, &Cancel::new(), |_| {}).unwrap());
        let applied = options.apply(&config);
        let duplicate_options = Options::from_config(&applied);
        let (handle, walked) = repos::start_scan(
            &applied,
            &roots,
            Cancel::new(),
            Some(duplicate_options),
            false,
        )
        .unwrap();
        scan::collect(&handle, |_| {});
        let files = walked.recv().unwrap().files.unwrap();
        let walked = groups(dupes::group(files, duplicate_options, |_| {}));
        assert_eq!(lazy.len(), 2);
        assert_eq!(lazy, walked);
    }

    #[test]
    fn streamed_candidates_keep_arrival_order_until_the_scan_finishes() {
        let options = ScanOptions::from_config(&Config::default());
        let mut report = Report::empty(&[], &options);
        report.apply(Loaded::Found(vec![
            candidate(1, "/p/small", Safety::Safe),
            candidate(3, "/p/large", Safety::Safe),
        ]));
        assert_eq!(
            report
                .candidates
                .iter()
                .map(|candidate| candidate.id)
                .collect::<Vec<_>>(),
            [1, 3]
        );

        report.apply(Loaded::ArtifactsDone {
            issues: Vec::new(),
            summary: Summary {
                progress: Progress::default(),
                duration: Duration::ZERO,
                cancelled: false,
            },
            disks: Vec::new(),
        });

        assert_eq!(
            report
                .candidates
                .iter()
                .map(|candidate| candidate.id)
                .collect::<Vec<_>>(),
            [3, 1]
        );
    }

    #[test]
    fn short_path_strips_the_scan_root() {
        let roots = [PathBuf::from("/p")];
        assert_eq!(short_path(Path::new("/p/a/dist"), &roots), "a/dist");
        assert_eq!(short_path(Path::new("/q/b"), &roots), "/q/b");
        assert_eq!(short_path(Path::new("/p"), &roots), "/p");
    }

    #[test]
    fn dropped_paths_leave_every_list() {
        let member = |path: &str| dupes::Member {
            path: PathBuf::from(path),
            links: Vec::new(),
            modified: None,
        };
        let group = |paths: &[&str]| dupes::Group {
            size: 10,
            allocated: 10,
            hash: String::new(),
            verified: true,
            members: paths.iter().map(|path| member(path)).collect(),
        };
        let mut report = Report {
            roots: vec![PathBuf::from("/p")],
            options: ScanOptions::from_config(&Config::default()),
            candidates: vec![
                candidate(1, "/p/a/node_modules", Safety::Safe),
                candidate(2, "/p/b/node_modules", Safety::Safe),
            ],
            issues: vec![Issue {
                path: PathBuf::from("/p/a/node_modules/locked"),
                kind: scan::IssueKind::PermissionDenied,
                message: String::new(),
            }],
            summary: Summary {
                progress: Progress::default(),
                duration: std::time::Duration::ZERO,
                cancelled: false,
            },
            caches: Vec::new(),
            toolchains: Vec::new(),
            docker: Vec::new(),
            docker_issues: Vec::new(),
            repos: Vec::new(),
            trash: Vec::new(),
            trash_issues: Vec::new(),
            system: Vec::new(),
            system_issues: Vec::new(),
            big: Vec::new(),
            usage: None,
            walk_diagnostics: None,
            duplicates: Some(Duplicates {
                groups: vec![
                    group(&["/p/a/node_modules/x", "/p/b/x"]),
                    group(&["/p/a/node_modules/y", "/p/b/y", "/p/c/y"]),
                ],
                issues: Vec::new(),
                files: 5,
                duration: std::time::Duration::ZERO,
            }),
            history: Err(String::new()),
            disks: Vec::new(),
            scanned: SystemTime::now(),
        };
        report.drop_paths(&[PathBuf::from("/p/a/node_modules")]);
        assert_eq!(report.candidates.len(), 1);
        assert_eq!(report.candidates[0].id, 2);
        assert!(report.issues.is_empty());
        let groups = &report.duplicates.as_ref().unwrap().groups;
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].members.len(), 2);
    }

    #[test]
    fn report_groups_by_category_and_project() {
        let mut first = candidate(1, "/p/a/node_modules", Safety::Safe);
        first.project = Some(PathBuf::from("/p/a"));
        let mut second = candidate(4, "/p/a/dist", Safety::Review);
        second.project = Some(PathBuf::from("/p/a"));
        let report = Report {
            roots: vec![PathBuf::from("/p")],
            options: ScanOptions::from_config(&Config::default()),
            candidates: vec![first, second],
            issues: Vec::new(),
            summary: Summary {
                progress: Progress::default(),
                duration: std::time::Duration::ZERO,
                cancelled: false,
            },
            caches: Vec::new(),
            toolchains: Vec::new(),
            docker: Vec::new(),
            docker_issues: Vec::new(),
            repos: Vec::new(),
            trash: Vec::new(),
            trash_issues: Vec::new(),
            system: Vec::new(),
            system_issues: Vec::new(),
            big: Vec::new(),
            usage: None,
            walk_diagnostics: None,
            duplicates: None,
            history: Err(String::new()),
            disks: Vec::new(),
            scanned: SystemTime::now(),
        };
        assert_eq!(report.total(None), 50);
        assert_eq!(report.total(Some(Safety::Review)), 40);
        let projects = report.by_project();
        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].bytes, 50);
        assert_eq!(projects[0].count, 2);
        let categories = report.by_category();
        assert_eq!(categories.len(), 1);
        assert_eq!(categories[0].count, 2);
    }

    #[test]
    #[ignore = "runs inside isolated_deletion_cases"]
    fn the_trash_and_large_files_load_without_excluded_or_deleted_paths_inside() {
        let Some(base) = std::env::var_os("KUIZER_GUI_TEST_BASE").map(PathBuf::from) else {
            return;
        };
        let home = base.join("home");
        let root = base.join("sources");
        let _ = std::fs::remove_dir_all(&home);
        let _ = std::fs::remove_dir_all(&root);
        let trash_files = home.join(".local/share/Trash/files");
        std::fs::create_dir_all(&trash_files).unwrap();
        std::fs::write(trash_files.join("old.txt"), b"gone").unwrap();
        std::fs::create_dir_all(home.join(".config")).unwrap();
        std::fs::write(
            home.join(".config/user-dirs.dirs"),
            "XDG_DOWNLOAD_DIR=\"$HOME/Downloads\"\n",
        )
        .unwrap();
        let downloads = home.join("Downloads");
        std::fs::create_dir_all(&downloads).unwrap();
        let setup = downloads.join("setup.iso");
        std::fs::write(&setup, vec![1u8; 70_000]).unwrap();
        std::fs::File::options()
            .write(true)
            .open(&setup)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(200 * 86_400))
            .unwrap();
        std::fs::create_dir_all(&root).unwrap();
        let video = root.join("video.mkv");
        std::fs::write(&video, vec![2u8; 80_000]).unwrap();
        std::fs::write(root.join("notes.txt"), b"small").unwrap();

        let mut config = Config::default();
        config.big.min_size = kuizer::units::ByteSize(65_536);
        config.big.downloads_min_size = kuizer::units::ByteSize(65_536);
        let options = ScanOptions {
            caches: false,
            toolchains: false,
            docker: false,
            repos: false,
            system: false,
            whole_disk: false,
            ..ScanOptions::from_config(&config)
        };
        let roots = scan::normalize_roots(&[root]);
        let parts = std::sync::Mutex::new(Vec::new());
        load(
            &config,
            &roots,
            &options,
            &Cancel::new(),
            &Tracker::new(|_| {}),
            &|loaded| {
                if matches!(loaded, Loaded::Trash { .. } | Loaded::Big(_)) {
                    parts.lock().unwrap().push(loaded);
                }
            },
        )
        .unwrap();
        let parts = parts.into_inner().unwrap();
        assert_eq!(parts.len(), 2);

        for mut loaded in parts {
            match &loaded {
                Loaded::Trash { entries, .. } => {
                    assert_eq!(entries.len(), 1);
                    assert_eq!(entries[0].0.items, 1);
                    let trash = entries[0].1.path.clone();
                    let gone = HashMap::from([(Source::Trash, HashSet::from([trash]))]);
                    loaded.without(&[], &gone);
                    assert!(matches!(&loaded, Loaded::Trash { entries, .. } if entries.is_empty()));
                }
                Loaded::Big(big) => {
                    let mut names: Vec<&str> = big
                        .iter()
                        .map(|candidate| candidate.rule.name.as_str())
                        .collect();
                    names.sort_unstable();
                    assert_eq!(names, ["large-file", "old-download"]);
                    loaded.without(std::slice::from_ref(&downloads), &HashMap::new());
                    let Loaded::Big(big) = &loaded else {
                        unreachable!()
                    };
                    assert_eq!(big.len(), 1);
                    assert!(big[0].path.ends_with("video.mkv"));
                    let gone = HashMap::from([(Source::Big, HashSet::from([big[0].path.clone()]))]);
                    loaded.without(&[], &gone);
                    assert!(matches!(&loaded, Loaded::Big(big) if big.is_empty()));
                }
                _ => unreachable!(),
            }
        }
    }
}
