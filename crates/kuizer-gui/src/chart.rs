use gpui::{
    Animation, AnimationExt, AnyElement, Context, Div, ElementId, IntoElement, ParentElement,
    Render, Rgba, SharedString, Styled, Window, div, prelude::*, relative,
};
use kuizer::stats::Bucket;

use crate::motion;
use crate::theme::{self, font, size, space, unit};
use crate::tooltip::{Tip, Tooltip};

const SWEEP_WIDTH: f32 = 0.3;

pub struct Segment {
    pub label: SharedString,
    pub bytes: u64,
    pub fill: Rgba,
    pub note: Option<SharedString>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Measure {
    Bytes,
    Count,
}

impl Measure {
    fn of(self, bucket: &Bucket) -> u64 {
        match self {
            Self::Bytes => bucket.bytes,
            Self::Count => bucket.count as u64,
        }
    }
}

/// @name composition
/// @description A stacked bar of `segments` as parts of `whole`, with a legend underneath.
/// Each part shows its size and share in a tooltip. Parts too small to see keep a sliver so
/// they can still be hovered.
///
/// @example
/// composition("disk", &segments, disk_size)
pub fn composition(id: &'static str, segments: &[Segment], whole: u64) -> Div {
    let bar = div()
        .flex()
        .w_full()
        .h(unit(size::METER))
        .gap(unit(space::XS - size::HAIR))
        .children(
            segments
                .iter()
                .enumerate()
                .filter(|(_, segment)| segment.bytes > 0)
                .map(|(index, segment)| {
                    let share = theme::share(segment.bytes, whole);
                    div()
                        .id((id, index))
                        .debug_selector(move || format!("{id}-{index}"))
                        .h_full()
                        .w(relative(share))
                        .min_w(unit(size::SLIVER + space::S))
                        .flex_shrink()
                        .rounded(theme::radius_checkbox())
                        .border_1()
                        .border_color(theme::border())
                        .bg(segment.fill)
                        .hover(|style| style.border_color(theme::focus()))
                        .tip(segment_tip(segment, share))
                }),
        );
    let legend = theme::mono(div())
        .flex()
        .flex_wrap()
        .gap_x(unit(space::XXL))
        .gap_y(unit(space::S))
        .pt(unit(space::M))
        .text_size(unit(font::CAPTION))
        .children(segments.iter().enumerate().map(|(index, segment)| {
            div()
                .id(ElementId::NamedInteger(legend_id(id), index as u64))
                .debug_selector(move || format!("{id}-legend-{index}"))
                .group("legend")
                .flex()
                .items_center()
                .gap(unit(space::M))
                .text_color(theme::muted())
                .child(swatch(segment.fill).border_1().border_color(
                    if segment.fill == theme::panel() {
                        theme::faint()
                    } else {
                        segment.fill
                    },
                ))
                .child(
                    div()
                        .font_family(theme::FONT)
                        .group_hover("legend", |style| style.text_color(theme::text()))
                        .child(segment.label.to_lowercase()),
                )
                .child(theme::bytes(segment.bytes))
                .tip(segment_tip(segment, theme::share(segment.bytes, whole)))
        }));
    div()
        .flex()
        .flex_col()
        .gap(unit(space::XS))
        .child(bar)
        .child(ruler(whole))
        .child(legend)
}

/// The scale under a disk bar: a tick per round step of the disk's unit, and the full size at
/// the end.
fn ruler(whole: u64) -> Div {
    let tick = |label: String| {
        div()
            .flex()
            .flex_col()
            .gap(unit(space::XXS))
            .child(
                div()
                    .w(unit(size::HAIR))
                    .h(unit(size::TICK))
                    .bg(theme::border()),
            )
            .child(label)
    };
    theme::mono(div())
        .relative()
        .h(unit(size::KEY))
        .w_full()
        .text_size(unit(font::TINY))
        .text_color(theme::faint())
        .children(
            ticks(whole)
                .into_iter()
                .map(|(at, label)| tick(label).absolute().top_0().left(relative(at))),
        )
        .child(
            tick(theme::bytes(whole))
                .absolute()
                .top_0()
                .right_0()
                .items_end(),
        )
}

/// @name ticks
/// @description Where a scale from zero to `whole` bytes puts its labels: round numbers of the
/// largest unit that fits, at most ten, as a fraction of the width and the number. The end of
/// the scale is left free for the full size.
///
/// @example
/// assert_eq!(ticks(1 << 30)[0], (0.0, "0".to_owned()));
#[allow(
    clippy::cast_precision_loss,
    reason = "tick positions only need a few significant digits"
)]
fn ticks(whole: u64) -> Vec<(f32, String)> {
    const LAST: f32 = 0.92;
    const MOST: f64 = 10.;
    if whole < 1 << 20 {
        return vec![(0., "0".to_owned())];
    }
    let unit = [1_u64 << 40, 1 << 30, 1 << 20]
        .into_iter()
        .find(|unit| whole >= *unit)
        .unwrap_or(1);
    let size = whole as f64 / unit as f64;
    let step = [0.1, 0.2, 0.5, 1., 2., 5., 10., 20., 50., 100., 200.]
        .into_iter()
        .find(|step| size / step <= MOST)
        .unwrap_or(500.);
    (0..=10_u32)
        .map(|index| f64::from(index) * step)
        .map(|value| ((value / size) as f32, value))
        .take_while(|(at, _)| *at < LAST)
        .map(|(at, value)| {
            let label = if step < 1. && value > 0. {
                format!("{value:.1}")
            } else {
                format!("{value:.0}")
            };
            (at, label)
        })
        .collect()
}

