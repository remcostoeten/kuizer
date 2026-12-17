use super::*;

/// How many items the overview lists by name.
const WIN_ROWS: usize = 5;
/// How many folders the overview lists by name.
const FOLDER_ROWS: usize = 6;
/// How many bars the smaller breakdowns of the artifacts show.
const BREAKDOWN_ROWS: usize = 6;

impl Kuizer {
    pub(super) fn render_overview(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(report) = self.report() else {
            return div().into_any_element();
        };
        if self.list.map.shown {
            return self.render_map(cx);
        }
        if self.list.projects_view {
            return self.render_projects(cx);
        }
        let figures = &self.session.report_stats;
        let charts = figures.charts(report);
        let growth = self.overview_growth(report);
        let artifacts = figures.artifacts.all.count > 0;
        let mut part = 0;
        let mut band = |name: &str| {
            part += 1;
            ui::hatch(format!("{part:02} / {name}")).mx(unit(-space::PAGE))
        };
        scroll("overview")
            .gap(unit(space::XXL))
            .child(overview_hero(report, figures))
            .child(band("RECLAIM"))
            .child(pair(
                self.overview_wins(report, cx),
                self.overview_sections(cx),
            ))
            .child(band("DISK ACTIVITY"))
            .child(pair(
                self.overview_folders(report, cx),
                overview_removed(charts),
            ))
            .when_some(growth, |this, growth| {
                this.child(band("GROWTH")).child(growth)
            })
            .when(artifacts, |this| {
                this.child(band("PROJECT ARTIFACTS"))
                    .child(overview_artifacts(report, figures, charts))
            })
            .child(scan_footnote(report))
            .into_any_element()
    }

