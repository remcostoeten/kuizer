//! The section content drawn as its own cached view. A frame that only moves the loader, shows a
//! tooltip or changes something around the content reuses the lists from the frame before
//! instead of building them again. Any change to the app redraws the content too, except the ones
//! that go through `Chrome`.
//!
//! Tests leave it uncached, since GPUI's test `debug_bounds` misses elements a cached view reuses.

use gpui::{AnyView, StyleRefinement, Subscription, WeakEntity};

use super::*;

pub(super) struct Pane {
    app: WeakEntity<Kuizer>,
    _redraw: Subscription,
    #[cfg(test)]
    renders: usize,
}

impl Pane {
    fn new(app: &Entity<Kuizer>, cx: &mut Context<Self>) -> Self {
        Self {
            app: app.downgrade(),
            _redraw: cx.observe(app, |_, _, cx| cx.notify()),
            #[cfg(test)]
            renders: 0,
        }
    }
}

impl Render for Pane {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.renders += 1;
        }
        let Some(app) = self.app.upgrade() else {
            return div().into_any_element();
        };
        app.update(cx, |app, cx| {
            app.refresh_diagnostics(cx);
            app.list.cursor_bounds.set(None);
            app.region(Region::Content);
            app.render_content(cx)
        })
    }
}

pub(super) struct Chrome;

impl Render for Chrome {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// What floats over the bottom of the content: the toast, the confirmations and the selection
/// bar. It is a view of its own, so each frame of their motion leaves the cached content alone.
pub(super) struct Dock {
    app: WeakEntity<Kuizer>,
}

impl Render for Dock {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(app) = self.app.upgrade() else {
            return div().into_any_element();
        };
        let app_state = app.read(cx);
        if app_state.session.flow.bar_moving() || app_state.session.cleaning.is_some() {
            window.request_animation_frame();
        }
        app.update(cx, |app, cx| app.render_dock(cx))
    }
}

impl Kuizer {
    fn render_dock(&self, cx: &mut Context<Self>) -> AnyElement {
        self.region(Region::Toast);
        let toast = self.render_toast(cx);
        self.region(Region::Statusbar);
        let mut bars: Vec<AnyElement> = toast.into_iter().collect();
        let mut docked = 0.0;
        if !matches!(self.session.phase, Phase::Start) {
            let summary = self.render_summary(cx);
            bars.extend(self.render_branch_confirm(cx));
            bars.extend(self.render_exclude_confirm(cx));
            bars.extend(self.render_remove_confirm(cx));
            docked = self.session.flow.bar().map_or(0.0, |(_, shown)| shown);
            match self.render_progress(cx).or_else(|| self.render_result(cx)) {
                Some(bar) => {
                    docked = 1.0;
                    bars.push(bar);
                }
                None => bars.extend(summary),
            }
        }
        if bars.is_empty() {
            return div().into_any_element();
        }
        div()
            .absolute()
            .bottom_0()
            .left_0()
            .right_0()
            .flex()
            .flex_col()
            .items_center()
            .gap(unit(space::S))
            .pb(unit(space::L * (1.0 - docked)))
            .children(bars)
            .into_any_element()
    }

    pub(super) fn dock_view(&mut self, cx: &mut Context<Self>) -> Entity<Dock> {
        let app = cx.weak_entity();
        self.chrome
            .dock
            .get_or_insert_with(|| cx.new(|_| Dock { app }))
            .clone()
    }

    pub(super) fn redraw_chrome(&self, cx: &mut Context<Self>) {
        match &self.chrome.view {
            Some(chrome) => {
                let id = chrome.entity_id();
                let app: &mut App = cx;
                app.notify(id);
            }
            None => cx.notify(),
        }
    }

    pub(super) fn chrome_view(&mut self, cx: &mut Context<Self>) -> Entity<Chrome> {
        self.chrome
            .view
            .get_or_insert_with(|| cx.new(|_| Chrome))
            .clone()
    }

    /// The content of the current section as a cached view that fills its parent.
    pub(super) fn content_pane(&mut self, cx: &mut Context<Self>) -> AnyView {
        let app = cx.entity();
        let pane = self
            .chrome
            .content
            .get_or_insert_with(|| cx.new(|cx| Pane::new(&app, cx)))
            .clone();
        let view = AnyView::from(pane);
        if self.chrome.cache_content {
            view.cached(StyleRefinement::default().size_full())
        } else {
            view
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, VisualTestContext};

    use super::*;
    use crate::app::tests::scanned;

    fn renders(view: &Entity<Kuizer>, cx: &mut VisualTestContext) -> usize {
        let pane = view.read_with(cx, |app, _| {
            app.chrome.content.clone().expect("the content pane")
        });
        pane.read_with(cx, |pane, _| pane.renders)
    }

    fn draw(cx: &mut VisualTestContext) {
        cx.update(|window, cx| window.draw(cx).clear());
    }

    #[gpui::test]
    fn the_loader_moves_without_drawing_the_content_again(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        cx.update(bind_keys);
        let (view, cx) = scanned(cx, dir.path(), Tab::Artifacts);
        view.update(cx, |app, cx| {
            app.chrome.cache_content = true;
            app.session.stale = Some(SystemTime::now());
            cx.notify();
        });
        draw(cx);
        let before = renders(&view, cx);
        let loader = view.read_with(cx, |app, _| app.chrome.loader.clone().expect("the loader"));
        cx.update(|_, cx| cx.notify(loader.entity_id()));
        draw(cx);
        assert_eq!(
            renders(&view, cx),
            before,
            "a loader frame reuses the content"
        );

        cx.simulate_keystrokes("j");
        draw(cx);
        assert!(
            renders(&view, cx) > before,
            "a change to the app draws it again"
        );
    }

    #[gpui::test]
    fn chrome_changes_and_unseen_progress_leave_the_content_alone(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        cx.update(bind_keys);
        let (view, cx) = scanned(cx, dir.path(), Tab::Artifacts);
        view.update(cx, |app, cx| {
            app.chrome.cache_content = true;
            cx.notify();
        });
        draw(cx);
        let before = renders(&view, cx);

        view.update(cx, |app, cx| app.redraw_chrome(cx));
        draw(cx);
        assert_eq!(renders(&view, cx), before, "a hover mark is chrome only");

        let dock = view.read_with(cx, |app, _| app.chrome.dock.clone().expect("the dock"));
        cx.update(|_, cx| cx.notify(dock.entity_id()));
        draw(cx);
        assert_eq!(
            renders(&view, cx),
            before,
            "a frame of a toast or the selection bar reuses the content"
        );

        view.update(cx, |app, cx| {
            app.session.cancel = Some(Cancel::new());
            app.session.pending = HashSet::from([Part::Docker]);
            app.take(vec![Update::Activity(Box::default())], cx);
        });
        draw(cx);
        assert_eq!(
            renders(&view, cx),
            before,
            "progress of a section that is not open is not drawn"
        );

        view.update(cx, |app, cx| {
            app.list.tab = Tab::Docker;
            app.take(vec![Update::Activity(Box::default())], cx);
        });
        draw(cx);
        assert!(
            renders(&view, cx) > before,
            "the open section shows its own progress"
        );
    }
}
