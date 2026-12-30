use gpui::BoxShadow;

use super::*;

impl Kuizer {
    pub(super) fn restore(&mut self, session: u64, cx: &mut Context<Self>) {
        if !self.can_restore() {
            return;
        }
        let Some(history) = self
            .report()
            .and_then(|report| report.history.as_ref().ok())
            .map(|view| view.history.clone())
        else {
            return;
        };
        let spawned = spawn_worker("kuizer-gui-restore", move || {
            model::restore(history, session)
        });
        let receiver = match spawned {
            Ok(receiver) => receiver,
            Err(error) => {
                self.show_toast(Notice::Failed(format!("Could not restore: {error}")), cx);
                return;
            }
        };
        self.show_toast(Notice::Restoring { session }, cx);
        self.session.restore_task = Some(cx.spawn(async move |this, cx| {
            let message = receiver.await.ok();
            let _ = this.update(cx, |app, cx| app.restored(message, cx));
        }));
    }

    pub(super) fn restored(
        &mut self,
        message: Option<(Result<Restored, String>, Option<HistoryView>)>,
        cx: &mut Context<Self>,
    ) {
        let Some((restored, history)) = message else {
            self.show_toast(
                Notice::Failed("Could not restore: the restore stopped unexpectedly".to_owned()),
                cx,
            );
            return;
        };
        if let Phase::Ready(report) = &mut self.session.phase
            && let Some(history) = history
        {
            report.history = Ok(history);
        }
        self.refresh_stats();
        let notice = match restored {
            Ok(restored) => {
                if restored.items > 0 && matches!(self.session.phase, Phase::Ready(_)) {
                    self.rescan(cx);
                }
                Notice::Restored(restored)
            }
            Err(error) => Notice::Failed(format!("Could not restore: {error}")),
        };
        self.show_toast(notice, cx);
    }

    pub(super) fn trash(&mut self, cx: &mut Context<Self>) {
        if !self.list.selection.is_empty() {
            self.delete(None, cx);
        }
    }

    /// Starts deleting the selection, or one item when `only` is set, unless something stands
    /// in the way.
    pub(super) fn delete(&mut self, only: Option<(Source, u64)>, cx: &mut Context<Self>) {
        match only {
            Some(key) => self.delete_keys(&[key], cx),
            None => {
                let keys: Vec<(Source, u64)> = self
                    .selected()
                    .into_iter()
                    .map(|(source, candidate)| (source, candidate.id))
                    .collect();
                self.delete_keys(&keys, cx);
            }
        }
    }

    /// Starts deleting the specified `(Source, id)` items unless something stands in the way.
    /// Emptying the trash and moving large files away wait for the inline confirmation first.
    pub(super) fn delete_keys(&mut self, keys: &[(Source, u64)], cx: &mut Context<Self>) {
        if !self.removable(keys) {
            return;
        }
        if keys.iter().any(|(source, _)| confirm::asks(*source)) {
            self.ask_remove(keys, cx);
        } else {
            self.clean_keys(keys, cx);
        }
    }

    /// Whether these items can be removed right now: they are in the report and nothing runs
    /// that their removal would have to wait for.
    pub(super) fn removable(&self, keys: &[(Source, u64)]) -> bool {
        let items: Vec<(Source, &Candidate)> =
            keys.iter().filter_map(|&key| self.item(key)).collect();
        let locked = self
            .locked(items.iter().map(|(source, _)| *source))
            .is_some();
        !items.is_empty() && !self.busy() && !locked && !self.saving_protected_paths()
    }