    /// Why the biggest safe wins cannot be selected, or `None` when there are some.
    pub(super) fn wins_blocked(&self) -> Option<&'static str> {
        let report = self.report()?;
        self.session
            .report_stats
            .charts(report)
            .wins
            .0
            .is_empty()
            .then_some("No safe items to select")
    }

    /// Selects the biggest safe wins from every list and opens the list of the largest one,
    /// where Delete removes the whole selection.
    pub(super) fn select_wins(&mut self, cx: &mut Context<Self>) {
        let Some(report) = self.report() else {
            return;
        };
        let keys = self.session.report_stats.charts(report).wins.0.clone();
        let Some(&(source, id)) = keys.first() else {
            return;
        };
        let largest = self.target_tab(&Target::Item(source, id, PathBuf::new()));
        for key in keys {
            self.select(key);
        }
        self.go_to(largest, cx);
        if largest.grades() && self.list.safety == Some(Safety::Review) {
            self.list.safety = None;
            self.filtered();
        }
    }

    /// The first step to take: the largest safe items, one key away from being selected.
    fn overview_wins(&self, report: &Report, cx: &mut Context<Self>) -> Div {
        let (keys, bytes) = &self.session.report_stats.charts(report).wins;
        let picks: Vec<(Source, &Candidate)> = keys
            .iter()
            .filter_map(|&key| Some((key.0, self.session.index.find(report, key)?)))
            .collect();
        let outside = picks
            .iter()
            .filter(|(_, candidate)| !report.holds(&candidate.path))
            .count();
        let mut count = plural(keys.len(), "item");
        if outside > 0 {
            count.push_str(&format!(" · {outside} outside the scanned folders"));
        }
        let key = self.hint(&Command::SelectWins);
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .px(unit(space::L))
            .py(unit(space::L))
            .child(ui::title("Biggest safe wins"))
            .child(ui::note(count.to_uppercase()));
        let rows =
            picks
                .into_iter()
                .take(WIN_ROWS)
                .enumerate()
                .map(|(index, (source, candidate))| {
                    let tab = self.target_tab(&Target::Item(source, candidate.id, PathBuf::new()));
                    div()
                        .id(("win", index))
                        .flex()
                        .items_center()
                        .gap(unit(space::INSET))
                        .h(unit(size::WIN))
                        .px(unit(space::L))
                        .border_t_1()
                        .border_color(theme::border())
                        .tip(tooltip::path(&candidate.path))
                        .child(icon::view(tab.icon(), theme::faint()))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .truncate()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(model::short_path(&candidate.path, &report.roots)),
                                )
                                .child(
                                    ui::note(format!("{} · {}", tab.label(), candidate.rule.name))
                                        .truncate(),
                                ),
                        )
                        .child(ui::figure(theme::bytes(candidate.usage.allocated)))
                });
        let footer = div()
            .flex()
            .items_center()
            .justify_between()
            .px(unit(space::L))
            .py(unit(space::INSET))
            .border_t_1()
            .border_color(theme::border())
            .child(
                self.icon_button(
                    "overview-wins-select",
                    Icon::Check,
                    "Select safe wins",
                    ButtonKind::Primary,
                    self.blocked(&Command::SelectWins).is_none(),
                    cx,
                    |app, _, cx| app.select_wins(cx),
                )
                .tip(
                    Tooltip::new(
                        "Selects them and opens the list of the largest one. Nothing is deleted yet",
                    )
                    .keys(&[&key])
                    .build(),
                ),
            )
            .child(ui::note(theme::bytes(*bytes)));
        ui::frame(
            div()
                .debug_selector(|| "overview-wins".to_owned())
                .child(header)
                .children(rows)
                .when(keys.is_empty(), |this| {
                    this.child(ui::empty(if self.refreshing() {
                        "No safe items found yet, the scan is still running"
                    } else {
                        "No safe items in this scan"
                    }))
                })
                .child(footer),
        )
    }

    /// The sections that can free space, largest first, each a way into its list.
    fn overview_sections(&self, cx: &mut Context<Self>) -> Div {
        let mut sections: Vec<(Tab, u64)> = Tab::ALL
            .into_iter()
            .filter_map(|tab| Some((tab, self.tab_bytes(tab)?)))
            .filter(|(_, bytes)| *bytes > 0)
            .collect();
        sections.sort_by_key(|(_, bytes)| std::cmp::Reverse(*bytes));
        let largest = sections.first().map_or(0, |(_, bytes)| *bytes);
        let count = sections.len();
        let rows = sections
            .into_iter()
            .enumerate()
            .map(|(index, (tab, bytes))| {
                let label = match self.tab_reach(tab) {
                    Some(reach) => format!("{} · {reach}", tab.label()),
                    None => tab.label().to_owned(),
                };
                let row = ui::bar_row(
                    label,
                    theme::bytes(bytes),
                    theme::share(bytes, largest),
                    theme::bar_mid(),
                )
                .id(("overview-section", index))
                .debug_selector(move || format!("overview-section-{index}"))
                .relative()
                .cursor_pointer()
                .tip(tooltip::term(tab.term()));
                self.control(row, cx, move |app, _, cx| app.go_to(tab, cx))
            });
        div()
            .flex()
            .flex_col()
            .child(ui::section_header(
                "Where the space is",
                ui::note(plural(count, "section").to_uppercase()),
            ))
            .children(rows)
            .when(count == 0, |this| {
                this.child(ui::empty("Nothing to clean up found"))
            })
    }

    /// The folders that take the most space, or the projects when the scan did not measure
    /// folders.
    fn overview_folders(&self, report: &Report, cx: &mut Context<Self>) -> Div {
        let explore = self
            .button(
                "overview-explore",
                "Explore",
                ButtonKind::Ghost,
                true,
                cx,
                |app, _, cx| app.go_to(Tab::DiskUsage, cx),
            )
            .child(icon::sized(Icon::Arrow, theme::muted(), size::CHECK));
        let mut folders: Vec<(&Path, u64)> = report
            .usage
            .iter()
            .flat_map(|tree| {
                tree.roots
                    .iter()
                    .flat_map(|root| root.children.iter())
                    .filter(|child| child.is_dir && child.allocated > 0)
                    .map(|child| (child.path.as_path(), child.allocated))
            })
            .collect();
        folders.sort_unstable_by_key(|(_, bytes)| std::cmp::Reverse(*bytes));
        let empty = folders.is_empty();
        let rows =
            folders
                .into_iter()
                .take(FOLDER_ROWS)
                .enumerate()
                .map(|(index, (path, bytes))| {
                    let opened = path.to_path_buf();
                    let row = div()
                        .id(("folder", index))
                        .relative()
                        .flex()
                        .items_center()
                        .gap(unit(space::M))
                        .h(unit(size::NAV))
                        .px(unit(space::XS))
                        .border_t_1()
                        .border_color(theme::border())
                        .text_color(theme::muted())
                        .cursor_pointer()
                        .hover(|style| style.text_color(theme::text()))
                        .tip(tooltip::path(path))
                        .child(icon::view(Icon::Folder, theme::muted()))
                        .child(
                            theme::mono(div())
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(unit(font::CAPTION))
                                .child(model::short_path(path, &report.roots)),
                        )
                        .child(ui::figure(theme::bytes(bytes)))
                        .child(icon::sized(Icon::Arrow, theme::muted(), size::CHECK));
                    self.control(row, cx, move |app, _, cx| {
                        app.go_to(Tab::DiskUsage, cx);
                        app.explorer_open(&opened);
                        cx.notify();
                    })
                });
        div()
            .flex()
            .flex_col()
            .child(ui::section_header(
                "Largest folders",
                div()
                    .flex()
                    .min_w_0()
                    .items_center()
                    .gap(unit(space::M))
                    .child(ui::caption_path(model::roots_label(&report.roots)))
                    .child(explore),
            ))
            .children(rows)
            .when(empty, |this| this.child(ui::empty("No folders measured")))
    }

    /// What grew since the previous scan of the same folder, grouped per project.
    fn overview_growth(&self, report: &Report) -> Option<Div> {
        let (since, diff) = self.session.growth.as_ref()?;
        let grown: Vec<&scan::ProjectGrowth> = diff.grown_projects().collect();
        if grown.is_empty() {
            return None;
        }
        let added: u64 = grown
            .iter()
            .map(|project| u64::try_from(project.delta_bytes).unwrap_or(0))
            .sum();
        let largest = grown
            .first()
            .and_then(|project| u64::try_from(project.delta_bytes).ok())
            .unwrap_or(0);
        let compared = snapshot::age_label(*since, report.scanned).to_lowercase();
        let net = match diff.delta_bytes {
            delta if delta > 0 && u64::try_from(delta).ok() != Some(added) => {
                format!(" · net +{}", theme::bytes(delta as u64))
            }
            delta if delta < 0 => {
                format!(" · net -{}", theme::bytes(delta.unsigned_abs()))
            }
            _ => String::new(),
        };
        let subtitle = format!(
            "in {} · compared to previous scan ({compared}){net}",
            plural(grown.len(), "project"),
        );
        Some(
            div()
                .debug_selector(|| "overview-growth".to_owned())
                .flex()
                .flex_col()
                .child(ui::section_header(
                    "Grew since last scan",
                    ui::figure(format!("+{}", theme::bytes(added))).text_color(theme::review()),
                ))
                .child(
                    div()
                        .pb(unit(space::M))
                        .text_size(unit(font::SMALL))
                        .text_color(theme::faint())
                        .child(subtitle),
                )
                .children(
                    grown
                        .into_iter()
                        .take(8)
                        .enumerate()
                        .map(|(index, project)| {
                            let delta = u64::try_from(project.delta_bytes).unwrap_or(0);
                            let name = model::short_path(&project.project, &report.roots);
                            let mut tip = Tooltip::details(name.clone())
                                .row("Previous", theme::bytes(project.previous_bytes))
                                .row("Now", theme::bytes(project.current_bytes))
                                .row("Grew", format!("+{}", theme::bytes(delta)));
                            for (path, item_delta) in project.grown_paths.iter().take(4) {
                                let item_bytes = u64::try_from(*item_delta).unwrap_or(0);
                                let item_name = path
                                    .strip_prefix(&project.project)
                                    .ok()
                                    .filter(|rel| !rel.as_os_str().is_empty())
                                    .map(|rel| rel.display().to_string())
                                    .unwrap_or_else(|| model::short_path(path, &report.roots));
                                tip = tip.row(item_name, format!("+{}", theme::bytes(item_bytes)));
                            }
                            ui::bar_row(
                                name,
                                format!("+{}", theme::bytes(delta)),
                                theme::share(delta, largest),
                                theme::review(),
                            )
                            .id(("growth", index))
                            .tip(tip.build())
                        }),
                ),
        )
    }
}

