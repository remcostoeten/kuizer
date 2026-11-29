use gpui::{Animation, AnimationExt, Keystroke};

use super::*;

/// What the trash warning says, word for word.
pub(super) const TRASH_WARNING: &str = "Emptying the trash cannot be undone. Items kuizer moved there earlier can no longer be restored.";

/// The longest count the confirmation takes, in digits.
const COUNT_DIGITS: usize = 7;

/// A removal waiting for its confirmation: the items, what has been typed so far and, when no
/// count has to be typed, whether Cancel has the keyboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Ask {
    pub(super) keys: Vec<(Source, u64)>,
    pub(super) bytes: u64,
    pub(super) generation: u64,
    pub(super) typed: String,
    pub(super) cancel: bool,
}

impl Ask {
    fn has(&self, source: Source) -> bool {
        self.keys.iter().any(|(kind, _)| *kind == source)
    }

    /// Whether the item count has to be typed before the removal can start.
    pub(super) fn counted(&self) -> bool {
        self.has(Source::Big)
    }

    /// Whether the confirmation would start the removal now.
    pub(super) fn ready(&self) -> bool {
        !self.counted() || self.typed == self.keys.len().to_string()
    }
}

/// A removal confirmation that was just answered, sinking away over one motion step.
pub(super) struct Leaving {
    ask: Ask,
    at: Instant,
}

/// @name asks
/// @description Whether removing items of this source needs the inline confirmation: the trash
/// is emptied for good and large files are personal files.
///
/// @example
/// if keys.iter().any(|(source, _)| confirm::asks(*source)) { app.ask_remove(&keys, cx); }
pub(super) fn asks(source: Source) -> bool {
    matches!(source, Source::Trash | Source::Big)
}

impl Kuizer {
    /// Opens the confirmation for these items in the footer, with the keyboard on Cancel or on
    /// the count field, so an Enter that follows at once removes nothing.
    pub(super) fn ask_remove(&mut self, keys: &[(Source, u64)], cx: &mut Context<Self>) {
        let mut seen = HashSet::new();
        let mut resolved = Vec::new();
        let mut bytes = 0u64;
        for &key in keys {
            if seen.insert(key)
                && let Some((_, candidate)) = self.item(key)
            {
                resolved.push(key);
                bytes += candidate.usage.allocated;
            }
        }
        if resolved.is_empty() {
            return;
        }
        self.overlays.menu = None;
        self.list.filtering = false;
        self.overlays.dialog = Some(Dialog::Remove(Ask {
            keys: resolved,
            bytes,
            generation: self.session.report_generation,
            typed: String::new(),
            cancel: true,
        }));
        cx.notify();
    }

    /// Drops any open removal confirmation without animating, used when the report or selection
    /// behind it changes.
    pub(super) fn drop_remove(&mut self) {
        if matches!(self.overlays.dialog, Some(Dialog::Remove(_))) {
            self.overlays.dialog = None;
        }
    }