    /// Removes the items through the shared executor, one batch per source with its own guard.
    pub(super) fn clean_keys(&mut self, keys: &[(Source, u64)], cx: &mut Context<Self>) {
        if !self.removable(keys) {
            return;
        }
        let Some(report) = self.report() else {
            return;
        };
        let items: Vec<(Source, &Candidate)> =
            keys.iter().filter_map(|&key| self.item(key)).collect();
        let mut paths: HashMap<Source, HashSet<PathBuf>> = HashMap::new();
        for (source, candidate) in &items {
            paths
                .entry(*source)
                .or_default()
                .insert(candidate.path.clone());
        }
        let mut artifacts = Vec::new();
        let mut caches = Vec::new();
        let mut toolchains = Vec::new();
        let mut docker = Vec::new();
        let mut trash = Vec::new();
        let mut big = Vec::new();
        let mut system = Vec::new();
        for (source, candidate) in items {
            match source {
                Source::Artifact => artifacts.push(candidate.clone()),
                Source::Cache => caches.push(candidate.clone()),
                Source::Toolchain => toolchains.push(candidate.clone()),
                Source::Docker => docker.push(candidate.clone()),
                Source::Trash => trash.push(candidate.clone()),
                Source::Big => big.push(candidate.clone()),
                Source::System => system.push(candidate.clone()),
            }
        }
        let mut batches = Vec::new();
        if !artifacts.is_empty() {
            batches.push(Batch {
                source: Source::Artifact,
                roots: report.roots.clone(),
                candidates: artifacts,
            });
        }
        if !caches.is_empty() {
            batches.push(Batch {
                source: Source::Cache,
                roots: model::cache_roots(&caches),
                candidates: caches,
            });
        }
        if !toolchains.is_empty() {
            batches.push(Batch {
                source: Source::Toolchain,
                roots: kuizer::toolchains::roots(&toolchains),
                candidates: toolchains,
            });
        }
        if !docker.is_empty() {
            batches.push(Batch {
                source: Source::Docker,
                roots: Vec::new(),
                candidates: docker,
            });
        }
        if !trash.is_empty() {
            let mut roots: Vec<PathBuf> = report
                .trash
                .iter()
                .filter(|(_, listed)| trash.iter().any(|picked| picked.id == listed.id))
                .flat_map(|(folder, _)| kuizer::trashcan::roots(folder))
                .collect();
            roots.sort();
            roots.dedup();
            batches.push(Batch {
                source: Source::Trash,
                roots,
                candidates: trash,
            });
        }
        if !big.is_empty() {
            let mut roots = report.roots.clone();
            if self.config.big.downloads {
                roots.extend(kuizer::big::downloads_dir().filter(|dir| dir.is_dir()));
            }
            roots.sort();
            roots.dedup();
            batches.push(Batch {
                source: Source::Big,
                roots,
                candidates: big,
            });
        }
        if !system.is_empty() {
            batches.push(Batch {
                source: Source::System,
                roots: Vec::new(),
                candidates: system,
            });
        }
        self.run_clean(batches, paths, cx);
    }

    /// Hands the batches to a worker and shows their rows as leaving until it reports back.
    pub(super) fn run_clean(
        &mut self,
        batches: Vec<Batch>,
        paths: HashMap<Source, HashSet<PathBuf>>,
        cx: &mut Context<Self>,
    ) {
        let Some(report) = self.report() else {
            return;
        };
        let history = report
            .history
            .as_ref()
            .ok()
            .map(|view| (view.history.clone(), view.trash.clone()));
        let delete_config = self.config.delete.clone();
        let engines = self.config.docker.engines.clone();
        let system_config = self.config.system.clone();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let worker_stop = std::sync::Arc::clone(&stop);
        let tally = std::sync::Arc::new(model::Tally::default());
        let worker_tally = std::sync::Arc::clone(&tally);
        let spawned = spawn_worker("kuizer-gui-clean", move || {
            let batches = batches.into_iter().map(kuizer::explore::refresh).collect();
            model::clean(
                batches,
                &delete_config,
                &engines,
                &system_config,
                history,
                &worker_stop,
                &worker_tally,
            )
        });
        let receiver = match spawned {
            Ok(receiver) => receiver,
            Err(error) => {
                self.overlays.dialog = Some(Dialog::Finished(Finished {
                    removed: 0,
                    removed_bytes: 0,
                    trashed: 0,
                    trashed_bytes: 0,
                    failures: vec![(String::new(), error)],
                    history_error: None,
                }));
                cx.notify();
                return;
            }
        };
        let task = cx.spawn(async move |this, cx| {
            let message = receiver.await.ok();
            let _ = this.update(cx, |app, cx| app.finish(message, cx));
        });
        self.session.cleaning = Some(Cleaning {
            paths,
            started: Instant::now(),
            stop,
            tally,
            _task: task,
        });
        self.show_toast(Notice::Deleting, cx);
    }