/// Two equal columns of the overview.
fn pair(left: Div, right: Div) -> Div {
    div()
        .flex()
        .flex_none()
        .gap(unit(space::PAGE))
        .child(left.flex_1().min_w_0())
        .child(right.flex_1().min_w_0())
}

/// How full a disk is, in hundredths, when its bar turns to the review tint.
const DISK_FILLING: u64 = 80;
/// How full a disk is, in hundredths, when its bar turns to the danger tint.
const DISK_FULL: u64 = 92;

/// @name disk_fill
/// @description The color of a disk's used space for how full it is: danger from 92% up, review
/// from 80% up, plain text below that.
///
/// @example
/// let fill = disk_fill(used, total);
pub(super) fn disk_fill(used: u64, total: u64) -> gpui::Rgba {
    let percent = percent_full(used, total);
    if percent >= DISK_FULL {
        theme::danger()
    } else if percent >= DISK_FILLING {
        theme::review()
    } else {
        theme::text()
    }
}

fn percent_full(used: u64, total: u64) -> u64 {
    if total == 0 {
        return 0;
    }
    u64::try_from(u128::from(used) * 100 / u128::from(total)).unwrap_or(100)
}

/// The disks that hold the scanned folders: what is used of each and what is free, in a color
/// that warns as a disk fills up. Left out when no disk size is known.
fn overview_disks(report: &Report) -> impl Iterator<Item = Div> {
    report
        .disks
        .iter()
        .filter_map(|disk| Some((disk.available?, disk.total?)))
        .filter(|(_, total)| *total > 0)
        .enumerate()
        .map(|(index, (free, total))| {
            let used = total.saturating_sub(free);
            theme::mono(div())
                .debug_selector(move || format!("overview-disk-{index}"))
                .flex()
                .flex_col()
                .items_end()
                .gap(unit(space::XS))
                .text_size(unit(font::CAPTION))
                .text_color(theme::muted())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(unit(space::M))
                        .child(icon::view(Icon::System, theme::muted()))
                        .child(format!("{}% full", percent_full(used, total))),
                )
                .child(
                    div()
                        .flex()
                        .child(
                            div()
                                .text_color(disk_fill(used, total))
                                .child(theme::bytes(used)),
                        )
                        .child(format!(" / {} used", theme::bytes(total))),
                )
                .child(
                    div()
                        .id(("disk-free", index))
                        .tip(tooltip::term(Term::DiskFree))
                        .child(format!("{} available", theme::bytes(free))),
                )
        })
}

