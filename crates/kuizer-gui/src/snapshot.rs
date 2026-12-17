use std::path::PathBuf;
use std::time::SystemTime;

use kuizer::history::TrashSnapshot;
use kuizer::snapshot::{self as core, SavedHistory};

use crate::model::{Disk, HistoryView, Loaded, Report};
use crate::start::ScanOptions;

pub use kuizer::snapshot::{Forgotten, Snapshots, age_label};

pub struct Recorder(core::Recorder);

impl Recorder {
    pub fn new(roots: &[PathBuf], options: &ScanOptions, forgotten: Forgotten) -> Self {
        Self(core::Recorder::new(roots, options, forgotten))
    }

    pub fn record(&self, loaded: &Loaded) {
        match loaded {
            Loaded::Found(candidates) => self.0.record_candidates(candidates),
            Loaded::Artifacts {
                candidates,
                issues,
                summary,
                disks,
            } => self
                .0
                .record_artifacts(candidates, issues, summary, &disk_values(disks)),
            Loaded::ArtifactsDone {
                issues,
                summary,
                disks,
            } => self
                .0
                .record_artifact_metadata(issues, summary, &disk_values(disks)),
            Loaded::Caches(caches) => self.0.record_caches(caches),
            Loaded::Toolchains(toolchains) => self.0.record_toolchains(toolchains),
            Loaded::Docker { entries, issues } => self.0.record_docker(entries, issues),
            Loaded::Repos(repositories) => self.0.record_repositories(repositories),
            Loaded::Trash { entries, issues } => self.0.record_trash(entries, issues),
            Loaded::System { entries, issues } => self.0.record_system(entries, issues),
            Loaded::Big(candidates) => self.0.record_big(candidates),
            Loaded::Usage(tree) => {
                if let Some(tree) = tree {
                    self.0.record_usage(tree);
                }
            }
            Loaded::Diagnostics(_) => {}
            Loaded::History(history) => self.0.record_history(
                history
                    .as_ref()
                    .map(|view| SavedHistory {
                        history: (*view.history).clone(),
                        kept: view.trash.kept.clone(),
                        trash_known: view.trash.known,
                    })
                    .map_err(Clone::clone),
            ),
        }
    }

    pub fn save(self, snapshots: &Snapshots, scanned: SystemTime) {
        self.0.save(snapshots, scanned);
    }
}

pub fn load(snapshots: &Snapshots, roots: &[PathBuf], options: &ScanOptions) -> Option<Report> {
    let saved = snapshots.load(roots, options)?;
    let history = saved.history.map(|saved| {
        let trash = TrashSnapshot::new(&saved.history, saved.trash_known.then_some(saved.kept));
        HistoryView::new(saved.history, trash)
    });
    let mut mounts = kuizer::scan::mount_spaces(&saved.roots, &[])
        .into_iter()
        .map(|space| space.mount);
    let disks = saved
        .disks
        .into_iter()
        .map(|(available, total)| Disk {
            mount: mounts.next(),
            available,
            total,
        })
        .collect();
    Some(Report {
        roots: saved.roots,
        options: saved.options,
        candidates: saved.candidates,
        issues: saved.issues,
        summary: saved.summary,
        caches: saved.caches,
        toolchains: saved.toolchains,
        docker: kuizer::docker::entries(saved.docker),
        docker_issues: saved.docker_issues,
        repos: saved.repos,
        trash: saved.trash,
        trash_issues: saved.trash_issues,
        system: saved.system,
        system_issues: saved.system_issues,
        big: saved.big,
        usage: saved.usage,
        walk_diagnostics: None,
        duplicates: None,
        history,
        disks,
        scanned: saved.saved,
    })
}