    /// Closes the confirmation and removes nothing.
    pub(super) fn close_remove(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.overlays.dialog, Some(Dialog::Remove(_))) {
            return;
        }
        if let Some(Dialog::Remove(ask)) = self.overlays.dialog.take() {
            self.leave_remove(ask, cx);
        }
        cx.notify();
    }

    /// Starts the removal when the confirmation is complete and still matches the current report.
    /// A count that does not match keeps the confirmation open.
    pub(super) fn accept_remove(&mut self, cx: &mut Context<Self>) {
        let Some(Dialog::Remove(ask)) = &self.overlays.dialog else {
            return;
        };
        if ask.generation != self.session.report_generation {
            self.close_remove(cx);
            return;
        }
        if !ask.ready() {
            return;
        }
        let Some(Dialog::Remove(ask)) = self.overlays.dialog.take() else {
            return;
        };
        let keys = ask.keys.clone();
        self.leave_remove(ask, cx);
        self.clean_keys(&keys, cx);
        cx.notify();
    }

    fn leave_remove(&mut self, ask: Ask, cx: &mut Context<Self>) {
        if motion::reduced() {
            return;
        }
        let at = Instant::now();
        self.session.remove_leaving = Some(Leaving { ask, at });
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(motion::STEP).await;
            let _ = this.update(cx, |app, cx| {
                if app
                    .session
                    .remove_leaving
                    .as_ref()
                    .is_some_and(|leaving| leaving.at == at)
                {
                    app.session.remove_leaving = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Keys while the confirmation is open. With a count to type, digits and Backspace edit
    /// it and motions are off; otherwise the focus keys move between Cancel and the action.
    /// A held key never confirms.
    pub(super) fn remove_confirm_key(
        &mut self,
        keystroke: &Keystroke,
        repeat: bool,
        cx: &mut Context<Self>,
    ) {
        let action = self
            .keymap
            .lookup(Scope::Dialog, commands::stroke(keystroke));
        let Some(Dialog::Remove(ask)) = &mut self.overlays.dialog else {
            return;
        };
        match action {
            Some(Key::Back) => self.close_remove(cx),
            Some(Key::Confirm) if !ask.counted() && ask.cancel => self.close_remove(cx),
            Some(Key::Confirm) => {
                if !repeat {
                    self.accept_remove(cx);
                }
            }
            Some(Key::DialogToggle) if !ask.counted() => {
                ask.cancel = !ask.cancel;
                cx.notify();
            }
            _ if ask.counted() => {
                let mut typed = ask.typed.clone();
                if field::edit(&self.keymap, &mut typed, keystroke, field::WORDS, || None)
                    && typed.len() <= COUNT_DIGITS
                    && typed.chars().all(|ch| ch.is_ascii_digit())
                {
                    ask.typed = typed;
                    cx.notify();
                }
            }
            _ => {}
        }
    }

    /// The confirmation floating over the bottom of the list, right above the selection
    /// summary: it rises in when asked and sinks away once answered.
    pub(super) fn render_remove_confirm(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (ask, open) = match (&self.overlays.dialog, &self.session.remove_leaving) {
            (Some(Dialog::Remove(ask)), _) => (ask, true),
            (_, Some(leaving)) => (&leaving.ask, false),
            _ => return None,
        };
        let bar = self.remove_bar(ask, open, cx);
        if motion::reduced() {
            return Some(bar.into_any_element());
        }
        Some(
            bar.with_animation(
                if open {
                    "remove-confirm-in"
                } else {
                    "remove-confirm-out"
                },
                Animation::new(motion::STEP).with_easing(motion::ease_out),
                move |bar, progress| {
                    let shown = if open { progress } else { 1.0 - progress };
                    bar.opacity(shown)
                        .relative()
                        .top(unit(space::M * (1.0 - shown)))
                },
            )
            .into_any_element(),
        )
    }

    fn remove_bar(&self, ask: &Ask, open: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let ring = || ring::outline(None, Rc::new(Cell::new(false)));
        let count = ask.keys.len();
        let (trash, big) = (ask.has(Source::Trash), ask.has(Source::Big));
        let only = ask.keys.iter().all(|(source, _)| asks(*source));
        let size = theme::bytes(ask.bytes);
        let title = match (trash, big) {
            (true, false) if only => format!("Empty the trash, {size}?"),
            (false, true) if only => {
                format!("Move {} to the trash, {size}?", plural(count, "large file"))
            }
            _ => format!("Remove {}, {size}?", plural(count, "item")),
        };
        let action = match (trash, big) {
            (true, false) if only => "Empty the trash",
            (false, true) if only => "Move to trash",
            _ => "Remove",
        };
        let all_trashed = ask
            .keys
            .iter()
            .all(|(source, _)| source.trashed(self.config.delete.mode));
        let counted = ask.counted();
        let ready = ask.ready();
        let focus_cancel = open && !counted && ask.cancel;
        let focus_action = open && !counted && !ask.cancel;
        clean::floating(div().id("remove-confirm"))
            .debug_selector(|| "remove-confirm".to_owned())
            .flex()
            .flex_col()
            .gap(unit(space::M))
            .w(unit(size::SUMMARY))
            .max_w_full()
            .p(unit(space::L))
            .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
            .when(trash, |this| {
                this.child(
                    div()
                        .debug_selector(|| "trash-warning".to_owned())
                        .text_size(unit(font::SMALL))
                        .text_color(theme::danger())
                        .child(TRASH_WARNING),
                )
            })
            .when(big, |this| {
                this.child(
                    div()
                        .debug_selector(|| "large-files-note".to_owned())
                        .text_size(unit(font::SMALL))
                        .text_color(theme::muted())
                        .child(
                            "Large files are personal files. They are moved to the trash, never deleted for good, so History can put them back.",
                        ),
                )
            })
            .when(counted, |this| {
                this.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(unit(space::M))
                        .text_size(unit(font::SMALL))
                        .text_color(theme::muted())
                        .child(format!("Type {count} to confirm"))
                        .child(
                            field::view("remove-count", &ask.typed, count.to_string(), open)
                                .debug_selector(|| "remove-count".to_owned())
                                .w(unit(col::S))
                                .text_color(theme::text()),
                        )
                        .when(!ask.typed.is_empty() && !ready, |this| {
                            this.child(
                                div()
                                    .debug_selector(|| "remove-count-wrong".to_owned())
                                    .text_color(theme::danger())
                                    .child(format!("The count is {count}")),
                            )
                        }),
                )
            })
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(unit(space::M))
                    .child(
                        ui::button("remove-cancel", "Cancel", ButtonKind::Secondary, open)
                            .debug_selector(|| "cancel-remove".to_owned())
                            .tip(
                                Tooltip::new("Keep everything")
                                    .keys(&[&self.key_hint(Scope::Dialog, Key::Back)])
                                    .build(),
                            )
                            .when(focus_cancel, |this| this.child(ring()))
                            .when(open, |this| {
                                this.on_click(cx.listener(|app, _: &ClickEvent, _, cx| {
                                    app.close_remove(cx);
                                }))
                            }),
                    )
                    .child(
                        ui::button(
                            "remove-accept",
                            action,
                            if all_trashed {
                                ButtonKind::Primary
                            } else {
                                ButtonKind::Danger
                            },
                            open && ready,
                        )
                        .debug_selector(|| "confirm-remove".to_owned())
                        .tip(
                            Tooltip::new(if counted && !ready {
                                "Type the item count first"
                            } else {
                                "Start the removal"
                            })
                            .keys(&[&self.key_hint(Scope::Dialog, Key::Confirm)])
                            .build(),
                        )
                        .when(focus_action, |this| this.child(ring()))
                        .when(open && ready, |this| {
                            this.on_click(cx.listener(|app, _: &ClickEvent, _, cx| {
                                app.accept_remove(cx);
                            }))
                        }),
                    ),
            )
    }
}