const HIDDEN: &str = "Used space no scan can see: folders only an administrator may open, files apps deleted but still hold open, and the filesystem's own bookkeeping.";

/// The used space of the first disk that the disk explorer did not count, once it measured
/// that whole disk. Docker's objects live in a folder only root may open but are measured
/// through Docker itself, so they are left out. Zero for a scan of only some folders.
fn hidden_bytes(report: &Report, used: u64, docker: u64) -> u64 {
    let Some(mount) = report.disks.first().and_then(|disk| disk.mount.as_deref()) else {
        return 0;
    };
    report
        .usage
        .as_ref()
        .filter(|tree| !tree.cancelled)
        .and_then(|tree| tree.roots.iter().find(|root| root.path == mount))
        .map_or(0, |root| {
            used.saturating_sub(root.allocated).saturating_sub(docker)
        })
}

/// What a scan can free, split the way the overview shows it.
struct Reclaim {
    safe: u64,
    review: u64,
}

impl Reclaim {
    fn of(report: &Report, figures: &ReportStats) -> Self {
        let duplicates = report
            .duplicates
            .as_ref()
            .map_or(0, kuizer::dupes::Duplicates::reclaimable);
        Self {
            safe: figures.artifacts.safe.bytes
                + figures.caches.safe.bytes
                + figures.app_caches.safe.bytes
                + figures.trash.all.bytes
                + figures.system.safe.bytes
                + figures.toolchains.safe.bytes
                + figures.docker.safe.bytes,
            review: figures.artifacts.review.bytes
                + figures.caches.review.bytes
                + figures.app_caches.review.bytes
                + figures.system.review.bytes
                + duplicates,
        }
    }
}

