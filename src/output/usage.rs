use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::SCHEMA_VERSION;
use super::json::{IssueJson, issues_json, lossy_path, lossy_paths};
use super::style::{bold, dim};
use super::text::{display_path, print_issues};
use crate::platform;
use crate::units::ByteSize;
use crate::usage::{UsageNode, UsageTree};

#[derive(Debug, Clone, Copy)]
pub struct View<'a> {
    pub apparent: bool,
    pub depth: usize,
    pub scanned: &'a [PathBuf],
}

impl View<'_> {
    fn expands(self, node: &UsageNode, level: usize) -> bool {
        if self.scanned.is_empty() {
            return level < self.depth;
        }
        self.scanned.iter().any(|scanned| {
            if scanned.starts_with(&node.path) {
                return scanned != &node.path || self.depth > 0;
            }
            node.path
                .strip_prefix(scanned)
                .is_ok_and(|below| below.components().count() < self.depth)
        })
    }

    fn marks(self, node: &UsageNode) -> bool {
        self.scanned.contains(&node.path)
    }

    fn size(self, node: &UsageNode) -> u64 {
        if self.apparent {
            node.apparent
        } else {
            node.allocated
        }
    }

    fn other(self, node: &UsageNode) -> u64 {
        if !self.apparent {
            return node.other_bytes;
        }
        if node.other_count == 0 {
            return 0;
        }
        let kept: u64 = node.children.iter().map(|child| child.apparent).sum();
        node.apparent.saturating_sub(kept)
    }
}

#[allow(
    clippy::cast_precision_loss,
    reason = "a share rounds to one decimal, so precision past 2^53 bytes does not matter"
)]
fn share(part: u64, whole: u64) -> String {
    if whole == 0 {
        return "-".to_owned();
    }
    format!("{:.1}%", part as f64 * 100.0 / whole as f64)
}

fn write_row(out: &mut impl Write, size: u64, whole: u64, name: &str) -> io::Result<()> {
    writeln!(
        out,
        "{}  {:>6}  {name}",
        bold(&format!("{:>10}", ByteSize(size).to_string())),
        share(size, whole),
    )
}

fn write_node(
    out: &mut impl Write,
    node: &UsageNode,
    whole: u64,
    level: usize,
    view: View,
) -> io::Result<()> {
    let mut name = if level == 0 {
        display_path(&node.path)
    } else {
        platform::sanitize_text(&node.name)
    };
    if node.is_dir {
        if !name.ends_with('/') {
            name.push('/');
        }
        if node.unreadable() {
            name.push(' ');
            name.push_str(&dim("[needs root]"));
        } else if view.marks(node) {
            name.push(' ');
            name.push_str(&dim("[measured]"));
        } else if node.protected && level > 0 {
            name.push(' ');
            name.push_str(&dim("[protected]"));
        }
    }
    let indent = "  ".repeat(level);
    write_row(out, view.size(node), whole, &format!("{indent}{name}"))?;
    if !view.expands(node, level) {
        return Ok(());
    }
    let mut children: Vec<&UsageNode> = node.children.iter().collect();
    if view.apparent {
        children.sort_by(|a, b| {
            b.apparent
                .cmp(&a.apparent)
                .then_with(|| a.name.cmp(&b.name))
        });
    }
    for child in children {
        write_node(out, child, view.size(node), level + 1, view)?;
    }
    let other = view.other(node);
    if other > 0 {
        let noun = if node.other_count == 1 {
            "item"
        } else {
            "items"
        };
        let label = dim(&format!("other ({} {noun})", node.other_count));
        write_row(out, other, view.size(node), &format!("{indent}  {label}"))?;
    }
    Ok(())
}

fn write_tree(out: &mut impl Write, tree: &UsageTree, view: View) -> io::Result<()> {
    let header = format!("{:>10}  {:>6}  NAME", "SIZE", "SHARE");
    writeln!(out, "{}", dim(&header))?;
    let mut roots: Vec<&UsageNode> = tree.roots.iter().collect();
    roots.sort_by_key(|root| std::cmp::Reverse(view.size(root)));
    let total = roots.iter().map(|root| view.size(root)).sum();
    for root in roots {
        write_node(out, root, total, 0, view)?;
    }
    Ok(())
}