    /// Keeps deleted items out of the scan saved for the next launch: a running scan leaves
    /// them out when it saves, and the snapshot already on disk is rewritten without them.
    fn forget_in_snapshot(&self, removed: &HashMap<Source, HashSet<PathBuf>>) {
        let paths: HashSet<PathBuf> = removed.values().flatten().cloned().collect();
        if paths.is_empty() {
            return;
        }
        if self.session.cancel.is_some() {
            self.session.forgotten.add(paths.iter().cloned());
        }
        let (snapshots, roots) = (self.session.snapshots.clone(), self.session.roots.clone());
        let spawned = std::thread::Builder::new()
            .name("kuizer-gui-forget".to_owned())
            .spawn(move || snapshots.forget(&roots, &paths));
        if let Err(error) = spawned {
            eprintln!("kuizer-gui: cannot update the saved scan: {error}");
        }
    }

    /// @name Kuizer::stop_cleaning
    /// @description Stops a running cleanup: items already being deleted finish, the rest stay
    /// in place and are listed as not deleted.
    ///
    /// @example
    /// app.stop_cleaning(cx);
    pub(super) fn stop_cleaning(&mut self, cx: &mut Context<Self>) {
        if let Some(cleaning) = &self.session.cleaning {
            cleaning
                .stop
                .store(true, std::sync::atomic::Ordering::Relaxed);
            cx.notify();
        }
    }

    pub(super) fn finish(
        &mut self,
        message: Option<(Outcome, Result<HistoryView, String>)>,
        cx: &mut Context<Self>,
    ) {
        let cleaning = self.session.cleaning.take();
        if matches!(
            self.overlays.toast,
            Some(Toast {
                notice: Notice::Deleting,
                ..
            })
        ) {
            self.drop_toast(cx);
        }
        let Some((outcome, history)) = message else {
            self.settle(cleaning, HashMap::new(), cx);
            self.overlays.dialog = Some(Dialog::Finished(Finished {
                removed: 0,
                removed_bytes: 0,
                trashed: 0,
                trashed_bytes: 0,
                failures: vec![(String::new(), "the cleanup stopped unexpectedly".to_owned())],
                history_error: None,
            }));
            cx.notify();
            return;
        };
        let mut removed: HashMap<Source, HashSet<PathBuf>> = HashMap::new();
        for (source, removal) in outcome.removed() {
            removed
                .entry(*source)
                .or_default()
                .insert(removal.candidate.path.clone());
        }
        let trashed = || {
            outcome
                .removed()
                .filter(|(source, _)| outcome.trashed(*source))
        };
        let finished = Finished {
            trashed: trashed().count(),
            trashed_bytes: trashed()
                .map(|(_, removal)| removal.candidate.usage.allocated)
                .sum(),
            removed: outcome.removed().count(),
            removed_bytes: outcome
                .removed()
                .map(|(_, removal)| removal.candidate.usage.allocated)
                .sum(),
            failures: outcome
                .failed()
                .map(|(_, removal)| {
                    (
                        display_path(&removal.candidate.path),
                        removal.error.clone().unwrap_or_default(),
                    )
                })
                .collect(),
            history_error: outcome.history_error.clone(),
        };
        let deselected: Vec<(Source, u64)> = self
            .selected()
            .into_iter()
            .filter(|(source, candidate)| {
                removed
                    .get(source)
                    .is_some_and(|paths| paths.contains(&candidate.path))
            })
            .map(|(source, candidate)| (source, candidate.id))
            .collect();
        for key in &deselected {
            self.list.selection.remove(key);
            self.session.flow.mark(*key, false);
        }
        if let Phase::Ready(report) = &mut self.session.phase {
            report.history = history;
        }
        self.forget_in_snapshot(&removed);
        if self.session.cancel.is_some() {
            self.session.history_fresh = true;
        }
        self.settle(cleaning, removed, cx);
        if finished.trashed > 0 || outcome.failed().any(|(source, _)| *source == Source::Trash) {
            self.remeasure_trash(cx);
        }
        let clean = finished.failures.is_empty() && finished.history_error.is_none();
        if clean && finished.removed > 0 {
            self.show_toast(Notice::Info(finished.summary()), cx);
        }
        self.overlays.dialog = (!clean).then_some(Dialog::Finished(finished));
        cx.notify();
    }