fn overview_hero(report: &Report, figures: &ReportStats) -> Div {
    let Reclaim { safe, review } = Reclaim::of(report, figures);
    let reclaimable = safe + review;
    let elsewhere = figures.elsewhere;
    let mut segments = vec![
        Segment {
            label: "Safe".into(),
            bytes: safe,
            fill: theme::bar(),
            note: None,
        },
        Segment {
            label: "Review".into(),
            bytes: review,
            fill: theme::bar_mid(),
            note: None,
        },
    ];
    let disk = report
        .disks
        .first()
        .and_then(|disk| Some((disk.available?, disk.total?)));
    let whole = match disk {
        Some((free, size)) => {
            let used = size.saturating_sub(free);
            let hidden = hidden_bytes(report, used, figures.docker.all.bytes);
            segments.push(Segment {
                label: "Other files".into(),
                bytes: used.saturating_sub(reclaimable).saturating_sub(hidden),
                fill: theme::bar_rest(),
                note: None,
            });
            if hidden > 0 {
                segments.push(Segment {
                    label: "Hidden".into(),
                    bytes: hidden,
                    fill: theme::bar_soft(),
                    note: Some(HIDDEN.into()),
                });
            }
            segments.push(Segment {
                label: "Free".into(),
                bytes: free,
                fill: theme::panel(),
                note: None,
            });
            size.max(reclaimable)
        }
        None => reclaimable,
    };
    let text = theme::bytes(reclaimable);
    let (number, suffix) = text.split_once(' ').unwrap_or((text.as_str(), ""));
    let total = theme::display(div())
        .flex()
        .items_end()
        .gap(unit(space::M))
        .line_height(relative(1.15))
        .text_size(unit(font::DISPLAY))
        .text_color(theme::focus())
        .child(number.to_owned())
        .child(
            div()
                .pb(unit(space::S))
                .text_size(unit(font::DISPLAY_UNIT))
                .text_color(theme::muted())
                .child(suffix.to_owned()),
        );
    let share = |id: &'static str, bytes: u64, color: gpui::Rgba, label: &'static str, term| {
        div()
            .id(id)
            .flex()
            .gap(unit(space::XS))
            .text_color(theme::muted())
            .tip(tooltip::term(term))
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(color)
                    .child(theme::bytes(bytes)),
            )
            .child(label)
    };
    div()
        .flex()
        .flex_col()
        .flex_none()
        .gap(unit(space::XXL))
        .child(
            div()
                .flex()
                .justify_between()
                .gap(unit(space::XXL))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(unit(space::S))
                        .child(ui::caption("Space you can reclaim on this computer"))
                        .child(total)
                        .child(
                            div()
                                .flex()
                                .gap(unit(space::XL))
                                .child(share("hero-safe", safe, theme::text(), "safe", Term::Safe))
                                .child(share(
                                    "hero-review",
                                    review,
                                    theme::review(),
                                    "to review",
                                    Term::Review,
                                )),
                        )
                        .when(elsewhere > 0, |this| {
                            this.child(
                                ui::caption_path(format!(
                                    "{} in {} · {} elsewhere on this computer",
                                    theme::bytes(reclaimable.saturating_sub(elsewhere)),
                                    model::roots_label(&report.roots),
                                    theme::bytes(elsewhere),
                                ))
                                .debug_selector(|| "hero-elsewhere".to_owned()),
                            )
                        }),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(unit(space::L))
                        .pt(unit(space::M))
                        .children(overview_disks(report)),
                ),
        )
        .child(chart::composition("disk", &segments, whole))
}

/// The space removed in each of the last twelve months.
fn overview_removed(charts: &Charts) -> Div {
    let months: Vec<kuizer::stats::Bucket> = charts
        .removed
        .iter()
        .flatten()
        .map(|month| kuizer::stats::Bucket {
            label: month.label.split(' ').next().unwrap_or_default().to_owned(),
            ..month.clone()
        })
        .collect();
    let total: u64 = months.iter().map(|month| month.bytes).sum();
    let column = div().flex().flex_col().child(ui::section_header(
        "Space removed",
        ui::note(format!("{} / 12 MONTHS", theme::bytes(total))),
    ));
    if months.is_empty() {
        column.child(ui::empty("No cleanups recorded yet"))
    } else {
        column.child(chart::columns("removed", &months, Measure::Bytes, "Items"))
    }
}

