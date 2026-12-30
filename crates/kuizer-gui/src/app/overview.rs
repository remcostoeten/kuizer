use super::*;

/// How many items the overview lists by name.
const WIN_ROWS: usize = 5;
/// How many folders the overview lists by name.
const FOLDER_ROWS: usize = 6;
/// How many bars the smaller breakdowns of the artifacts show.
const BREAKDOWN_ROWS: usize = 6;
/// The widths the two top cards need before they sit side by side.
const RECLAIM_CARD: f32 = 500.;
const DISK_CARD: f32 = 380.;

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
        scroll("overview")
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .flex_none()
                    .gap(unit(space::XL))
                    .child(
                        self.overview_reclaim(report, cx)
                            .flex_grow()
                            .flex_basis(unit(RECLAIM_CARD)),
                    )
                    .child(
                        self.overview_disk(report, cx)
                            .flex_grow()
                            .flex_basis(unit(DISK_CARD)),
                    ),
            )
            .child(self.overview_wins(report, cx))
            .child(pair(
                ui::surface().child(self.overview_folders(report, cx)),
                ui::surface().child(overview_removed(charts)),
            ))
            .when_some(growth, |this, growth| {
                this.child(ui::surface().flex_none().child(growth))
            })
            .when(artifacts, |this| {
                this.child(overview_artifacts(report, figures, charts))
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
        let mut count = format!("{} · {}", plural(keys.len(), "item"), theme::bytes(*bytes));
        if outside > 0 {
            count.push_str(&format!(" · {outside} outside the scanned folders"));
        }
        let key = self.hint(&Command::SelectWins);
        let select = self
            .icon_button(
                "overview-wins-select",
                Icon::Check,
                "Select these",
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
            );
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(unit(space::L))
            .px(unit(space::GUTTER))
            .py(unit(space::XL))
            .child(
                div()
                    .flex()
                    .min_w_0()
                    .items_center()
                    .gap(unit(space::L))
                    .child(ui::marked_title(2, "Biggest safe wins"))
                    .child(ui::note(count).truncate()),
            )
            .child(select);
        let largest = picks
            .iter()
            .map(|(_, candidate)| candidate.usage.allocated)
            .max()
            .unwrap_or(0);
        let rows =
            picks
                .into_iter()
                .take(WIN_ROWS)
                .enumerate()
                .map(|(index, (source, candidate))| {
                    let tab = self.target_tab(&Target::Item(source, candidate.id, PathBuf::new()));
                    let name = candidate.path.file_name().map_or_else(
                        || model::short_path(&candidate.path, &report.roots),
                        |name| name.to_string_lossy().into_owned(),
                    );
                    div()
                        .id(("win", index))
                        .flex()
                        .items_center()
                        .gap(unit(space::XL))
                        .h(unit(size::row()))
                        .px(unit(space::GUTTER))
                        .border_t_1()
                        .border_color(theme::border())
                        .bg(theme::background())
                        .hover(|style| style.bg(theme::hover_row()))
                        .tip(tooltip::path(&candidate.path))
                        .child(icon_tile(tab.icon()))
                        .child(
                            div()
                                .w(unit(size::LABEL * 0.75))
                                .flex_none()
                                .truncate()
                                .font_weight(FontWeight::MEDIUM)
                                .child(name),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(unit(font::SMALL))
                                .text_color(theme::muted())
                                .child(model::short_path(&candidate.path, &report.roots)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_none()
                                .items_center()
                                .gap(unit(space::M))
                                .w(unit(size::SETTINGS_NAV * 0.75))
                                .text_size(unit(font::SMALL))
                                .text_color(theme::soft())
                                .child(dot(tab_color(tab)))
                                .child(div().min_w_0().truncate().child(tab.label())),
                        )
                        .child(
                            div()
                                .flex_none()
                                .w(unit(size::GAUGE))
                                .h(unit(size::TRACK))
                                .rounded(theme::radius_pill())
                                .bg(theme::border())
                                .child(
                                    div()
                                        .h_full()
                                        .rounded(theme::radius_pill())
                                        .w(relative(theme::share(
                                            candidate.usage.allocated,
                                            largest,
                                        )))
                                        .bg(tab_color(tab)),
                                ),
                        )
                        .child(
                            ui::figure(theme::bytes(candidate.usage.allocated))
                                .w(unit(size::FIGURE))
                                .font_weight(FontWeight::MEDIUM),
                        )
                });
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
                }),
        )
        .flex_none()
    }

    /// The sections that can free space, largest first, as a ring and a legend that leads into
    /// each list.
    fn overview_reclaim(&self, report: &Report, cx: &mut Context<Self>) -> Div {
        let figures = &self.session.report_stats;
        let Reclaim { safe, review } = Reclaim::of(report, figures);
        let elsewhere = figures.elsewhere;
        let mut sections: Vec<(Tab, u64)> = Tab::ALL
            .into_iter()
            .filter_map(|tab| Some((tab, self.tab_bytes(tab)?)))
            .filter(|(_, bytes)| *bytes > 0)
            .collect();
        sections.sort_by_key(|(_, bytes)| std::cmp::Reverse(*bytes));
        let total: u64 = sections.iter().map(|(_, bytes)| *bytes).sum();
        let count = sections.len();
        let slices: Vec<(f32, gpui::Rgba)> = sections
            .iter()
            .map(|&(tab, bytes)| (theme::share(bytes, total), tab_color(tab)))
            .collect();
        let rows = sections
            .into_iter()
            .enumerate()
            .map(|(index, (tab, bytes))| {
                let row = div()
                    .id(("overview-section", index))
                    .debug_selector(move || format!("overview-section-{index}"))
                    .relative()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(unit(space::INSET))
                    .h(unit(size::SPACE_ROW))
                    .px(unit(space::M))
                    .rounded(theme::radius_control())
                    .cursor_pointer()
                    .text_size(unit(font::SMALL))
                    .text_color(theme::soft())
                    .hover(|style| style.bg(theme::control()).text_color(theme::text()))
                    .tip(tooltip::term(tab.term()))
                    .child(dot(tab_color(tab)))
                    .child(div().flex_1().min_w_0().truncate().child(tab.label()))
                    .child(
                        ui::figure(theme::bytes(bytes))
                            .text_size(unit(font::SMALL))
                            .text_color(theme::text())
                            .font_weight(FontWeight::MEDIUM),
                    )
                    .child(
                        ui::figure(chart::percent(theme::share(bytes, total)))
                            .w(unit(col::XS))
                            .text_color(theme::muted()),
                    );
                self.control(row, cx, move |app, _, cx| app.go_to(tab, cx))
            });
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
        ui::surface()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(unit(space::L))
                    .child(ui::marked_title(0, "Reclaimable space"))
                    .child(ui::note(plural(count, "section"))),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(unit(space::XXL))
                    .child(donut(slices, theme::bytes(total)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .children(rows)
                            .when(count == 0, |this| {
                                this.child(ui::empty("Nothing to clean up found"))
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(unit(space::XL))
                    .text_size(unit(font::SMALL))
                    .child(share("hero-safe", safe, theme::ok(), "safe", Term::Safe))
                    .child(share(
                        "hero-review",
                        review,
                        theme::review(),
                        "to review",
                        Term::Review,
                    ))
                    .when(elsewhere > 0, |this| {
                        this.child(
                            ui::caption_path(format!(
                                "{} in {} · {} elsewhere on this computer",
                                theme::bytes((safe + review).saturating_sub(elsewhere)),
                                model::roots_label(&report.roots),
                                theme::bytes(elsewhere),
                            ))
                            .debug_selector(|| "hero-elsewhere".to_owned()),
                        )
                    }),
            )
    }

    /// How full the disk is, split into what can be freed, the rest and what is free.
    fn overview_disk(&self, report: &Report, cx: &mut Context<Self>) -> Div {
        let figures = &self.session.report_stats;
        let (parts, whole) = disk_parts(report, figures);
        let explore = self
            .button(
                "explore-disk",
                "Explore disk",
                ButtonKind::Ghost,
                true,
                cx,
                |app, _, cx| app.go_to(Tab::DiskUsage, cx),
            )
            .child(icon::sized(Icon::Arrow, theme::muted(), size::CHECK))
            .tip(tooltip::term(Tab::DiskUsage.term()));
        let cells = meter_cells(&parts, whole).into_iter().map(|fill| {
            div()
                .flex_1()
                .h_full()
                .rounded(theme::radius_dot())
                .bg(fill)
        });
        ui::surface()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(unit(space::L))
                    .child(ui::marked_title(1, "Disk usage"))
                    .child(explore),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(unit(space::M))
                    .children(overview_disks(report)),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap(unit(space::XXS))
                    .h(unit(size::WIN))
                    .children(cells),
            )
            .child(div().flex().flex_wrap().gap_y(unit(space::M)).children(
                parts.into_iter().enumerate().map(|(index, part)| {
                    let tip = Tooltip::details(part.label.clone())
                        .row("Size", theme::bytes(part.bytes))
                        .row("Share", chart::percent(theme::share(part.bytes, whole)));
                    let tip = match part.note.clone() {
                        Some(note) => tip.row("About", note),
                        None => tip,
                    };
                    div()
                        .id(("disk-part", index))
                        .debug_selector(move || format!("disk-part-{index}"))
                        .flex()
                        .items_center()
                        .gap(unit(space::M))
                        .w(relative(0.5))
                        .pr(unit(space::XL))
                        .text_size(unit(font::SMALL))
                        .text_color(theme::muted())
                        .tip(tip.build())
                        .child(dot(part.fill))
                        .child(div().flex_1().min_w_0().truncate().child(part.label))
                        .child(
                            ui::figure(theme::bytes(part.bytes))
                                .text_size(unit(font::SMALL))
                                .text_color(theme::text())
                                .font_weight(FontWeight::MEDIUM),
                        )
                }),
            ))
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
                            theme::tabular(div())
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
            theme::tabular(div())
                .debug_selector(move || format!("overview-disk-{index}"))
                .flex()
                .items_end()
                .justify_between()
                .gap(unit(space::L))
                .text_size(unit(font::SMALL))
                .text_color(theme::muted())
                .child(
                    div()
                        .flex()
                        .items_end()
                        .gap(unit(space::S))
                        .child(
                            div()
                                .text_size(unit(font::FIGURE))
                                .line_height(relative(1.2))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(disk_fill(used, total))
                                .child(theme::bytes(used)),
                        )
                        .child(format!("of {}", theme::bytes(total))),
                )
                .child(
                    div()
                        .id(("disk-free", index))
                        .text_color(theme::soft())
                        .tip(tooltip::term(Term::DiskFree))
                        .child(format!(
                            "{}% used · {} available",
                            percent_full(used, total),
                            theme::bytes(free)
                        )),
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

/// The parts of the first disk, and how many bytes the whole meter stands for.
fn disk_parts(report: &Report, figures: &ReportStats) -> (Vec<Segment>, u64) {
    let Reclaim { safe, review } = Reclaim::of(report, figures);
    let reclaimable = safe + review;
    let mut parts = vec![
        Segment {
            label: "Safe to remove".into(),
            bytes: safe,
            fill: theme::chart(3),
            note: None,
        },
        Segment {
            label: "To review".into(),
            bytes: review,
            fill: theme::chart(0),
            note: None,
        },
    ];
    let Some((free, size)) = report
        .disks
        .first()
        .and_then(|disk| Some((disk.available?, disk.total?)))
    else {
        return (parts, reclaimable);
    };
    let used = size.saturating_sub(free);
    let hidden = hidden_bytes(report, used, figures.docker.all.bytes);
    parts.push(Segment {
        label: "Other files".into(),
        bytes: used.saturating_sub(reclaimable).saturating_sub(hidden),
        fill: theme::bar_mid(),
        note: None,
    });
    if hidden > 0 {
        parts.push(Segment {
            label: "Hidden".into(),
            bytes: hidden,
            fill: theme::bar_soft(),
            note: Some(HIDDEN.into()),
        });
    }
    parts.push(Segment {
        label: "Free".into(),
        bytes: free,
        fill: theme::border(),
        note: None,
    });
    (parts, size.max(reclaimable))
}

/// How many cells the disk meter is cut into.
const METER_CELLS: usize = 56;

/// The color of each cell of the disk meter, filled part by part in order.
fn meter_cells(parts: &[Segment], whole: u64) -> Vec<gpui::Rgba> {
    let mut cells = Vec::with_capacity(METER_CELLS);
    let mut end = 0.0;
    for part in parts {
        end += theme::share(part.bytes, whole) * METER_CELLS as f32;
        while cells.len() < METER_CELLS && (cells.len() as f32) + 0.5 < end {
            cells.push(part.fill);
        }
    }
    cells.resize(METER_CELLS, theme::border());
    cells
}

/// The color a section keeps in the overview charts.
fn tab_color(tab: Tab) -> gpui::Rgba {
    theme::chart(match tab {
        Tab::LargeFiles => 0,
        Tab::System => 1,
        Tab::AppCaches => 2,
        Tab::Trash => 3,
        Tab::Duplicates => 4,
        Tab::Artifacts => 5,
        Tab::Caches => 6,
        Tab::Toolchains => 4,
        Tab::Docker => 2,
        _ => 0,
    })
}

fn dot(color: gpui::Rgba) -> Div {
    div()
        .flex_none()
        .size(unit(size::DOT + space::XXS))
        .rounded(theme::radius_pill())
        .bg(color)
}

fn icon_tile(tile: Icon) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(unit(size::CONTROL - space::XS))
        .rounded(theme::radius_control())
        .bg(theme::active())
        .child(icon::view(tile, theme::soft()))
}

/// The width of the ring of the reclaimable chart and of the hole inside it.
const DONUT: f32 = 184.;
const DONUT_STROKE: f32 = 22.;
/// The gap between two slices, as a share of the whole ring.
const DONUT_GAP: f32 = 0.005;

/// A ring of `slices`, each a share and its color, with `total` in the middle.
fn donut(slices: Vec<(f32, gpui::Rgba)>, total: String) -> Div {
    let ring = canvas(
        |_, _, _| {},
        move |area, (), window, _| {
            let rem = window.rem_size();
            let width = unit(DONUT_STROKE).to_pixels(rem);
            let radius = (area.size.width - width) / 2.;
            let centre = area.center();
            let at = |turn: f32| {
                let angle = (turn - 0.25) * std::f32::consts::TAU;
                point(
                    centre.x + radius * angle.cos(),
                    centre.y + radius * angle.sin(),
                )
            };
            let arc = |from: f32, to: f32, color: gpui::Rgba, window: &mut Window| {
                let steps = (((to - from) * 180.).ceil() as usize).max(2);
                let mut path = PathBuilder::stroke(width);
                path.move_to(at(from));
                for step in 1..=steps {
                    path.line_to(at(from + (to - from) * step as f32 / steps as f32));
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, color);
                }
            };
            if slices.is_empty() {
                arc(0., 1., theme::border(), window);
                return;
            }
            let gap = if slices.len() > 1 { DONUT_GAP } else { 0. };
            let mut start = 0.;
            for &(share, color) in &slices {
                let end = start + share;
                if share > gap {
                    arc(start + gap / 2., end - gap / 2., color, window);
                }
                start = end;
            }
        },
    )
    .absolute()
    .size_full();
    div()
        .relative()
        .flex()
        .flex_col()
        .flex_none()
        .items_center()
        .justify_center()
        .size(unit(DONUT))
        .child(ring)
        .child(
            theme::tabular(div())
                .text_size(unit(font::FIGURE))
                .font_weight(FontWeight::MEDIUM)
                .child(total),
        )
        .child(
            div()
                .text_size(unit(font::SMALL))
                .text_color(theme::muted())
                .child("Total"),
        )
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
        ui::note(format!("{} in 12 months", theme::bytes(total))),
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
        ui::surface().child(ui::section_header(title, ui::note(note)))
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
                plural(figures.artifacts.all.count, "item"),
            )
            .child(chart::columns(
                "size",
                &charts.sizes,
                Measure::Count,
                "Items",
            )),
        ))
        .child(pair(
            panel("By ecosystem", plural(charts.ecosystems.len(), "ecosystem")).children(
                ecosystems.enumerate().map(|(index, bucket)| {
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
                }),
            ),
            panel("By kind", plural(charts.categories.len(), "kind")).children(
                charts.categories.iter().enumerate().map(|(index, bucket)| {
                    ui::bar_row(
                        bucket.key.as_str(),
                        theme::bytes(bucket.bytes),
                        theme::share(bucket.bytes, top_kind),
                        theme::bar_mid(),
                    )
                    .id(("space", index))
                    .tip(tooltip::term(Term::category(bucket.key)))
                }),
            ),
        ))
        .child(pair(
            panel("Largest projects", plural(charts.projects.len(), "project")).children(
                charts
                    .projects
                    .iter()
                    .take(BREAKDOWN_ROWS)
                    .enumerate()
                    .map(|(index, bucket)| {
                        ui::bar_row(
                            model::short_path(&bucket.key, &report.roots),
                            theme::bytes(bucket.bytes),
                            theme::share(bucket.bytes, top_project),
                            theme::bar_mid(),
                        )
                        .id(("project", index))
                        .tip(tooltip::path(&bucket.key))
                    }),
            ),
            panel("Largest caches", plural(report.caches.len(), "cache"))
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
