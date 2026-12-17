use super::*;

impl Kuizer {
    pub(super) fn render_start(&self, cx: &mut Context<Self>) -> AnyElement {
        let home = platform::home_dir();
        let field_text = if self.start.whole_home {
            home.as_deref().map(display_path).unwrap_or_default()
        } else {
            self.start.folder.clone()
        };
        let typing = !self.start.whole_home && self.chrome.ring.is_none();
        self.chrome
            .stops
            .borrow_mut()
            .within(Some(self.start.scroll.clone()));
        let field = div()
            .id("folder-field")
            .flex()
            .items_center()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .h(unit(size::INPUT))
            .px(unit(space::INSET))
            .rounded(theme::radius_control())
            .font_family(theme::MONO_FONT)
            .bg(theme::panel())
            .border_1()
            .border_color(if self.start.folder_error.is_some() {
                theme::danger()
            } else if typing {
                theme::focus()
            } else {
                theme::border()
            })
            .cursor(CursorStyle::IBeam)
            .tip(
                Tooltip::details("Keyboard")
                    .row(
                        self.key_hint(Scope::Folder, Key::StartScan),
                        "start the scan",
                    )
                    .row(self.key_hint(Scope::Field, Key::FieldPaste), "paste a path")
                    .row(
                        self.key_hint(Scope::Field, Key::FieldDeleteWord),
                        "remove the last folder",
                    )
                    .row(
                        self.key_hint(Scope::Field, Key::FieldClear),
                        "clear the field",
                    )
                    .build(),
            )
            .when(field_text.is_empty(), |this| {
                this.when(typing, |this| {
                    this.child(
                        div()
                            .w(unit(size::HAIR))
                            .h(unit(size::CARET))
                            .bg(theme::text()),
                    )
                })
                .child(
                    div()
                        .pl(unit(space::XXS))
                        .text_color(theme::faint())
                        .child("Type a path, for example ~/apps"),
                )
            })
            .when(!field_text.is_empty(), |this| {
                this.child(
                    div()
                        .flex_none()
                        .text_color(if self.start.whole_home {
                            theme::muted()
                        } else {
                            theme::text()
                        })
                        .child(field_text),
                )
                .when(typing, |this| {
                    this.child(
                        div()
                            .flex_none()
                            .w(unit(size::HAIR))
                            .h(unit(size::CARET))
                            .bg(theme::text()),
                    )
                })
            })
            .on_click(cx.listener(|app, _: &ClickEvent, window, cx| {
                window.focus(&app.chrome.focus);
                app.start.whole_home = false;
                cx.notify();
            }));
        let scope = ui::segments()
            .child(self.control(
                ui::segment("scope-folder", "One folder", !self.start.whole_home)
                    .tip(tooltip::plain("Scan one folder and everything below it")),
                cx,
                |app, _, cx| {
                    app.start.whole_home = false;
                    cx.notify();
                },
            ))
            .child(self.control(
                ui::segment("scope-home", "Whole home folder", self.start.whole_home).tip(
                    tooltip::plain(
                        "Scan everything under your home folder. This takes longer than one project folder",
                    ),
                ),
                cx,
                |app, _, cx| {
                    app.start.whole_home = true;
                    app.start.folder_error = None;
                    cx.notify();
                },
            ));
        let folder_card = div()
            .flex()
            .flex_col()
            .gap(unit(space::L))
            .child(div().flex().child(scope))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(unit(space::M))
                    .child(field)
                    .child(
                        self.icon_button(
                            "browse",
                            Icon::Folder,
                            "Choose folder",
                            ButtonKind::Secondary,
                            true,
                            cx,
                            |app, _, cx| {
                                app.choose_folder(cx);
                            },
                        )
                        .h(unit(size::INPUT))
                        .tip(tooltip::plain("Pick a folder with the system dialog")),
                    )
                    .child(
                        self.icon_button(
                            "start-scan",
                            Icon::Play,
                            "Start scan",
                            ButtonKind::Primary,
                            true,
                            cx,
                            |app, _, cx| {
                                app.start_scan(cx);
                            },
                        )
                        .h(unit(size::INPUT))
                        .tip(
                            Tooltip::new("Scan the chosen folder")
                                .keys(&[&self.key_hint(Scope::Folder, Key::StartScan)])
                                .build(),
                        ),
                    ),
            )
            .children(
                self.start
                    .folder_error
                    .clone()
                    .map(|error| div().text_color(theme::danger()).child(error)),
            )
            .child(
                div()
                    .text_size(unit(font::SMALL))
                    .text_color(theme::faint())
                    .child(if self.start.whole_home {
                        "Walks everything under your home folder. Expect this to take a while."
                            .to_owned()
                    } else {
                        format!(
                            "{} starts the scan. {} pastes a path, {} removes the last folder.",
                            self.key_hint(Scope::Folder, Key::StartScan),
                            self.key_hint(Scope::Field, Key::FieldPaste),
                            self.key_hint(Scope::Field, Key::FieldDeleteWord)
                        )
                    }),
            );