/// How the project artifacts split by age, size, ecosystem, kind, project and cache.
fn overview_artifacts(report: &Report, figures: &ReportStats, charts: &Charts) -> Div {
    let total = figures.artifacts.all.bytes;
    let panel = |title: &'static str, note: String| {
        div()
            .flex()
            .flex_col()
            .child(ui::section_header(title, ui::note(note)))
    };
    let ecosystems = charts.ecosystems.iter().take(BREAKDOWN_ROWS);
    let top_ecosystem = charts.ecosystems.first().map_or(0, |bucket| bucket.bytes);
    let top_kind = charts.categories.first().map_or(0, |bucket| bucket.bytes);
    let top_project = charts.projects.first().map_or(0, |bucket| bucket.bytes);
    let top_cache = report
        .caches
        .first()
        .map_or(0, |(_, candidate)| candidate.usage.allocated);
    div()
        .flex()
        .flex_col()
        .flex_none()
        .gap(unit(space::XL))
        .child(pair(
            panel("Idle since", theme::bytes(total))
                .debug_selector(|| "chart-ages".to_owned())
                .child(chart::columns("age", &charts.ages, Measure::Bytes, "Items")),
            panel(
                "Artifact sizes",
                plural(figures.artifacts.all.count, "item").to_uppercase(),
            )
            .child(chart::columns(
                "size",
                &charts.sizes,
                Measure::Count,
                "Items",
            )),
        ))
        .child(pair(
            panel(
                "By ecosystem",
                plural(charts.ecosystems.len(), "ecosystem").to_uppercase(),
            )
            .children(ecosystems.enumerate().map(|(index, bucket)| {
                ui::bar_row(
                    bucket.label.clone(),
                    theme::bytes(bucket.bytes),
                    theme::share(bucket.bytes, top_ecosystem),
                    theme::bar_mid(),
                )
                .id(("ecosystem", index))
                .tip(
                    Tooltip::details(bucket.label.clone())
                        .row("Size", theme::bytes(bucket.bytes))
                        .row("Items", bucket.count.to_string())
                        .row("Share", chart::percent(theme::share(bucket.bytes, total)))
                        .build(),
                )
            })),
            panel(
                "By kind",
                plural(charts.categories.len(), "kind").to_uppercase(),
            )
            .children(charts.categories.iter().enumerate().map(|(index, bucket)| {
                ui::bar_row(
                    bucket.key.as_str(),
                    theme::bytes(bucket.bytes),
                    theme::share(bucket.bytes, top_kind),
                    theme::bar_mid(),
                )
                .id(("space", index))
                .tip(tooltip::term(Term::category(bucket.key)))
            })),
        ))
        .child(pair(
            panel(
                "Largest projects",
                plural(charts.projects.len(), "project").to_uppercase(),
            )
            .children(charts.projects.iter().take(BREAKDOWN_ROWS).enumerate().map(
                |(index, bucket)| {
                    ui::bar_row(
                        model::short_path(&bucket.key, &report.roots),
                        theme::bytes(bucket.bytes),
                        theme::share(bucket.bytes, top_project),
                        theme::bar_mid(),
                    )
                    .id(("project", index))
                    .tip(tooltip::path(&bucket.key))
                },
            )),
            panel(
                "Largest caches",
                plural(report.caches.len(), "cache").to_uppercase(),
            )
            .children(
                report
                    .caches
                    .iter()
                    .take(BREAKDOWN_ROWS)
                    .map(|(cache, candidate)| {
                        ui::bar_row(
                            cache_label(cache),
                            theme::bytes(candidate.usage.allocated),
                            theme::share(candidate.usage.allocated, top_cache),
                            theme::bar_mid(),
                        )
                    }),
            )
            .when(report.caches.is_empty(), |this| {
                this.child(ui::empty("No caches found"))
            }),
        ))
}