fn summary(tree: &UsageTree, view: View) -> String {
    let allocated = ByteSize(tree.total_allocated);
    let apparent = ByteSize(tree.total_apparent);
    let (shown, shown_label, rest, rest_label) = if view.apparent {
        (apparent, "apparent", allocated, "on disk")
    } else {
        (allocated, "on disk", apparent, "apparent")
    };
    let files = if tree.total_files == 1 {
        "file"
    } else {
        "files"
    };
    let dirs = if tree.total_dirs == 1 {
        "folder"
    } else {
        "folders"
    };
    format!(
        "{} {shown_label} ({rest} {rest_label}) in {} {files} and {} {dirs}",
        bold(&shown.to_string()),
        tree.total_files,
        tree.total_dirs,
    )
}

pub fn print_usage(tree: &UsageTree, view: View, quiet: bool) {
    if tree.cancelled {
        eprintln!("kuizer: stopped by Ctrl-C, sizes are partial");
    }
    if tree.roots.is_empty() {
        println!("Nothing measured");
    } else {
        let mut out = BufWriter::new(io::stdout().lock());
        let _ = write_tree(&mut out, tree, view);
    }
    if quiet {
        return;
    }
    if !tree.roots.is_empty() {
        println!("\n{}", summary(tree, view));
    }
    print_issues(&tree.issues);
}

#[derive(Serialize)]
struct NodeJson<'a> {
    #[serde(serialize_with = "lossy_path")]
    path: &'a Path,
    name: &'a str,
    allocated: u64,
    apparent: u64,
    files: u64,
    dirs: u64,
    is_dir: bool,
    protected: bool,
    other_bytes: u64,
    other_count: u64,
    locked: u64,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    path_lossy: bool,
    children: Vec<NodeJson<'a>>,
}

impl<'a> NodeJson<'a> {
    fn new(node: &'a UsageNode) -> Self {
        Self {
            path: &node.path,
            name: &node.name,
            allocated: node.allocated,
            apparent: node.apparent,
            files: node.files,
            dirs: node.dirs,
            is_dir: node.is_dir,
            protected: node.protected,
            other_bytes: node.other_bytes,
            other_count: node.other_count,
            locked: node.locked,
            path_lossy: node.path.to_str().is_none(),
            children: node.children.iter().map(Self::new).collect(),
        }
    }
}

#[derive(Serialize)]
struct UsageReport<'a> {
    version: u32,
    command: &'static str,
    #[serde(serialize_with = "lossy_paths")]
    roots: &'a [PathBuf],
    #[serde(serialize_with = "lossy_paths")]
    scanned: &'a [PathBuf],
    allocated: u64,
    apparent: u64,
    files: u64,
    dirs: u64,
    cancelled: bool,
    tree: Vec<NodeJson<'a>>,
    issues: Vec<IssueJson<'a>>,
}