        let recent_card =
            (!self.start.recent.paths.is_empty()).then(|| {
                group("Recent folders").child(
                    div().flex().flex_col().children(
                        self.start
                            .recent
                            .paths
                            .iter()
                            .enumerate()
                            .map(|(index, path)| {
                                let path = path.clone();
                                let label = display_path(&path);
                                let missing = self.start.recent.is_gone(&path);
                                let full = tooltip::path(&path);
                                let pressed = path.clone();
                                let row = div()
                                    .id(("recent", index))
                                    .flex()
                                    .items_center()
                                    .gap(unit(space::M))
                                    .relative()
                                    .h(unit(size::NAV))
                                    .px(unit(space::XS))
                                    .border_b_1()
                                    .border_color(theme::border())
                                    .cursor_pointer()
                                    .hover(|style| style.bg(theme::control()))
                                    .child(icon::view(Icon::Folder, theme::muted()))
                                    .child(
                                        theme::mono(div())
                                            .id(("recent-path", index))
                                            .text_size(unit(font::CAPTION))
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .tip(full)
                                            .text_color(if missing {
                                                theme::faint()
                                            } else {
                                                theme::muted()
                                            })
                                            .child(label),
                                    )
                                    .child(
                                        div()
                                            .text_size(unit(font::SMALL))
                                            .text_color(theme::faint())
                                            .child(if missing {
                                                "missing"
                                            } else {
                                                "double-click to scan"
                                            }),
                                    )
                                    .on_click(cx.listener(
                                        move |app, event: &ClickEvent, _, cx| {
                                            app.pick_recent(&path, cx);
                                            if event.click_count() >= 2 {
                                                app.start_scan(cx);
                                            }
                                        },
                                    ));
                                self.reachable(row, move |app, _, cx| {
                                    app.pick_recent(&pressed, cx);
                                    app.start_scan(cx);
                                })
                            }),
                    ),
                )
            });