fn disk_values(disks: &[Disk]) -> Vec<(Option<u64>, Option<u64>)> {
    disks
        .iter()
        .map(|disk| (disk.available, disk.total))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::Arc;

    use kuizer::config::Config;
    use kuizer::detect::{Category, Kind, RuleInfo, Safety};
    use kuizer::scan::{Candidate, Usage};
    use kuizer::system::{Item, Manager};
    use kuizer::trashcan::{Folder, Layout};

    use super::*;

    fn candidate(id: u64, path: &Path, category: Category) -> Candidate {
        Candidate {
            id,
            path: path.to_path_buf(),
            kind: Kind::Dir,
            rule: Arc::new(RuleInfo {
                name: "test".to_owned(),
                category,
                safety: Safety::Review,
                ecosystem: "test".to_owned(),
            }),
            project: None,
            usage: Usage {
                allocated: id * 1000,
                ..Usage::default()
            },
            newest: None,
            identity: None,
            project_last_active: None,
        }
    }

    fn save(dir: &Path, roots: &[PathBuf], options: &ScanOptions) -> Snapshots {
        let snapshots = Snapshots::new(Some(dir.join("scans")));
        let recorder = Recorder::new(roots, options, Forgotten::default());
        let trash = dir.join("Trash");
        recorder.record(&Loaded::Artifacts {
            candidates: vec![candidate(
                1,
                &dir.join("site/node_modules"),
                Category::Dependencies,
            )],
            issues: Vec::new(),
            summary: kuizer::scan::Summary {
                progress: Default::default(),
                duration: std::time::Duration::ZERO,
                cancelled: false,
            },
            disks: Vec::new(),
        });
        recorder.record(&Loaded::Trash {
            entries: vec![(
                Folder {
                    path: trash.clone(),
                    items: 3,
                    layout: Layout::Freedesktop,
                },
                candidate(1, &trash, Category::Trash),
            )],
            issues: Vec::new(),
        });
        let item = Item {
            manager: Manager::Pacman,
            id: "pkg".to_owned(),
            label: "Package cache".to_owned(),
            bytes: 4096,
            size_known: true,
            safety: Safety::Review,
            needs_root: true,
            note: String::new(),
        };
        let system = item.candidate(1);
        recorder.record(&Loaded::System {
            entries: vec![(item, system)],
            issues: vec!["flatpak timed out".to_owned()],
        });
        recorder.record(&Loaded::Big(vec![candidate(
            2,
            &dir.join("video.mkv"),
            Category::Files,
        )]));
        recorder.save(&snapshots, SystemTime::now());
        snapshots
    }

    #[test]
    fn a_saved_scan_brings_back_the_trash_system_and_large_files() {
        let dir = tempfile::tempdir().unwrap();
        let roots = vec![dir.path().to_path_buf()];
        let options = ScanOptions::from_config(&Config::default());
        let snapshots = save(dir.path(), &roots, &options);

        let report = load(&snapshots, &roots, &options).expect("the saved scan");
        assert_eq!(report.trash.len(), 1);
        assert_eq!(report.trash[0].0.items, 3);
        assert_eq!(report.system.len(), 1);
        assert_eq!(report.system_issues, ["flatpak timed out"]);
        assert_eq!(report.big.len(), 1);
        assert!(report.big[0].path.ends_with("video.mkv"));

        let narrowed = ScanOptions {
            trash: false,
            system: false,
            big: false,
            ..options
        };
        let report = load(&snapshots, &roots, &narrowed).expect("the saved scan");
        assert!(report.trash.is_empty() && report.system.is_empty() && report.big.is_empty());
        assert_eq!(report.candidates.len(), 1);
    }

    #[test]
    fn a_saved_usage_tree_forgets_what_was_removed() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("work");
        let media = root.join("media");
        std::fs::create_dir_all(&media).unwrap();
        let video = media.join("talk.mkv");
        std::fs::write(&video, vec![1u8; 2_000_000]).unwrap();
        let roots = vec![root.clone()];
        let config = Config::default();
        let tree = kuizer::usage::measure(
            &roots,
            &config,
            &kuizer::usage::UsageOptions::default(),
            &kuizer::scan::Cancel::new(),
            |_, _| {},
        );
        assert!(tree.roots.iter().any(|node| node.find(&video).is_some()));
        let options = ScanOptions::from_config(&config);
        let snapshots = Snapshots::new(Some(dir.path().join("scans")));
        let recorder = Recorder::new(&roots, &options, Forgotten::default());
        recorder.record(&Loaded::Usage(Some(tree)));
        recorder.save(&snapshots, SystemTime::now());

        snapshots.forget(&roots, &std::collections::HashSet::from([video.clone()]));
        let report = load(&snapshots, &roots, &options).expect("the saved scan");
        let tree = report.usage.expect("the saved tree");
        assert!(tree.roots.iter().all(|node| node.find(&video).is_none()));

        let narrowed = ScanOptions {
            usage: false,
            ..options
        };
        let report = load(&snapshots, &roots, &narrowed).expect("the saved scan");
        assert!(
            report.usage.is_none(),
            "a scan without the explorer drops it"
        );
    }

    #[test]
    fn a_scan_saved_before_the_new_sources_still_loads() {
        let dir = tempfile::tempdir().unwrap();
        let roots = vec![dir.path().to_path_buf()];
        let options = ScanOptions::from_config(&Config::default());
        save(dir.path(), &roots, &options);
        let files: Vec<PathBuf> = std::fs::read_dir(dir.path().join("scans"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        assert_eq!(files.len(), 1);
        let mut saved: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&files[0]).unwrap()).unwrap();
        let fields = saved.as_object_mut().unwrap();
        for key in [
            "trash",
            "trash_issues",
            "system",
            "system_issues",
            "big",
            "usage",
        ] {
            fields.remove(key);
        }
        if let Some(options) = fields.get_mut("options").and_then(|o| o.as_object_mut()) {
            for key in ["trash", "system", "big", "usage"] {
                options.remove(key);
            }
        }
        std::fs::write(&files[0], serde_json::to_vec(&saved).unwrap()).unwrap();

        let snapshots = Snapshots::new(Some(dir.path().join("scans")));
        let report = load(&snapshots, &roots, &options).expect("the older saved scan");
        assert_eq!(report.candidates.len(), 1);
        assert!(report.trash.is_empty() && report.system.is_empty() && report.big.is_empty());
    }
}