fn segment_tip(
    segment: &Segment,
    share: f32,
) -> impl Fn(&mut gpui::Window, &mut gpui::App) -> gpui::AnyView + 'static {
    let tip = Tooltip::details(segment.label.clone())
        .row("Size", theme::bytes(segment.bytes))
        .row("Share", percent(share));
    match &segment.note {
        Some(note) => tip.note(note.clone()),
        None => tip,
    }
    .build()
}

fn legend_id(id: &'static str) -> SharedString {
    format!("{id}-legend").into()
}

/// @name columns
/// @description A column chart of `buckets`, scaled to the largest one by `measure`. Every
/// column shows its exact size and item count in a tooltip; `counted` labels the item count.
///
/// @example
/// columns("ages", &stats::by_age(&candidates, now), Measure::Bytes, "Items")
pub fn columns(
    id: &'static str,
    buckets: &[Bucket],
    measure: Measure,
    counted: &'static str,
) -> Div {
    let largest = buckets
        .iter()
        .map(|bucket| measure.of(bucket))
        .max()
        .unwrap_or(0);
    div()
        .flex()
        .gap(unit(space::M))
        .w_full()
        .children(buckets.iter().enumerate().map(|(index, bucket)| {
            let value = measure.of(bucket);
            let height = theme::share(value, largest);
            let fill = if value == 0 {
                theme::border()
            } else if index + 1 == buckets.len() {
                theme::bar_strong()
            } else {
                theme::bar_mid()
            };
            div()
                .id((id, index))
                .debug_selector(move || format!("{id}-{index}"))
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(unit(space::S))
                .group(SharedString::from(format!("{id}-{index}")))
                .tip(
                    Tooltip::details(bucket.label.clone())
                        .row("Size", theme::bytes(bucket.bytes))
                        .row(counted, bucket.count.to_string())
                        .build(),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .justify_end()
                        .h(unit(size::COLUMNS))
                        .border_b_1()
                        .border_color(theme::border())
                        .child(
                            div()
                                .w_full()
                                .h(relative(height))
                                .min_h(unit(size::MARKER))
                                .bg(fill)
                                .group_hover(format!("{id}-{index}"), |style| {
                                    style.bg(theme::bar())
                                }),
                        ),
                )
                .child(
                    theme::mono(div())
                        .truncate()
                        .text_size(unit(font::TINY))
                        .text_color(theme::faint())
                        .child(bucket.label.to_uppercase()),
                )
        }))
}

pub fn swatch(fill: Rgba) -> Div {
    div().size(unit(size::SWATCH)).flex_none().bg(fill)
}

pub fn breathe(id: impl Into<ElementId>, element: Div) -> AnyElement {
    if motion::reduced() {
        return element.opacity(theme::DIM).into_any_element();
    }
    element
        .with_animation(
            id,
            Animation::new(motion::PULSE)
                .repeat()
                .with_easing(gpui::pulsating_between(0.45, 1.)),
            |element, delta| element.opacity(delta),
        )
        .into_any_element()
}

/// @name loader
/// @description The global loader: a thin bar with a sweep moving across while work runs in
/// the background. Without motion it is a still bar.
///
/// @example
/// root.when(busy, |this| this.child(loader()))
pub fn loader() -> AnyElement {
    let track = div()
        .debug_selector(|| "loader".to_owned())
        .relative()
        .w_full()
        .h(unit(size::MARKER))
        .overflow_hidden()
        .bg(theme::track());
    if motion::reduced() {
        return track
            .child(div().size_full().bg(theme::bar_soft()))
            .into_any_element();
    }
    track
        .child(
            div()
                .absolute()
                .top_0()
                .h_full()
                .w(relative(SWEEP_WIDTH))
                .bg(theme::bar())
                .with_animation(
                    "loader-sweep",
                    Animation::new(motion::SWEEP)
                        .repeat()
                        .with_easing(motion::ease_in_out),
                    |sweep, delta| sweep.left(relative(delta * (1. + SWEEP_WIDTH) - SWEEP_WIDTH)),
                ),
        )
        .into_any_element()
}

/// @name Loader
/// @description The global loader as a view of its own, so each frame of the sweep redraws the
/// loader alone and the cached views around it stay as they are.
///
/// @example
/// let loader = cx.new(|_| Loader);
pub struct Loader;

impl Render for Loader {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        loader()
    }
}

pub fn percent(share: f32) -> String {
    let value = share * 100.;
    if value > 0. && value < 1. {
        "under 1%".to_owned()
    } else {
        format!("{value:.0}%")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentages_round_and_mark_slivers() {
        assert_eq!(percent(0.), "0%");
        assert_eq!(percent(0.004), "under 1%");
        assert_eq!(percent(0.256), "26%");
        assert_eq!(percent(1.), "100%");
    }

    #[test]
    fn a_disk_scale_uses_round_steps_and_leaves_room_for_the_size() {
        let labels =
            |whole| -> Vec<String> { ticks(whole).into_iter().map(|(_, label)| label).collect() };
        assert_eq!(
            labels(911 << 30),
            ["0", "100", "200", "300", "400", "500", "600", "700", "800"]
        );
        assert_eq!(
            labels(3 << 39),
            ["0", "0.2", "0.4", "0.6", "0.8", "1.0", "1.2"]
        );
        assert_eq!(labels(0), ["0"]);
    }

    #[test]
    fn columns_measure_bytes_or_counts() {
        let bucket = Bucket {
            label: "x".to_owned(),
            bytes: 10,
            count: 2,
        };
        assert_eq!(Measure::Bytes.of(&bucket), 10);
        assert_eq!(Measure::Count.of(&bucket), 2);
    }
}