    /// Measures the trash again after a cleanup moved items there or could not empty all of it,
    /// so its section and sidebar figure are right without a rescan.
    fn remeasure_trash(&mut self, cx: &mut Context<Self>) {
        if !self.session.options.trash {
            return;
        }
        let (config, options) = (self.config.clone(), self.session.options.clone());
        let Ok(receiver) = spawn_worker("kuizer-gui-trash", move || {
            model::trash_listing(&config, &options)
        }) else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let Ok(loaded) = receiver.await else {
                return;
            };
            let _ = this.update(cx, |app, cx| {
                let mut dropped = Vec::new();
                app.replace(loaded, &mut dropped);
                app.refresh_stats();
                app.refresh_rows();
                cx.background_spawn(async move { drop(dropped) }).detach();
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn render_toast(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let open = self.overlays.toast.is_some();
        let toast = self
            .overlays
            .toast
            .as_ref()
            .or(self.overlays.toast_leaving.as_ref())?;
        let dismiss = || {
            self.button(
                "dismiss-toast",
                "Dismiss",
                ButtonKind::Ghost,
                true,
                cx,
                |app, _, cx| {
                    app.dismiss_toast(cx);
                },
            )
            .debug_selector(|| "dismiss-toast".to_owned())
            .h(unit(size::SEGMENT))
            .px(unit(space::M))
            .text_size(unit(font::SMALL))
            .tip(
                Tooltip::new("Hide this message")
                    .keys(&[&self.key_hint(Scope::GuiBack, Key::Back)])
                    .build(),
            )
        };
        let line = div()
            .flex()
            .items_center()
            .gap(unit(space::M))
            .min_h(unit(size::SEGMENT));
        let panel = floating(div().id("toast"))
            .debug_selector(|| "toast".to_owned())
            .flex()
            .flex_col()
            .gap(unit(space::S))
            .max_w(unit(size::PALETTE))
            .py(unit(space::S))
            .pl(unit(space::L))
            .pr(unit(space::S))
            .text_size(unit(font::SMALL));
        let panel = match &toast.notice {
            Notice::Deleting => return None,
            Notice::Restoring { session } => panel.child(
                line.child(
                    div()
                        .text_color(theme::muted())
                        .child(format!("Restoring cleanup s{session} from the trash")),
                ),
            ),
            Notice::Restored(restored) => {
                let failed = restored.problems.len();
                panel
                    .child(
                        line.child(div().flex_1().child(if restored.items > 0 {
                            format!(
                                "{}, {} restored",
                                plural(restored.items, "item"),
                                theme::bytes(restored.bytes)
                            )
                        } else {
                            "Nothing was restored".to_owned()
                        }))
                        .child(dismiss()),
                    )
                    .when(failed > 0, |this| {
                        this.child(
                            div()
                                .debug_selector(|| "toast-error".to_owned())
                                .text_color(theme::danger())
                                .child(format!("{} could not be restored", plural(failed, "item"))),
                        )
                        .children(
                            restored
                                .problems
                                .iter()
                                .take(TOAST_PROBLEMS)
                                .enumerate()
                                .map(|(index, (path, reason))| {
                                    div()
                                        .id(("toast-problem", index))
                                        .truncate()
                                        .text_size(unit(font::SMALL))
                                        .text_color(theme::faint())
                                        .tip(tooltip::path(path))
                                        .child(format!("{} {reason}", self.shown_path(path)))
                                }),
                        )
                        .when(failed > TOAST_PROBLEMS, |this| {
                            this.child(
                                div()
                                    .text_size(unit(font::SMALL))
                                    .text_color(theme::faint())
                                    .child(format!(
                                        "and {} more, kuizer history show lists them",
                                        failed - TOAST_PROBLEMS
                                    )),
                            )
                        })
                    })
                    .children(restored.history_error.as_ref().map(|error| {
                        div()
                            .text_color(theme::danger())
                            .child(format!("The history could not be saved: {error}"))
                    }))
            }
            Notice::Failed(error) => panel.child(
                line.child(
                    div()
                        .flex_1()
                        .debug_selector(|| "toast-error".to_owned())
                        .text_color(theme::danger())
                        .child(error.clone()),
                )
                .child(dismiss()),
            ),
            Notice::Info(text) => panel.child(
                line.child(icon::sized(Icon::Check, theme::ok(), size::CHECK))
                    .child(div().flex_1().child(text.clone()))
                    .child(dismiss()),
            ),
        };
        Some(ui::rise("toast-rise", open, panel))
    }

    /// The bar docked under the list while a cleanup runs, with the button that cancels it.
    pub(super) fn render_progress(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let cleaning = self.session.cleaning.as_ref()?;
        let stopping = cleaning.stop.load(std::sync::atomic::Ordering::Relaxed);
        let key = self.key_hint(Scope::Gui, Key::StopDelete);
        let total: usize = cleaning.paths.values().map(HashSet::len).sum();
        let title = if stopping {
            "Cancelling after the items in progress".to_owned()
        } else {
            format!("Deleting {}…", plural(total, "item"))
        };
        let share = cleaning.tally.share(total);
        let elapsed = cleaning.started.elapsed().as_secs();
        let mut detail = format!(
            "{} of {total} done · {}:{:02}",
            cleaning.tally.done(),
            elapsed / 60,
            elapsed % 60
        );
        if cleaning.tally.freed() > 0 {
            detail.push_str(&format!(
                " · {} freed",
                theme::bytes(cleaning.tally.freed())
            ));
        }
        let meter = match share {
            Some(share) => div()
                .h(unit(size::TRACK))
                .w_full()
                .overflow_hidden()
                .rounded(theme::radius_pill())
                .bg(theme::border())
                .child(
                    div()
                        .h_full()
                        .w(relative(share))
                        .rounded(theme::radius_pill())
                        .bg(theme::mark(1)),
                )
                .into_any_element(),
            None => chart::loader(),
        };
        let bar = div()
            .id("progress-bar")
            .debug_selector(|| "progress-bar".to_owned())
            .flex()
            .flex_none()
            .items_center()
            .gap(unit(space::XL))
            .w_full()
            .px(unit(space::GUTTER))
            .py(unit(space::L))
            .border_t_1()
            .border_color(theme::border())
            .bg(theme::active())
            .occlude()
            .child(
                div()
                    .debug_selector(|| "toast-deleting".to_owned())
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(unit(space::S))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .gap(unit(space::L))
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(title),
                            )
                            .children(share.map(|share| {
                                ui::figure(chart::percent(share)).font_weight(FontWeight::MEDIUM)
                            })),
                    )
                    .child(meter)
                    .child(
                        theme::tabular(div())
                            .truncate()
                            .text_size(unit(font::CAPTION))
                            .text_color(theme::muted())
                            .child(detail),
                    ),
            )
            .when(!stopping, |this| {
                this.child(
                    self.button(
                        "stop-delete",
                        "Cancel",
                        ButtonKind::Secondary,
                        true,
                        cx,
                        |app, _, cx| app.stop_cleaning(cx),
                    )
                    .debug_selector(|| "stop-delete".to_owned())
                    .child(ui::kbd(key.clone()))
                    .tip(
                        Tooltip::new("Stop deleting and keep what has not been reached yet")
                            .keys(&[&key])
                            .build(),
                    ),
                )
            });
        Some(ui::rise("progress-rise", true, bar))
    }

    /// What a cleanup that did not fully succeed reports, docked under the list in the place of
    /// the selection bar.
    pub(super) fn render_result(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Some(Dialog::Finished(finished)) = self.overlays.dialog.as_ref() else {
            return None;
        };
        let title = if finished.removed > 0 {
            finished.summary()
        } else if finished.failures.is_empty() {
            "Nothing was deleted".to_owned()
        } else {
            "Not everything was deleted".to_owned()
        };
        let failures =
            finished
                .failures
                .iter()
                .take(LIST_LIMIT)
                .enumerate()
                .map(|(index, (path, error))| {
                    div()
                        .id(("failure", index))
                        .truncate()
                        .text_size(unit(font::SMALL))
                        .text_color(theme::soft())
                        .tip(tooltip::plain(format!("{path}: {error}")))
                        .child(if path.is_empty() {
                            error.clone()
                        } else {
                            format!("{path} · {error}")
                        })
                });
        let more = finished.failures.len().saturating_sub(LIST_LIMIT);
        let bar = div()
            .id("result-bar")
            .debug_selector(|| "result-bar".to_owned())
            .flex()
            .flex_none()
            .items_center()
            .gap(unit(space::XL))
            .w_full()
            .px(unit(space::GUTTER))
            .py(unit(space::XL))
            .border_t_1()
            .border_color(theme::border())
            .bg(theme::active())
            .occlude()
            .child(icon::view(Icon::Close, theme::danger()))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(unit(space::XXS))
                    .child(div().font_weight(FontWeight::MEDIUM).child(title))
                    .children(failures)
                    .when(more > 0, |this| {
                        this.child(ui::note(format!("and {more} more")))
                    })
                    .children(finished.history_error.as_ref().map(|error| {
                        div()
                            .text_size(unit(font::SMALL))
                            .text_color(theme::danger())
                            .child(format!("The history could not be saved: {error}"))
                    })),
            )
            .child(
                ui::button("done", "Done", ButtonKind::Primary, true)
                    .child(ui::kbd(self.key_hint(Scope::Dialog, Key::Confirm)))
                    .tip(
                        Tooltip::new("Close this summary")
                            .keys(&[&self.key_hint(Scope::Dialog, Key::Confirm)])
                            .build(),
                    )
                    .on_click(cx.listener(|app, _: &ClickEvent, _, cx| {
                        app.overlays.dialog = None;
                        cx.notify();
                    })),
            );
        Some(ui::rise("result-rise", true, bar))
    }