/// How much the scan read and how long it took.
fn scan_footnote(report: &Report) -> Div {
    let throughput = report
        .walk_diagnostics
        .as_ref()
        .filter(|diag| diag.dirs_per_sec() > 0)
        .map(|diag| {
            format!(
                " · {} folders/s, {} files/s, {} threads",
                grouped(diag.dirs_per_sec()),
                grouped(diag.files_per_sec()),
                diag.threads,
            )
        })
        .unwrap_or_default();
    ui::note(format!(
        "Scanned {} folders and {} files in {:.2}s{}{}",
        grouped(report.summary.progress.dirs),
        grouped(report.summary.progress.files),
        report.summary.duration.as_secs_f32(),
        if report.summary.cancelled {
            ", stopped early"
        } else {
            ""
        },
        throughput,
    ))
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;
    use kuizer::caches::KnownCache;
    use kuizer::system;

    use super::*;
    use crate::app::tests::{artifact, open};
    use crate::model::Disk;

    #[test]
    fn the_sidebar_lists_general_sections_first() {
        let headed: Vec<(Tab, &str)> = Tab::ALL
            .into_iter()
            .filter_map(|tab| tab.heading().map(|heading| (tab, heading)))
            .collect();
        assert_eq!(
            headed,
            [
                (Tab::DiskUsage, "Clean up"),
                (Tab::Artifacts, "Developer"),
                (Tab::Duplicates, "Files"),
                (Tab::History, "Activity"),
            ]
        );
        assert_eq!(Tab::ALL[0], Tab::Overview);
        assert_eq!(Tab::ALL[5], Tab::LargeFiles);
    }

    #[test]
    fn a_disk_bar_warns_as_the_disk_fills() {
        assert_eq!(disk_fill(50, 100), theme::text());
        assert_eq!(disk_fill(80, 100), theme::review());
        assert_eq!(disk_fill(92, 100), theme::danger());
        assert_eq!(disk_fill(0, 0), theme::text());
    }

    #[gpui::test]
    fn biggest_safe_wins_come_from_every_safe_list(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (view, cx) = open(cx, dir.path().join("recent"));
        let thumbs = KnownCache {
            name: "thumbnails".to_owned(),
            tool: "thumbnails".to_owned(),
            group: kuizer::catalog::Group::Apps,
            category: Category::Cache,
            kind: kuizer::detect::Kind::Dir,
            path: PathBuf::from("/c/thumbnails"),
            safety: Safety::Safe,
            note: String::new(),
            processes: Vec::new(),
        };
        let journal = system::Item {
            manager: system::Manager::Journal,
            id: "journal".to_owned(),
            label: "System journal".to_owned(),
            bytes: 40 * 4096,
            size_known: true,
            safety: Safety::Safe,
            needs_root: true,
            note: String::new(),
        };
        let folder = kuizer::trashcan::Folder {
            path: PathBuf::from("/t/Trash"),
            items: 2,
            layout: kuizer::trashcan::Layout::Freedesktop,
        };
        view.update(cx, |app, cx| {
            let roots = vec![PathBuf::from("/p")];
            let mut report = Report::empty(&roots, &app.session.options);
            report.candidates = vec![artifact(1, Path::new("/p/a/node_modules"))];
            report.caches = vec![(thumbs, artifact(50, Path::new("/c/thumbnails")))];
            report.trash = vec![(folder, artifact(20, Path::new("/t/Trash")))];
            let candidate = journal.candidate(1);
            report.system = vec![(journal, candidate)];
            report.big = vec![artifact(100, Path::new("/p/huge.iso"))];
            report.disks = vec![Disk {
                mount: None,
                available: Some(5),
                total: Some(100),
            }];
            app.session.roots = roots;
            app.session.phase = Phase::Ready(Box::new(report));
            app.refresh_stats();
            app.list.tab = Tab::Overview;
            cx.notify();
        });
        cx.update(|window, cx| window.draw(cx).clear());
        assert!(cx.debug_bounds("overview-disk-0").is_some());
        view.update(cx, |app, cx| {
            let report = app.report().unwrap();
            let (keys, _) = &app.session.report_stats.charts(report).wins;
            let outside: u64 = [Source::Cache, Source::System, Source::Trash]
                .into_iter()
                .flat_map(|source| report.section(source))
                .map(|candidate| candidate.usage.allocated)
                .sum();
            assert_eq!(
                app.session.report_stats.elsewhere, outside,
                "only the artifact lies in the scanned folder"
            );
            assert_eq!(
                keys,
                &[
                    (Source::Cache, 50),
                    (Source::System, 1),
                    (Source::Trash, 20),
                    (Source::Artifact, 1),
                ],
                "large files never count as a safe win"
            );
            app.list.safety = Some(Safety::Review);
            app.select_wins(cx);
            assert_eq!(app.list.selection.len(), 4);
            assert_eq!(app.list.tab, Tab::AppCaches, "the largest win's list opens");
            assert_eq!(app.list.safety, None);
        });
    }
}
