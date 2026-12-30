use super::*;

/// The window width under which the header drops the labels it can do without.
const NARROW: f32 = 1100.;

impl Kuizer {
    pub(super) fn render_titlebar(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let start = matches!(self.session.phase, Phase::Start);
        let narrow = window.viewport_size().width < window.rem_size() * (NARROW / theme::REM);
        let roots = self
            .session
            .roots
            .iter()
            .map(|root| display_path(root))
            .collect::<Vec<_>>()
            .join(", ");
        let busy = self.working();
        let refreshing = self.refreshing();
        let scanning = matches!(self.session.phase, Phase::Loading(_)) || refreshing;
        let finished =
            matches!(self.session.phase, Phase::Ready(_) | Phase::Failed(_)) && !refreshing;
        let stale = self.session.stale.map(|saved| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(unit(space::S))
                .debug_selector(|| "stale".to_owned())
                .child(
                    ui::tag(
                        "stale-age",
                        snapshot::age_label(saved, SystemTime::now()),
                        ui::Tone::Review,
                    )
                    .tip(tooltip::plain(
                        "These results come from the last scan of these folders. A fresh scan is running and replaces them when it finishes",
                    )),
                )
                .when(!narrow, |this| {
                    this.child(
                        ui::tag("refreshing", "Refreshing", ui::Tone::Neutral).tip(
                            Tooltip::new("Stop the fresh scan")
                                .keys(&[&self.key_hint(Scope::GuiBack, Key::Back)])
                                .build(),
                        ),
                    )
                })
        });
        let controls = frame::controls(self.config.appearance.window_controls, window);
        let custom = controls.is_some() || frame::client_drawn(window);
        let actions = div()
            .debug_selector(|| "titlebar-actions".to_owned())
            .flex()
            .flex_none()
            .items_center()
            .gap(unit(space::M))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(self.render_search(narrow && scanning, cx))
            .when(scanning, |this| {
                this.child(
                    self.button(
                        "stop-scan",
                        "Stop here",
                        ButtonKind::Ghost,
                        true,
                        cx,
                        |app, _, cx| {
                            app.stop_scan(cx);
                        },
                    )
                    .tip(
                        Tooltip::new("Stop the scan and keep what it found so far")
                            .keys(&[&self.hint(&Command::StopScan)])
                            .build(),
                    ),
                )
                .child(
                    self.button(
                        "cancel-scan",
                        "Cancel scan",
                        ButtonKind::Secondary,
                        true,
                        cx,
                        |app, _, cx| app.cancel_scan(cx),
                    )
                    .tip(
                        Tooltip::new("Stop the scan and go back to the start screen")
                            .keys(&[&self.key_hint(Scope::GuiBack, Key::Back)])
                            .build(),
                    ),
                )
            })
            .when(finished, |this| {
                this.child(
                    self.icon_button(
                        "new-scan",
                        Icon::Play,
                        "New scan",
                        ButtonKind::Secondary,
                        !busy,
                        cx,
                        |app, _, cx| {
                            app.new_scan(cx);
                        },
                    )
                    .tip(
                        Tooltip::new("Choose another folder or change the scan options")
                            .keys(&[&self.hint(&Command::NewScan)])
                            .build(),
                    ),
                )
                .child(
                    self.icon_button(
                        "rescan",
                        Icon::Rescan,
                        "Rescan",
                        ButtonKind::Primary,
                        !busy,
                        cx,
                        |app, _, cx| {
                            if !app.working() {
                                app.rescan(cx);
                            }
                        },
                    )
                    .tip(
                        Tooltip::new("Scan the same folders again with the same options")
                            .keys(&[&self.hint(&Command::Rescan)])
                            .build(),
                    ),
                )
            });
        let place = if start {
            div()
                .id("roots")
                .min_w_0()
                .truncate()
                .text_color(theme::faint())
                .child("Choose what to scan")
        } else {
            theme::tabular(div())
                .id("roots")
                .min_w_0()
                .truncate()
                .text_color(theme::text())
                .tip(tooltip::plain(roots.clone()))
                .child(roots)
        };
        let place = div()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(unit(space::M))
            .when(!start, |this| {
                this.child(icon::view(Icon::Folder, theme::muted()))
            })
            .child(place);
        div()
            .id("titlebar")
            .debug_selector(|| "titlebar".to_owned())
            .flex()
            .flex_none()
            .items_center()
            .gap(unit(space::XL))
            .h(unit(size::BAR))
            .min_h(frame::TITLEBAR)
            .px(unit(space::XL))
            .when(start, |this| {
                this.when_some(frame::inset(window), |this, inset| this.pl(inset))
            })
            .when(custom, |this| this.pr(unit(space::M)))
            .border_b_1()
            .border_color(theme::border())
            .on_mouse_down(MouseButton::Left, cx.listener(Self::titlebar_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::titlebar_up))
            .on_mouse_move(cx.listener(Self::titlebar_move))
            .when(custom, |this| {
                this.on_mouse_down(MouseButton::Right, |event, window, _| {
                    window.show_window_menu(event.position);
                })
            })
            .when(start, |this| this.child(self.brand()))
            .child(place)
            .children(stale)
            .child(actions)
            .children(controls.map(|controls| {
                controls
                    .pl(unit(space::M))
                    .border_l_1()
                    .border_color(theme::border())
            }))
    }

    pub(super) fn brand(&self) -> Div {
        div()
            .debug_selector(|| "brand".to_owned())
            .flex()
            .flex_none()
            .items_center()
            .gap(unit(space::INSET))
            .text_size(unit(font::BRAND))
            .line_height(relative(1.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(logo())
            .child("kuizer")
    }

    /// The top of the sidebar: the brand and the button that collapses the sidebar. It drags the
    /// window like the titlebar does.
    fn render_sidebar_head(&self, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let collapsed = self.chrome.collapsed;
        div()
            .id("sidebar-head")
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .gap(unit(space::M))
            .px(unit(space::M))
            .mb(unit(space::L))
            .border_b_1()
            .border_color(theme::border())
            .on_mouse_down(MouseButton::Left, cx.listener(Self::titlebar_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::titlebar_up))
            .on_mouse_move(cx.listener(Self::titlebar_move))
            .map(|this| {
                if collapsed {
                    this.flex_col()
                        .justify_center()
                        .px_0()
                        .py(unit(space::L))
                        .child(logo())
                } else {
                    this.h(unit(size::BAR))
                        .when_some(frame::inset(window), |this, inset| this.pl(inset))
                        .child(self.brand())
                }
            })
            .child(self.sidebar_toggle(cx))
    }

    /// The bar with the title of the open section, its total, where the scan stands and what
    /// the section offers as a whole.
    pub(super) fn render_page_bar(&self, cx: &mut Context<Self>) -> Div {
        let tab = self.list.tab;
        let can_select = self.report().is_some() && !self.busy();
        let bytes = self.tab_bytes(tab).filter(|&bytes| bytes > 0);
        let detail = div()
            .flex()
            .min_w_0()
            .items_center()
            .gap(unit(space::M))
            .text_size(unit(font::SMALL))
            .text_color(theme::muted())
            .children(bytes.map(|bytes| ui::figure(theme::bytes(bytes)).text_size(unit(font::SMALL))))
            .children(self.tab_reach(tab).map(|reach| {
                ui::caption_path(reach)
                    .id("page-reach")
                    .debug_selector(|| "page-reach".to_owned())
                    .text_size(unit(font::SMALL))
                    .text_color(theme::muted())
                    .when(tab.reach() == Some(Reach::Computer), |this| {
                        this.tip(tooltip::plain(format!(
                            "This section covers the whole computer, whichever folder you scan. You scanned {}",
                            model::roots_label(&self.session.roots)
                        )))
                    })
            }));
        div()
            .debug_selector(|| "page-header".to_owned())
            .flex()
            .flex_none()
            .items_center()
            .gap(unit(space::L))
            .h(unit(size::PAGE_BAR))
            .px(unit(space::PAGE))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .gap(unit(space::XXS))
                    .child(
                        theme::display(div())
                            .id("page-title")
                            .flex_none()
                            .text_size(unit(font::HEADING))
                            .tip(tooltip::plain(tab.term().text()))
                            .child(tab.label()),
                    )
                    .child(detail),
            )
            .child(div().flex_1())
            .children(self.scan_state())
            .when(tab == Tab::Overview, |this| {
                this.child(self.overview_switch(cx))
            })
            .when(tab.grades(), |this| {
                this.child(
                    self.icon_button(
                        "select-safe",
                        Icon::Check,
                        "Select safe",
                        ButtonKind::Secondary,
                        can_select,
                        cx,
                        |app, _, cx| {
                            if app.list.tab.grades() && !app.busy() {
                                app.select_safe(cx);
                            }
                        },
                    )
                    .tip(tooltip::term(Term::SelectSafe)),
                )
            })
    }

    /// Where the scan stands, as a dot and a few words in the bar of the section.
    fn scan_state(&self) -> Option<Stateful<Div>> {
        let (dot, text, tip) = match &self.session.phase {
            Phase::Start => return None,
            Phase::Loading(_) => (theme::bar(), "Scanning".to_owned(), None),
            Phase::Failed(_) => (theme::danger(), "Scan failed".to_owned(), None),
            Phase::Ready(_) if self.refreshing() => (theme::bar(), "Scanning".to_owned(), None),
            Phase::Ready(report) if report.summary.cancelled => (
                theme::review(),
                "Partial scan".to_owned(),
                Some(
                    "The scan was stopped early, so some folders and sections are missing. Rescan to get everything",
                ),
            ),
            Phase::Ready(_) => (theme::bar_strong(), "Scan complete".to_owned(), None),
        };
        Some(
            theme::tabular(div())
                .id("scan-state")
                .flex()
                .min_w_0()
                .items_center()
                .gap(unit(space::S))
                .text_size(unit(font::CAPTION))
                .text_color(theme::muted())
                .when_some(tip, |this, tip| this.tip(tooltip::plain(tip)))
                .child(
                    div()
                        .flex_none()
                        .size(unit(size::DOT))
                        .rounded(theme::radius_pill())
                        .bg(dot),
                )
                .child(ui::tabular(div().min_w_0().truncate().child(text))),
        )
    }

    pub(super) fn titlebar_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        _: &mut Context<Self>,
    ) {
        self.chrome.moving = frame::titlebar_down(
            event.click_count,
            self.config.appearance.window_controls,
            window,
        );
    }

    pub(super) fn titlebar_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.chrome.moving = false;
    }

    pub(super) fn titlebar_move(
        &mut self,
        _: &MouseMoveEvent,
        window: &mut Window,
        _: &mut Context<Self>,
    ) {
        if self.chrome.moving {
            self.chrome.moving = false;
            window.start_window_move();
        }
    }

    pub(super) fn tab_count(&self, tab: Tab) -> Option<usize> {
        let report = self.report()?;
        match tab {
            Tab::Overview => None,
            Tab::DiskUsage => report.usage.as_ref().map(|tree| tree.roots.len()),
            Tab::Artifacts => Some(report.candidates.len()),
            Tab::Caches => Some(self.session.report_stats.caches.all.count),
            Tab::AppCaches => Some(self.session.report_stats.app_caches.all.count),
            Tab::Toolchains => Some(report.toolchains.len()),
            Tab::Docker => Some(report.docker.len()),
            Tab::Repos => Some(report.repos.len()),
            Tab::Trash => Some(report.trash.len()),
            Tab::System => Some(report.system.len()),
            Tab::LargeFiles => Some(report.big.len()),
            Tab::Duplicates => report.duplicates.as_ref().map(|found| found.groups.len()),
            Tab::History => report
                .history
                .as_ref()
                .ok()
                .map(|view| view.delete_runs().count()),
            Tab::Issues => Some(report.issues.len() + report.trash_issues.len()),
        }
    }

    /// Where a section looks, in a few words.
    pub(super) fn tab_reach(&self, tab: Tab) -> Option<String> {
        let roots = &self.session.roots;
        let reach = tab.reach()?;
        if reach == Reach::Computer {
            return Some("this computer".to_owned());
        }
        if tab == Tab::DiskUsage
            && self
                .report()
                .and_then(|report| report.usage.as_ref())
                .is_some_and(|tree| {
                    tree.roots
                        .iter()
                        .any(|root| !self.session.roots.contains(&root.path))
                })
        {
            return Some("the whole disk".to_owned());
        }
        if roots.is_empty() {
            return None;
        }
        let folders = model::roots_label(roots);
        let whole_home = kuizer::platform::home_dir().is_some_and(|home| roots.contains(&home));
        let downloads =
            reach == Reach::FoldersAndDownloads && self.config.big.downloads && !whole_home;
        Some(if downloads {
            format!("{folders} and Downloads")
        } else {
            folders
        })
    }

    /// The space a section can free, shown next to it in the sidebar.
    pub(super) fn tab_bytes(&self, tab: Tab) -> Option<u64> {
        let report = self.report()?;
        let bytes = match tab {
            Tab::Overview | Tab::DiskUsage | Tab::History | Tab::Issues => return None,
            Tab::Artifacts => self.session.report_stats.artifacts.all.bytes,
            Tab::Caches => self.session.report_stats.caches.all.bytes,
            Tab::AppCaches => self.session.report_stats.app_caches.all.bytes,
            Tab::Toolchains => self.session.report_stats.toolchains.all.bytes,
            Tab::Docker => self.session.report_stats.docker.all.bytes,
            Tab::Trash => self.session.report_stats.trash.all.bytes,
            Tab::System => self.session.report_stats.system.all.bytes,
            Tab::LargeFiles => self.session.report_stats.big.all.bytes,
            Tab::Repos => self.reclaimable(report).repos,
            Tab::Duplicates => self.reclaimable(report).duplicates,
        };
        Some(bytes)
    }

    pub(super) fn reclaimable(&self, report: &Report) -> Reclaimable {
        if let Some((generation, figures)) = self.session.reclaimable.get()
            && generation == self.session.report_generation
        {
            return figures;
        }
        let figures = Reclaimable {
            repos: report
                .repos
                .iter()
                .filter(|repository| repository.collectable(self.config.git.min_gain.0))
                .map(|repository| repository.objects.gain())
                .sum(),
            duplicates: report
                .duplicates
                .as_ref()
                .map_or(0, kuizer::dupes::Duplicates::reclaimable),
        };
        self.session
            .reclaimable
            .set(Some((self.session.report_generation, figures)));
        figures
    }

    /// What the sidebar shows to the right of a section: the space it can free, or for history
    /// and issues how many entries there are.
    pub(super) fn tab_figure(&self, tab: Tab) -> Option<String> {
        match self.tab_bytes(tab) {
            Some(bytes) if bytes > 0 => Some(theme::bytes(bytes)),
            _ if tab == Tab::DiskUsage => None,
            _ => self
                .tab_count(tab)
                .filter(|&count| count > 0)
                .map(|count| count.to_string()),
        }
    }

    /// The button above the sections that collapses the sidebar to icons and back.
    pub(super) fn sidebar_toggle(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let collapsed = self.chrome.collapsed;
        let toggle = div()
            .id("sidebar-toggle")
            .debug_selector(|| "sidebar-toggle".to_owned())
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(unit(size::SEGMENT))
            .rounded(theme::radius_control())
            .cursor_pointer()
            .hover(|style| style.bg(theme::control()))
            .tip(
                Tooltip::new(if collapsed {
                    "Show section names"
                } else {
                    "Show only icons"
                })
                .keys(&[&self.hint(&Command::Sidebar)])
                .build(),
            )
            .child(icon::view(
                if collapsed {
                    Icon::SidebarOpen
                } else {
                    Icon::Sidebar
                },
                theme::muted(),
            ));
        self.control(toggle, cx, |app, _, cx| {
            app.chrome.collapsed = !app.chrome.collapsed;
            cx.notify();
        })
    }

    /// Which folders the sections list, and when and how fast they were scanned.
    fn render_source(&self) -> Div {
        let scanning = matches!(self.session.phase, Phase::Loading(_)) || self.refreshing();
        let (title, detail) = match &self.session.phase {
            _ if scanning => ("Scan in progress", "Reading folders".to_owned()),
            Phase::Ready(report) => (
                "Local scan",
                format!(
                    "{} · {:.1}s",
                    match kuizer::units::since(Some(report.scanned)).as_str() {
                        "-" => "just now".to_owned(),
                        since => since.to_owned(),
                    },
                    report.summary.duration.as_secs_f32()
                ),
            ),
            _ => ("No scan", String::new()),
        };
        let roots = self
            .session
            .roots
            .iter()
            .map(|root| display_path(root))
            .collect::<Vec<_>>()
            .join(", ");
        theme::tabular(div())
            .debug_selector(|| "scan-source".to_owned())
            .flex()
            .flex_col()
            .flex_none()
            .gap(unit(space::XS))
            .mt(unit(space::M))
            .px(unit(space::L))
            .text_size(unit(font::CAPTION))
            .text_color(theme::faint())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(unit(space::M))
                    .child(
                        div()
                            .flex_none()
                            .size(unit(size::DOT))
                            .rounded(theme::radius_pill())
                            .bg(if scanning {
                                theme::bar()
                            } else {
                                theme::bar_strong()
                            }),
                    )
                    .child(title),
            )
            .child(div().truncate().child(roots))
            .child(div().truncate().child(detail))
    }

    pub(super) fn developer_mode(&self) -> bool {
        self.report()
            .map_or(self.session.options.developer, |report| {
                report.options.developer
            })
    }

    pub(super) fn render_sidebar(&self, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let collapsed = self.chrome.collapsed;
        let head = self.render_sidebar_head(window, cx);
        self.chrome
            .stops
            .borrow_mut()
            .within(Some(self.chrome.sidebar_scroll.clone()));
        let mut items: Vec<AnyElement> = Vec::new();
        for tab in Tab::visible(self.developer_mode()) {
            let heading = tab.heading().map(|heading| {
                if collapsed {
                    ui::divider().mx(unit(space::M)).into_any_element()
                } else {
                    ui::caption(heading)
                        .flex_none()
                        .px(unit(space::M))
                        .pt(unit(space::XXL))
                        .pb(unit(space::S))
                        .into_any_element()
                }
            });
            items.extend(heading);
            items.push(self.render_tab(tab, cx).into_any_element());
        }
        self.chrome.stops.borrow_mut().within(None);
        let open = self.overlays.settings.is_some();
        let settings = ui::nav_item("sidebar-settings", open)
            .debug_selector(|| "sidebar-settings".to_owned())
            .when(collapsed, |this| this.justify_center().px_0())
            .tip(
                Tooltip::new("Settings")
                    .keys(&[&self.hint(&Command::Settings)])
                    .build(),
            )
            .child(icon::view(
                Icon::Settings,
                if open { theme::focus() } else { theme::muted() },
            ))
            .when(!collapsed, |this| {
                this.child(div().flex_1().min_w_0().truncate().child("Settings"))
                    .child(ui::figure(self.hint(&Command::Settings)).text_color(theme::faint()))
            });
        let settings = self.control(settings, cx, |app, _, cx| app.open_settings(cx));
        div()
            .id("sidebar")
            .debug_selector(|| "sidebar".to_owned())
            .flex()
            .flex_col()
            .flex_none()
            .w(unit(if collapsed {
                size::SIDEBAR_COLLAPSED
            } else {
                size::SIDEBAR
            }))
            .pt(unit(space::M))
            .pb(unit(space::L))
            .px(unit(if collapsed { space::M } else { space::L }))
            .child(head)
            .child(
                div()
                    .id("sidebar-items")
                    .track_scroll(&self.chrome.sidebar_scroll)
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(items),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .pt(unit(space::M))
                    .border_t_1()
                    .border_color(theme::border())
                    .child(settings)
                    .when(!collapsed, |this| this.child(self.render_source())),
            )
    }

    pub(super) fn render_tab(&self, tab: Tab, cx: &mut Context<Self>) -> Stateful<Div> {
        let active = self.list.tab == tab && self.overlays.settings.is_none();
        let collapsed = self.chrome.collapsed;
        let figure = self.tab_figure(tab);
        let shortcuts = &self.config.route_shortcuts;
        let hints = shortcuts.enabled && shortcuts.hints;
        let keys: Vec<String> = self
            .keymap
            .keys(Scope::Gui, tab.action())
            .filter(|_| hints)
            .map(commands::label)
            .collect();
        let tip = Tooltip::new(tab.term().text())
            .title(match (collapsed, &figure) {
                (true, Some(figure)) => format!("{}  {figure}", tab.label()),
                _ => tab.label().to_owned(),
            })
            .keys(&keys.iter().map(String::as_str).collect::<Vec<_>>())
            .build();
        let item = ui::nav_item(tab.label(), active)
            .debug_selector(|| tab.label().to_owned())
            .when(collapsed, |this| this.justify_center().px_0())
            .tip(tip)
            .child(icon::view(
                tab.icon(),
                if active {
                    theme::focus()
                } else {
                    theme::muted()
                },
            ))
            .when(!collapsed, |this| {
                let hinted = !keys.is_empty();
                this.group("nav")
                    .child(div().flex_1().min_w_0().truncate().child(tab.label()))
                    .children(figure.map(|figure| {
                        ui::figure(figure)
                            .text_color(if active {
                                theme::focus()
                            } else {
                                theme::faint()
                            })
                            .when(hinted, |this| {
                                this.group_hover("nav", |style| style.opacity(0.))
                            })
                    }))
                    .children(keys.first().cloned().map(|key| {
                        ui::figure(key)
                            .absolute()
                            .right(unit(space::M))
                            .opacity(0.)
                            .group_hover("nav", |style| style.opacity(1.))
                    }))
            });
        self.control(item, cx, move |app, _, cx| {
            app.go_to(tab, cx);
            app.enter_list();
        })
    }

    pub(super) fn render_statusbar(&self) -> AnyElement {
        let scanned = match &self.session.phase {
            Phase::Ready(report) if !self.refreshing() => {
                match kuizer::units::since(Some(report.scanned)).as_str() {
                    "-" => "Scanned just now".to_owned(),
                    since => format!("Scanned {since}"),
                }
            }
            Phase::Failed(_) => "Scan failed".to_owned(),
            _ => "Scanning".to_owned(),
        };
        theme::tabular(div())
            .flex()
            .flex_none()
            .items_center()
            .gap(unit(space::XL))
            .h(unit(size::STATUS))
            .px(unit(space::XL))
            .border_t_1()
            .border_color(theme::border())
            .text_size(unit(font::CAPTION))
            .text_color(theme::faint())
            .child(self.render_mode())
            .child(div().flex_none().child(scanned))
            .children(self.render_position())
            .child(self.render_hints())
            .into_any_element()
    }

    pub(super) fn render_mode(&self) -> Div {
        let mode = self.mode();
        let review = self.list.selection.stats().total().review.count;
        let (fill, color) = match mode {
            keys::Mode::Normal => (theme::control(), theme::text()),
            keys::Mode::Visual | keys::Mode::Record => (theme::bar(), theme::on_accent()),
            keys::Mode::Filter => (theme::review_soft(), theme::review()),
            keys::Mode::Confirm => (theme::danger_soft(), theme::danger()),
            keys::Mode::Palette
            | keys::Mode::Settings
            | keys::Mode::Menu
            | keys::Mode::Shortcuts => (theme::tile_selected(), theme::text()),
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(unit(space::S))
            .child(
                theme::label(div())
                    .id("mode")
                    .debug_selector(move || format!("mode-{}", mode.label().to_lowercase()))
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .h(unit(size::CHIP))
                    .min_w(unit(size::MODE))
                    .px(unit(space::S))
                    .rounded(theme::radius_tag())
                    .bg(fill)
                    .text_size(unit(font::CAPTION))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(color)
                    .child(mode.label())
                    .when(mode == keys::Mode::Visual, |this| {
                        this.tip(
                            Tooltip::new("Motions select the rows they pass")
                                .keys(&[
                                    &self.hint(&Command::Visual),
                                    &self.key_hint(Scope::GuiBack, Key::Back),
                                ])
                                .build(),
                        )
                    }),
            )
            .when(!self.list.count.is_empty(), |this| {
                this.child(
                    theme::label(div())
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(unit(space::S))
                        .h(unit(size::CHIP))
                        .px(unit(space::S))
                        .rounded(theme::radius_tag())
                        .bg(theme::tile_selected())
                        .text_color(theme::text())
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.list.count.clone())
                        .child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme::focus())
                                .child("count"),
                        ),
                )
            })
            .when_some(self.asking(), |this, left| {
                this.child(
                    ui::tag(
                        "mode-asking",
                        format!(
                            "Only review items. {} again selects {left}",
                            self.hint(&Command::SelectAll)
                        ),
                        ui::Tone::Review,
                    )
                    .debug_selector(|| "mode-asking".to_owned()),
                )
            })
            .when(review > 0, |this| {
                this.child(
                    ui::tag(
                        "mode-review",
                        format!("{review} review selected"),
                        ui::Tone::Review,
                    )
                    .debug_selector(|| "mode-review".to_owned())
                    .tip(tooltip::term(Term::Review)),
                )
            })
    }

    /// The keys that do the most in the current mode, read from the keymap so a rebind shows.
    fn render_hints(&self) -> Div {
        let list = self.report().is_some() && self.list.tab != Tab::Overview;
        let hints: Vec<(String, &'static str)> = match self.mode() {
            keys::Mode::Normal if list => {
                let mut hints = vec![(self.hint(&Command::Down), "move")];
                if self.list.tab.selects() {
                    hints.push((self.hint(&Command::Toggle), "select"));
                }
                if self.list.tab.bulk() {
                    hints.push((self.hint(&Command::Visual), "visual"));
                }
                hints.push((self.hint(&Command::FocusFilter), "filter"));
                if self.list.tab.selects() {
                    hints.push((self.hint(&Command::Trash), "delete"));
                }
                hints.push((self.hint(&Command::Palette), "commands"));
                hints
            }
            keys::Mode::Normal => vec![
                (self.hint(&Command::Palette), "commands"),
                (self.hint(&Command::Shortcuts), "shortcuts"),
            ],
            keys::Mode::Visual => vec![
                (self.hint(&Command::Down), "extend the selection"),
                (self.hint(&Command::Trash), "delete"),
                (self.key_hint(Scope::GuiBack, Key::Back), "back to normal"),
            ],
            keys::Mode::Filter => vec![
                (
                    self.key_hint(Scope::GuiFilter, Key::ApplyFilter),
                    "keep the filter",
                ),
                (self.key_hint(Scope::GuiFilter, Key::Back), "clear it"),
            ],
            keys::Mode::Record => vec![(self.key_hint(Scope::Settings, Key::Back), "cancel")],
            mode => {
                let (scope, action) = match mode {
                    keys::Mode::Palette => (Scope::Palette, Key::Back),
                    keys::Mode::Settings => (Scope::Settings, Key::Back),
                    keys::Mode::Menu => (Scope::Menu, Key::MenuClose),
                    keys::Mode::Shortcuts => (Scope::Shortcuts, Key::ShortcutsClose),
                    keys::Mode::Confirm => (Scope::Dialog, Key::Back),
                    _ => (Scope::GuiBack, Key::Back),
                };
                vec![(self.key_hint(scope, action), "close")]
            }
        };
        div()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .justify_end()
            .gap(unit(space::XL))
            .overflow_hidden()
            .children(
                hints
                    .into_iter()
                    .filter(|(key, _)| !key.is_empty())
                    .map(|(key, label)| {
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap(unit(space::S))
                            .child(ui::kbd(key))
                            .child(label)
                    }),
            )
    }

    /// Where the cursor is in the artifact list, as row out of rows.
    fn render_position(&self) -> Option<Div> {
        if self.list.tab != Tab::Artifacts || self.list.rows.is_empty() {
            return None;
        }
        let cursor = self.cursor_target()?;
        let row = self.listed_row(None, &cursor, self.row_hint(Tab::Artifacts))?;
        Some(
            ui::tabular(theme::tabular(div()))
                .flex_none()
                .text_color(theme::muted())
                .child(format!("{}/{}", row + 1, self.list.rows.len())),
        )
    }
}

/// The brand mark: a gradient square with the first letter of the name.
fn logo() -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(unit(size::CONTROL - space::M))
        .rounded(theme::radius_control())
        .bg(theme::mark(1))
        .text_color(gpui::white())
        .text_size(unit(font::BRAND))
        .font_weight(FontWeight::SEMIBOLD)
        .child("k")
}