    /// The bar docked under the list that sums up the selection and deletes it. It slides out of
    /// the bottom edge, and whatever floats above it moves along.
    pub(super) fn render_summary(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (stats, shown) = self.session.flow.bar()?;
        let total = stats.total();
        let count = total.all.count;
        let review = total.review.count;
        let mode = self.config.delete.mode;
        let lasting = lasting(&stats, mode);
        let trash = self.trashes(&stats);
        let note = match (trash, lasting) {
            (false, _) => "Items will be deleted permanently.".to_owned(),
            (true, 0) => "Items will move to the trash.".to_owned(),
            (true, lasting) => format!(
                "{} to the trash, {} deleted for good",
                count - lasting,
                plural(
                    lasting,
                    if mode == DeleteMode::Trash {
                        "toolchain, Docker or trash item"
                    } else {
                        "item"
                    }
                )
            ),
        };
        let ready = self.report().is_some() && !self.busy();
        let lock = self.trash_lock();
        let close = div()
            .id("summary-close")
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(unit(size::SEGMENT))
            .rounded(theme::radius_control())
            .cursor_pointer()
            .hover(|style| style.bg(theme::hover()))
            .tip(tooltip::plain("Clear the selection in every tab"))
            .child(icon::view(Icon::Close, theme::muted()))
            .on_click(cx.listener(|app, _: &ClickEvent, _, cx| app.clear_selection(cx)));
        let bar = div()
            .id("summary-bar")
            .debug_selector(|| "summary-bar".to_owned())
            .flex()
            .items_center()
            .gap(unit(space::L))
            .w_full()
            .h(unit(size::SUMMARY_HEIGHT))
            .px(unit(space::GUTTER))
            .border_t_1()
            .border_color(theme::border())
            .bg(theme::active())
            .occlude()
            .when(shown < 1.0, |this| this.opacity(shown))
            .child(close)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(unit(space::XXS))
                    .child(
                        div()
                            .id("summary-selection")
                            .flex()
                            .items_baseline()
                            .gap(unit(space::L))
                            .font_weight(FontWeight::MEDIUM)
                            .tip(selection_details(stats))
                            .child(format!("{} selected", plural(count, "item")))
                            .child(
                                ui::figure(theme::bytes(total.all.bytes))
                                    .text_color(theme::focus()),
                            ),
                    )
                    .child(
                        theme::tabular(div())
                            .flex()
                            .text_size(unit(font::CAPTION))
                            .text_color(theme::muted())
                            .when(review > 0, |this| {
                                this.child(
                                    div()
                                        .id("summary-review")
                                        .flex_none()
                                        .text_color(theme::review())
                                        .tip(tooltip::term(Term::Review))
                                        .child(format!("{review} review ·\u{a0}")),
                                )
                            })
                            .child(
                                div()
                                    .debug_selector(move || {
                                        if trash && lasting == 0 {
                                            "trash-note".to_owned()
                                        } else {
                                            "permanent-warning".to_owned()
                                        }
                                    })
                                    .min_w_0()
                                    .truncate()
                                    .child(note),
                            ),
                    ),
            )
            .child(
                self.button(
                    "clear",
                    "Clear",
                    ButtonKind::Ghost,
                    ready,
                    cx,
                    |app, _, cx| app.clear_selection(cx),
                )
                .flex_none()
                .child(ui::kbd(self.key_hint(Scope::Dialog, Key::Back)))
                .tip(tooltip::plain("Clear the selection in every tab")),
            )
            .child(
                self.icon_button(
                    "trash",
                    Icon::Trash,
                    if trash {
                        self.delete_label(&stats).to_owned()
                    } else {
                        format!(
                            "{} {}",
                            self.delete_label(&stats),
                            theme::bytes(total.all.bytes)
                        )
                    },
                    if trash {
                        ButtonKind::Primary
                    } else {
                        ButtonKind::Danger
                    },
                    ready && lock.is_none(),
                    cx,
                    |app, _, cx| app.delete(None, cx),
                )
                .flex_none()
                .child(ui::kbd(self.key_hint(Scope::Dialog, Key::Confirm)))
                .map(|this| match lock {
                    Some(reason) => this.tip(tooltip::plain(reason)),
                    None => this.tip(tooltip::term(Term::Trash)),
                }),
            );
        Some(
            div()
                .flex_none()
                .w_full()
                .h(unit(size::SUMMARY_HEIGHT * shown))
                .child(bar)
                .into_any_element(),
        )
    }

    fn clear_selection(&mut self, cx: &mut Context<Self>) {
        if self.busy() {
            return;
        }
        self.list.selection.clear();
        self.close_remove(cx);
        cx.notify();
    }

    /// Whether removing these items moves any of them to the trash. An empty selection answers
    /// for the setting alone.
    pub(super) fn trashes(&self, stats: &SelectionStats) -> bool {
        let mode = self.config.delete.mode;
        match stats.total().all.count {
            0 => mode == DeleteMode::Trash,
            count => lasting(stats, mode) < count,
        }
    }

    pub(super) fn delete_label(&self, stats: &SelectionStats) -> &'static str {
        if self.trashes(stats) {
            "Move to trash"
        } else {
            "Delete"
        }
    }
}