        let options = &self.session.options;
        let categories = || {
            Category::ALL
                .into_iter()
                .fold(div().flex().gap(unit(space::XXS)), |row, category| {
                    let on = options.categories.contains(&category);
                    row.child(
                        self.control(
                            div()
                                .id(("category", category as usize))
                                .flex()
                                .items_center()
                                .gap(unit(space::S))
                                .px(unit(space::M))
                                .h(unit(size::SEGMENT))
                                .rounded(theme::radius_control())
                                .cursor_pointer()
                                .text_color(if on { theme::text() } else { theme::faint() })
                                .hover(|style| style.bg(theme::hover()))
                                .tip(tooltip::term(Term::category(category)))
                                .child(ui::checkbox(on))
                                .child(category.as_str()),
                            cx,
                            move |app, _, cx| {
                                app.session.options.toggle_category(category);
                                cx.notify();
                            },
                        ),
                    )
                })
        };
        let size_segments = || {
            start::SIZE_STEPS
                .into_iter()
                .enumerate()
                .fold(ui::segments(), |row, (index, bytes)| {
                    row.child(self.control(
                        ui::segment(
                            ("min-size", index),
                            start::size_label(bytes),
                            options.min_size == bytes,
                        ),
                        cx,
                        move |app, _, cx| {
                            app.session.options.min_size = bytes;
                            cx.notify();
                        },
                    ))
                })
        };
        let depth_segments = || {
            start::DEPTH_STEPS.into_iter().enumerate().fold(
                ui::segments(),
                |row, (index, depth)| {
                    row.child(self.control(
                        ui::segment(
                            ("depth", index),
                            start::depth_label(depth),
                            options.max_depth == depth,
                        ),
                        cx,
                        move |app, _, cx| {
                            app.session.options.max_depth = depth;
                            cx.notify();
                        },
                    ))
                },
            )
        };
        let toggle = |id: &'static str, on: bool, flip: fn(&mut ScanOptions)| {
            self.control(
                div()
                    .id(id)
                    .flex()
                    .items_center()
                    .gap(unit(space::S))
                    .px(unit(space::M))
                    .h(unit(size::SEGMENT))
                    .cursor_pointer()
                    .child(ui::checkbox(on))
                    .child(
                        div()
                            .text_color(theme::muted())
                            .child(if on { "On" } else { "Off" }),
                    ),
                cx,
                move |app, _, cx| {
                    flip(&mut app.session.options);
                    cx.notify();
                },
            )
        };
        let developer_toggle = || {
            self.control(
                div()
                    .id("opt-developer")
                    .debug_selector(|| "opt-developer".to_owned())
                    .flex()
                    .items_center()
                    .gap(unit(space::S))
                    .px(unit(space::M))
                    .h(unit(size::SEGMENT))
                    .cursor_pointer()
                    .child(ui::checkbox(options.developer))
                    .child(
                        div()
                            .text_color(theme::muted())
                            .child(if options.developer { "On" } else { "Off" }),
                    ),
                cx,
                |app, _, cx| {
                    let next = !app.session.options.developer;
                    app.session.options.set_developer(next, &app.config);
                    cx.notify();
                },
            )
        };
        let caches_hint = if options.developer {
            "Measure npm, cargo and pip caches, and the caches apps and browsers keep in your home folder"
        } else {
            "Measure the caches apps and browsers keep in your home folder"
        };
        let folder_options = group("In the chosen folder")
            .child(
                ui::option_row(
                    "Large files and folders",
                    "Find large files and heavy folders. Old files in Downloads are listed too",
                )
                .child(toggle("opt-big", options.big, |options| {
                    options.big = !options.big;
                })),
            )
            .child(
                ui::option_row(
                    "Disk explorer",
                    "Measure every folder under the scanned folders to browse them by size",
                )
                .child(toggle("opt-usage", options.usage, |options| {
                    options.usage = !options.usage;
                })),
            )
            .child(
                ui::option_row(
                    "Whole disk in the explorer",
                    "Measure the whole disk that holds the folder, so the explorer adds up to what the disk uses. Removing still works only inside the folder",
                )
                .child(toggle("opt-whole-disk", options.whole_disk, |options| {
                    options.whole_disk = !options.whole_disk;
                })),
            )
            .child(
                ui::option_row(
                    "Duplicate files",
                    "After the scan, hash files to find identical copies. Reads every file, so it is slower",
                )
                .child(toggle("opt-duplicates", options.duplicates, |options| {
                    options.duplicates = !options.duplicates;
                })),
            )
            .child(
                ui::option_row("Folder depth", "How deep to walk below the chosen folder")
                    .child(depth_segments()),
            )
            .child(
                ui::option_row(
                    "Stay on one file system",
                    "Do not follow into other disks or mounts",
                )
                .child(toggle("opt-one-fs", options.one_file_system, |options| {
                    options.one_file_system = !options.one_file_system;
                })),
            );
        let computer_options = group("On the whole computer, whichever folder you choose")
            .child(
                ui::option_row("Caches", caches_hint).child(toggle(
                    "opt-caches",
                    options.caches,
                    |options| {
                        options.caches = !options.caches;
                    },
                )),
            )
            .child(
                ui::option_row("Trash", "Measure what is already in the trash")
                    .child(toggle("opt-trash", options.trash, |options| {
                        options.trash = !options.trash;
                    })),
            )
            .child(
                ui::option_row(
                    "System caches",
                    "List the downloads and logs your package tools keep, such as pacman, apt and the journal",
                )
                .child(toggle("opt-system", options.system, |options| {
                    options.system = !options.system;
                })),
            );
        let developer_options = group("Developer")
            .child(
                ui::option_row(
                    "Developer items",
                    "Build artifacts and git repositories in the chosen folder, and developer caches, toolchains and Docker/Podman on the whole computer",
                )
                .child(developer_toggle()),
            )
            .when(options.developer, |this| {
                this.child(
                    ui::option_row("Kinds of artifacts", "Which detected folders to list")
                        .child(categories()),
                )
                .child(
                    ui::option_row("Smallest item", "Skip artifacts below this size")
                        .child(size_segments()),
                )
                .child(
                    ui::option_row(
                        "Toolchains",
                        "List rustup, Node, Python, Java and Go versions and the projects that pin them",
                    )
                    .child(toggle("opt-toolchains", options.toolchains, |options| {
                        options.toolchains = !options.toolchains;
                    })),
                )
                .child(
                    ui::option_row(
                        "Docker and Podman",
                        "List dangling images, stopped containers, build cache and unused volumes",
                    )
                    .child(toggle("opt-docker", options.docker, |options| {
                        options.docker = !options.docker;
                    })),
                )
                .child(
                    ui::option_row(
                        "Git repositories",
                        "Find loose git objects to pack and branches that are already merged",
                    )
                    .child(toggle("opt-repos", options.repos, |options| {
                        options.repos = !options.repos;
                    })),
                )
            });

        div()
            .id("start")
            .track_scroll(&self.start.scroll)
            .flex()
            .flex_col()
            .items_center()
            .size_full()
            .overflow_y_scroll()
            .px(unit(space::XXL))
            .py(unit(size::INPUT))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(unit(space::XXL))
                    .w_full()
                    .max_w(unit(size::PAGE))
                    .child(mascot::beside(
                        Mood::Idle,
                        div()
                            .flex()
                            .flex_col()
                            .gap(unit(space::XS))
                            .child(
                                theme::display(div())
                                    .text_size(unit(font::START))
                                    .child("Start a scan"),
                            )
                            .child(div().text_color(theme::muted()).child(
                                "Choose what to measure. Nothing is removed until you select it.",
                            )),
                    ))
                    .child(folder_card)
                    .children(recent_card)
                    .child(folder_options)
                    .child(computer_options)
                    .child(developer_options),
            )
            .into_any_element()
    }

    pub(super) fn start_scan(&mut self, cx: &mut Context<Self>) {
        if self.busy() {
            return;
        }
        let path = if self.start.whole_home {
            platform::home_dir()
        } else {
            self.picked_path()
                .or_else(|| start::expand(&self.start.folder))
        };
        let Some(path) = path else {
            self.start.folder_error = Some("Type a folder or choose one".to_owned());
            cx.notify();
            return;
        };
        let checked = cx.background_spawn(async move {
            start::check_folder(&path).map(|root| scan::normalize_roots(&[root]))
        });
        self.start.folder_check = Some(cx.spawn(async move |this, cx| {
            let result = checked.await;
            this.update(cx, |app, cx| match result {
                Ok(roots) => {
                    app.start.folder_error = None;
                    app.session.roots = roots;
                    app.start.recent.remember(&app.session.roots);
                    app.rescan(cx);
                }
                Err(error) => {
                    app.start.folder_error = Some(error);
                    cx.notify();
                }
            })
            .ok();
        }));
    }

    pub(super) fn cancel_scan(&mut self, cx: &mut Context<Self>) {
        if let Some(cancel) = self.session.cancel.take() {
            cancel.cancel();
        }
        self.session.task = None;
        let refreshed = std::mem::take(&mut self.session.refreshed);
        cx.background_spawn(async move { drop(refreshed) }).detach();
        self.scan_over();
        self.set_phase(Phase::Start, cx);
        cx.notify();
    }

    /// Ends the running scan and keeps what it found so far. Parts that had not finished stay
    /// empty, and the report is marked as stopped early.
    ///
    /// Every part was filtered as it arrived, so a report already on screen keeps its rows,
    /// figures and map as they are; only a scan still in its activity view builds them, from the
    /// few parts that arrived before any artifact. What the stop throws away is dropped off the
    /// UI thread.
    pub(super) fn stop_scan(&mut self, cx: &mut Context<Self>) {
        if let Some(cancel) = self.session.cancel.take() {
            cancel.cancel();
        }
        self.session.task = None;
        let mut dropped = vec![Loaded::Found(std::mem::take(&mut self.session.refreshed))];
        let shown = matches!(self.session.phase, Phase::Loading(_));
        if shown {
            self.show_parts(&mut dropped);
        }
        if let Phase::Ready(report) = &mut self.session.phase {
            report.summary.cancelled = true;
            if shown {
                report.drop_paths(&self.session.excluded);
            }
        }
        self.scan_over();
        if shown {
            self.refresh_stats();
            self.refresh_rows();
            self.refresh_map(cx);
        }
        cx.background_spawn(async move { drop(dropped) }).detach();
        cx.notify();
    }

    pub(super) fn new_scan(&mut self, cx: &mut Context<Self>) {
        if self.busy() || self.refreshing() {
            return;
        }
        self.list.selection.clear();
        self.list.rows.clear();
        self.session.previous_scan = None;
        self.session.growth = None;
        self.drop_toast(cx);
        self.set_phase(Phase::Start, cx);
        cx.notify();
    }

    pub(super) fn choose_folder(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Scan this folder".into()),
        });
        cx.spawn(async move |this, cx| {
            let picked = picked.await;
            let _ = this.update(cx, |app, cx| {
                match picked {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.first() {
                            app.start.folder = display_path(path);
                            app.start.whole_home = false;
                            app.start.folder_error = None;
                        }
                    }
                    Ok(Err(error)) => {
                        app.start.folder_error =
                            Some(format!("The folder picker is not available: {error}"));
                    }
                    Ok(Ok(None)) | Err(_) => {}
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn show_folder(&mut self, path: &Path) {
        let shown = display_path(path);
        self.start.picked_folder = Some((shown.clone(), path.to_path_buf()));
        self.start.folder = shown;
    }

    fn picked_path(&self) -> Option<PathBuf> {
        self.start
            .picked_folder
            .as_ref()
            .filter(|(shown, _)| *shown == self.start.folder)
            .map(|(_, path)| path.clone())
    }

    pub(super) fn pick_recent(&mut self, path: &Path, cx: &mut Context<Self>) {
        self.show_folder(path);
        self.start.whole_home = false;
        self.start.folder_error = None;
        cx.notify();
    }

    /// Types a key into the folder field, or starts the scan on Enter. Returns false for a key
    /// the field does not take, so it can run a command instead.
    pub(super) fn type_folder(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let keystroke = &event.keystroke;
        if self
            .keymap
            .matches(Scope::Folder, Key::StartScan, commands::stroke(keystroke))
        {
            self.start_scan(cx);
            return true;
        }
        let paste = || cx.read_from_clipboard().and_then(|item| item.text());
        if !field::edit(
            &self.keymap,
            &mut self.start.folder,
            keystroke,
            field::PATH,
            paste,
        ) {
            return false;
        }
        self.start.whole_home = false;
        self.start.folder_error = None;
        cx.notify();
        true
    }

    pub(super) fn render_loading(&self, activity: &Activity) -> AnyElement {
        let status = self.list.tab.status(activity, &self.session.options);
        let header = div()
            .flex()
            .items_end()
            .gap(unit(space::XL))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(unit(space::XXS))
                    .child(
                        theme::display(div())
                            .text_size(unit(font::HEADING))
                            .child(self.list.tab.label()),
                    )
                    .child(
                        div()
                            .debug_selector(|| status.to_owned())
                            .text_color(theme::muted())
                            .child(status),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(unit(space::M))
                    .flex_none()
                    .text_size(unit(font::SMALL))
                    .text_color(theme::faint())
                    .child(
                        ui::tabular(div().text_color(theme::muted()))
                            .child(activity::took(self.session.started.elapsed())),
                    )
                    .child(ui::kbd(self.hint(&Command::StopScan)))
                    .child("keeps what it found")
                    .child(ui::kbd(self.key_hint(Scope::GuiBack, Key::Back)))
                    .child("cancels"),
            );
        let steps =
            ui::card("Progress").child(div().flex().flex_col().children(
                Step::ALL.into_iter().map(|step| {
                    step_row(step, activity, &self.session.options, &self.session.roots)
                }),
            ));
        scroll("loading")
            .debug_selector(|| "activity".to_owned())
            .child(mascot::beside(Mood::Sweeping, header))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap(unit(space::L))
                    .child(steps.flex_1().min_w(unit(size::LIST)))
                    .child(
                        found_card(activity, &self.session.roots)
                            .flex_1()
                            .min_w(unit(size::LIST)),
                    ),
            )
            .into_any_element()
    }
}

/// A part of the start screen: a small label and the rows under it.
fn group(title: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .child(ui::caption(title).pb(unit(space::M)))
}

pub(super) fn step_row(
    step: Step,
    activity: &Activity,
    options: &ScanOptions,
    roots: &[PathBuf],
) -> Div {
    let state = activity.state(step, options);
    let running = match state {
        State::Active(running) => Some(running),
        _ => None,
    };
    let active = running.is_some();
    let (detail, took) = match &state {
        State::Off => ("Off".to_owned(), String::new()),
        State::Pending => (String::new(), String::new()),
        State::Active(running) => (activity.detail(running), String::new()),
        State::Done(done) => (done.result.clone(), activity::took(done.took)),
    };
    let quiet = matches!(state, State::Off | State::Pending);
    let line = div()
        .flex()
        .items_center()
        .gap(unit(space::L))
        .h(unit(size::row()))
        .child(step_dot(step, &state))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_color(if quiet { theme::faint() } else { theme::text() })
                .when(active, |label| label.font_weight(FontWeight::MEDIUM))
                .child(step.label()),
        )
        .child(
            ui::tabular(div())
                .flex_none()
                .text_size(unit(font::SMALL))
                .text_color(if active {
                    theme::text()
                } else {
                    theme::muted()
                })
                .when(quiet, |detail| detail.text_color(theme::faint()))
                .child(detail),
        )
        .child(
            ui::tabular(column(col::XS))
                .flex()
                .justify_end()
                .text_size(unit(font::SMALL))
                .text_color(theme::faint())
                .child(took),
        );
    let mut row = div()
        .debug_selector(move || format!("step-{step:?}"))
        .flex()
        .flex_col()
        .child(line);
    if let Some(running) = running {
        let indent = unit(size::DOT + space::L);
        if let Some((done, total)) = running.count
            && total > 0
        {
            row = row.child(
                div().pl(indent).pb(unit(space::S)).child(
                    div()
                        .w_full()
                        .h(unit(size::TRACK))
                        .bg(theme::track())
                        .child(
                            div()
                                .h_full()
                                .w(gpui::relative(done as f32 / total as f32))
                                .bg(theme::bar()),
                        ),
                ),
            );
        }
        if let Some(current) = &running.current {
            row = row.child(
                div()
                    .debug_selector(|| "current".to_owned())
                    .pl(indent)
                    .pb(unit(space::S))
                    .truncate()
                    .text_size(unit(font::SMALL))
                    .text_color(theme::faint())
                    .child(model::short_path(current, roots)),
            );
        }
    }
    row
}

pub(super) fn step_dot(step: Step, state: &State) -> AnyElement {
    let dot = div()
        .flex_none()
        .size(unit(size::DOT))
        .rounded(theme::radius_dot());
    match state {
        State::Done(_) => dot.bg(theme::faint()).into_any_element(),
        State::Active(_) => chart::breathe(
            ElementId::Name(format!("step-dot-{step:?}").into()),
            dot.bg(theme::bar()),
        ),
        State::Pending => dot
            .border_1()
            .border_color(theme::border_strong())
            .into_any_element(),
        State::Off => dot.bg(theme::border()).into_any_element(),
    }
}

pub(super) fn found_card(activity: &Activity, roots: &[PathBuf]) -> Div {
    let total = div()
        .flex()
        .items_center()
        .justify_between()
        .child(ui::title("Largest found so far"))
        .child(
            ui::tabular(div())
                .debug_selector(|| "found-total".to_owned())
                .text_size(unit(font::SMALL))
                .text_color(theme::muted())
                .child(format!(
                    "{}, {}",
                    plural(activity.found as usize, "item"),
                    theme::bytes(activity.bytes)
                )),
        );
    let rows: Vec<Div> = activity
        .largest
        .iter()
        .map(|found| {
            div()
                .flex()
                .items_center()
                .gap(unit(space::L))
                .h(unit(size::row()))
                .border_t_1()
                .border_color(theme::border())
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(model::short_path(&found.path, roots)),
                )
                .child(
                    div()
                        .w(unit(col::XL))
                        .flex_none()
                        .truncate()
                        .text_size(unit(font::SMALL))
                        .text_color(theme::muted())
                        .child(found.name.clone()),
                )
                .child(
                    ui::tabular(column(col::S))
                        .flex()
                        .justify_end()
                        .child(theme::bytes(found.bytes)),
                )
        })
        .collect();
    let card = div()
        .flex()
        .flex_col()
        .min_w_0()
        .gap(unit(space::L))
        .p(unit(space::XL))
        .rounded(theme::radius_panel())
        .bg(theme::panel())
        .border_1()
        .border_color(theme::border())
        .child(total);
    if rows.is_empty() {
        card.child(
            div()
                .text_size(unit(font::SMALL))
                .text_color(theme::faint())
                .child("Nothing found yet"),
        )
    } else {
        card.child(div().flex().flex_col().children(rows))
    }
}