/// @name usage_report
/// @description Serializes a measured usage tree as the `usage` JSON report. `roots` are the
/// folders walked, `scanned` the folders asked for, which sit inside them when the whole disk
/// was measured. Paths that are not UTF-8 are converted and their node carries `path_lossy`.
///
/// @example
/// println!("{}", output::usage::usage_report(&walked, &roots, &tree)?);
pub fn usage_report(
    roots: &[PathBuf],
    scanned: &[PathBuf],
    tree: &UsageTree,
) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(&UsageReport {
        version: SCHEMA_VERSION,
        command: "usage",
        roots,
        scanned,
        allocated: tree.total_allocated,
        apparent: tree.total_apparent,
        files: tree.total_files,
        dirs: tree.total_dirs,
        cancelled: tree.cancelled,
        tree: tree.roots.iter().map(NodeJson::new).collect(),
        issues: issues_json(&tree.issues),
    })
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    use super::*;

    fn node(path: &str, allocated: u64, apparent: u64, children: Vec<UsageNode>) -> UsageNode {
        let path = PathBuf::from(path);
        UsageNode {
            name: path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
            path,
            allocated,
            apparent,
            files: 1,
            dirs: 0,
            is_dir: !children.is_empty(),
            protected: false,
            other_bytes: 0,
            other_count: 0,
            locked: 0,
            newest: None,
            children,
        }
    }

    fn tree() -> UsageTree {
        let deep = node("/data/keep/deep.bin", 2_000, 100, Vec::new());
        let mut keep = node("/data/keep", 3_000, 200, vec![deep]);
        keep.protected = true;
        let sparse = node("/data/sparse.img", 1_000, 7_000, Vec::new());
        let mut root = node("/data", 8_000, 8_000, vec![keep, sparse]);
        root.protected = true;
        root.other_bytes = 4_000;
        root.other_count = 3;
        UsageTree {
            roots: vec![root],
            total_allocated: 8_000,
            total_apparent: 8_000,
            total_files: 5,
            total_dirs: 2,
            issues: Vec::new(),
            cancelled: false,
        }
    }

    fn lines(view: View) -> Vec<String> {
        let mut out = Vec::new();
        write_tree(&mut out, &tree(), view).expect("writes");
        String::from_utf8(out)
            .expect("utf8")
            .lines()
            .skip(1)
            .map(str::to_owned)
            .collect()
    }

    fn row<'a>(lines: &'a [String], name: &str) -> (usize, &'a str) {
        let index = lines
            .iter()
            .position(|line| line.contains(name))
            .unwrap_or_else(|| panic!("no {name} in {lines:?}"));
        (index, &lines[index])
    }

    #[test]
    fn indents_children_with_their_share_and_rolls_up_the_rest() {
        let lines = lines(View {
            apparent: false,
            depth: 3,
            scanned: &[],
        });
        let (_, text) = row(&lines, "/data/");
        assert!(text.contains("100.0%") && !text.contains("[protected]"));
        let (keep, text) = row(&lines, "keep/");
        assert!(text.contains("37.5%    keep/"));
        assert!(text.contains("[protected]"));
        let (deep, text) = row(&lines, "deep.bin");
        assert!(text.contains("66.7%      deep.bin"));
        let (sparse, _) = row(&lines, "sparse.img");
        let (other, text) = row(&lines, "other (3 items)");
        assert!(text.contains("50.0%"));
        assert!(keep < deep && deep < sparse && sparse < other);
    }

    #[test]
    fn apparent_view_sorts_and_measures_by_apparent_size() {
        let lines = lines(View {
            apparent: true,
            depth: 1,
            scanned: &[],
        });
        let (sparse, text) = row(&lines, "sparse.img");
        assert!(text.contains("87.5%"));
        assert!(sparse < row(&lines, "keep/").0);
        assert!(row(&lines, "other (3 items)").1.contains("800 B"));
        assert!(lines.iter().all(|line| !line.contains("deep.bin")));
    }

    #[test]
    fn whole_disk_view_opens_only_the_trail_and_the_measured_folder() {
        let scanned = [PathBuf::from("/data/keep")];
        let open = lines(View {
            apparent: false,
            depth: 1,
            scanned: &scanned,
        });
        assert!(row(&open, "keep/").1.contains("[measured]"));
        assert!(row(&open, "deep.bin").1.contains("66.7%"));
        assert!(row(&open, "sparse.img").1.contains("12.5%"));

        let closed = lines(View {
            apparent: false,
            depth: 0,
            scanned: &scanned,
        });
        assert!(closed.iter().all(|line| !line.contains("deep.bin")));
    }

    #[test]
    fn report_has_the_published_fields_and_converts_odd_paths() {
        let mut tree = tree();
        tree.roots[0].children[1].path = PathBuf::from(OsStr::from_bytes(b"/data/bad\xff.img"));
        let report: serde_json::Value = serde_json::from_str(
            &usage_report(&[PathBuf::from("/data")], &[PathBuf::from("/data")], &tree)
                .expect("serializes"),
        )
        .expect("valid JSON");
        let schema: serde_json::Value =
            serde_json::from_str(include_str!("../../docs/report.schema.json"))
                .expect("published schema");
        for (definition, value) in [("usage", &report), ("usageNode", &report["tree"][0])] {
            for field in schema["$defs"][definition]["required"]
                .as_array()
                .expect("required fields")
            {
                let name = field.as_str().expect("field name");
                assert!(value.get(name).is_some(), "{definition} misses {name}");
            }
        }
        assert_eq!(report["version"], schema["$defs"]["version"]["const"]);
        assert_eq!(report["tree"][0]["children"][1]["path_lossy"], true);
        assert!(report["tree"][0].get("path_lossy").is_none());
    }
}