fn lasting(stats: &SelectionStats, mode: DeleteMode) -> usize {
    Source::ALL
        .into_iter()
        .filter(|source| !source.trashed(mode))
        .map(|source| stats.source(source).all.count)
        .sum()
}

impl Finished {
    fn summary(&self) -> String {
        let deleted = self.removed - self.trashed;
        let freed = theme::bytes(self.removed_bytes - self.trashed_bytes);
        let trashed = format!(
            "{} moved to the trash, {}",
            plural(self.trashed, "item"),
            theme::bytes(self.trashed_bytes)
        );
        match (self.trashed, deleted) {
            (0, _) => format!("{} deleted, {freed} freed", plural(deleted, "item")),
            (_, 0) => trashed,
            _ => format!(
                "{trashed}. {} deleted, {freed} freed",
                plural(deleted, "item")
            ),
        }
    }
}

fn selection_details(
    stats: SelectionStats,
) -> impl Fn(&mut Window, &mut App) -> gpui::AnyView + use<> {
    move |window, cx| {
        let line = |tally: Tally| format!("{}, {}", tally.count, theme::bytes(tally.bytes));
        let total = stats.total();
        Tooltip::details("Selection")
            .row("safe", line(total.safe))
            .row("review", line(total.review))
            .row(
                "Project artifacts",
                line(stats.source(Source::Artifact).all),
            )
            .row("Caches", line(stats.source(Source::Cache).all))
            .row("Toolchains", line(stats.source(Source::Toolchain).all))
            .row("Docker", line(stats.source(Source::Docker).all))
            .row("Trash", line(stats.source(Source::Trash).all))
            .row("Large files", line(stats.source(Source::Big).all))
            .build()(window, cx)
    }
}

/// The look shared by the bars that float over the bottom of the list: the toast and the
/// confirmations.
pub(super) fn floating(bar: Stateful<Div>) -> Stateful<Div> {
    bar.rounded(theme::radius_dialog())
        .bg(theme::elevated())
        .border_1()
        .border_color(theme::border_strong())
        .shadow(vec![
            BoxShadow {
                color: theme::shadow(),
                offset: point(px(0.), px(space::M)),
                blur_radius: px(space::XXL),
                spread_radius: px(0.),
            },
            BoxShadow {
                color: theme::shadow_contact(),
                offset: point(px(0.), px(size::HAIR)),
                blur_radius: px(space::XXS),
                spread_radius: px(0.),
            },
        ])
        .occlude()
}
