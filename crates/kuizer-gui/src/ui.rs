use std::sync::Arc;

use gpui::{
    Animation, AnimationExt, AnyElement, Div, ElementId, FontFeatures, FontWeight, ParentElement,
    PathBuilder, Rgba, SharedString, Stateful, Styled, canvas, div, point, prelude::*, relative,
};

use crate::glossary::Term;
use crate::icon::{self, Icon};
use crate::motion;
use crate::theme::{self, font, size, space, unit};
use crate::tooltip::{self, Tip};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

pub fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    kind: ButtonKind,
    enabled: bool,
) -> Stateful<Div> {
    button_base(id, kind, enabled).child(label.into())
}

/// A button with an icon in front of its label.
pub fn icon_button(
    id: impl Into<ElementId>,
    icon: Icon,
    label: impl Into<SharedString>,
    kind: ButtonKind,
    enabled: bool,
) -> Stateful<Div> {
    button_base(id, kind, enabled)
        .child(icon::sized(icon, kind.ink(), size::GLYPH + space::XXS))
        .child(label.into())
}

impl ButtonKind {
    fn ink(self) -> Rgba {
        match self {
            Self::Primary => theme::focus(),
            Self::Secondary => theme::text(),
            Self::Ghost => theme::muted(),
            Self::Danger => theme::danger(),
        }
    }
}

fn button_base(id: impl Into<ElementId>, kind: ButtonKind, enabled: bool) -> Stateful<Div> {
    let (background, border, hover, pressed) = match kind {
        ButtonKind::Primary => (
            theme::selected(),
            theme::action_border(),
            theme::selected_hover(),
            theme::selected_pressed(),
        ),
        ButtonKind::Secondary => (
            theme::control(),
            theme::border(),
            theme::hover(),
            theme::pressed(),
        ),
        ButtonKind::Ghost => (
            theme::transparent(),
            theme::transparent(),
            theme::control(),
            theme::hover(),
        ),
        ButtonKind::Danger => (
            theme::danger_soft(),
            theme::danger_border(),
            theme::danger_hover(),
            theme::danger_pressed(),
        ),
    };
    let base = div()
        .id(id)
        .flex()
        .items_center()
        .gap(unit(space::S))
        .h(unit(size::CONTROL))
        .px(unit(if kind == ButtonKind::Ghost {
            space::S
        } else {
            space::INSET
        }))
        .rounded(theme::radius_button())
        .border_1()
        .border_color(border)
        .font_family(theme::FONT)
        .text_size(unit(font::SMALL))
        .font_weight(FontWeight::MEDIUM)
        .bg(background)
        .text_color(kind.ink());
    if enabled {
        base.cursor_pointer()
            .hover(move |style| {
                let style = style.bg(hover);
                if kind == ButtonKind::Ghost {
                    style.text_color(theme::text())
                } else {
                    style
                }
            })
            .active(move |style| style.bg(pressed))
    } else {
        base.opacity(theme::DISABLED)
    }
}

pub fn checkbox(checked: bool) -> Div {
    check_mark(if checked { 1.0 } else { 0.0 })
}

/// A checkbox part way between clear at 0 and checked at 1, for the moment it is toggled.
pub fn check_mark(weight: f32) -> Div {
    let faded = |color: Rgba| Rgba {
        a: color.a * weight,
        ..color
    };
    check_box(theme::mix(theme::bar(), theme::faint(), weight)).when(weight > 0.0, |this| {
        this.bg(faded(theme::bar())).child(icon::sized(
            Icon::Check,
            faded(theme::on_accent()),
            size::GLYPH,
        ))
    })
}

/// The checkbox of a row that is being deleted: a danger outline around a dash.
pub fn deleting_mark() -> Div {
    check_box(theme::danger()).child(
        div()
            .w(unit(size::DOT))
            .h(unit(size::MARKER))
            .rounded(theme::radius_dot())
            .bg(theme::danger()),
    )
}

fn check_box(edge: Rgba) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .size(unit(size::CHECK))
        .flex_none()
        .rounded(theme::radius_checkbox())
        .border_1()
        .border_color(edge)
}

pub fn switch(on: bool) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .when(on, |this| this.justify_end())
        .w(unit(size::SWITCH))
        .h(unit(size::SWITCH_HEIGHT))
        .p(unit(space::XXS))
        .rounded(theme::radius_control())
        .border_1()
        .border_color(if on { theme::bar() } else { theme::border() })
        .bg(if on {
            theme::selected()
        } else {
            theme::control()
        })
        .child(
            div()
                .size(unit(
                    size::SWITCH_HEIGHT - 2. * space::XXS - 2. * size::HAIR,
                ))
                .rounded(theme::radius_checkbox())
                .bg(if on { theme::bar() } else { theme::faint() }),
        )
}

pub fn card(title: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .gap(unit(space::L))
        .px(unit(space::XL))
        .pt(unit(space::L))
        .pb(unit(space::XL))
        .rounded(theme::radius_panel())
        .bg(theme::panel())
        .border_1()
        .border_color(theme::border())
        .child(self::title(title))
}

/// The title of a panel or a dialog, in the light serif.
pub fn title(text: impl Into<SharedString>) -> Div {
    theme::display(div())
        .text_size(unit(font::TITLE))
        .text_color(theme::text())
        .child(text.into())
}

/// @name section_header
/// @description The title of an unframed part of a page with a small note at the right end.
///
/// @example
/// ui::section_header("Largest folders", ui::note("3 FOLDERS"))
pub fn section_header(title: impl Into<SharedString>, end: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .gap(unit(space::M))
        .pt(unit(space::L))
        .pb(unit(space::L))
        .child(self::title(title))
        .child(end)
}

/// A count or total next to a title, in the smallest monospace type.
pub fn note(text: impl Into<SharedString>) -> Div {
    theme::mono(div())
        .flex_none()
        .text_size(unit(font::TINY))
        .text_color(theme::faint())
        .child(text.into())
}

/// A note that holds a folder path and is cut short when there is no room for it.
pub fn caption_path(text: impl Into<SharedString>) -> Div {
    theme::mono(div())
        .flex_initial()
        .min_w_0()
        .truncate()
        .text_size(unit(font::CAPTION))
        .text_color(theme::faint())
        .child(text.into())
}

/// @name frame
/// @description A panel inside a second hairline border with a cross on each corner.
///
/// @example
/// ui::frame(div().child(rows))
pub fn frame(content: Div) -> Div {
    const REACH: f32 = 7.;
    let cross = || {
        theme::mono(div())
            .absolute()
            .text_size(unit(font::BODY))
            .line_height(unit(font::BODY))
            .text_color(theme::faint())
            .child("+")
    };
    div()
        .relative()
        .flex()
        .flex_col()
        .min_w_0()
        .p(unit(space::XS - size::HAIR))
        .rounded(theme::radius_dialog())
        .border_1()
        .border_color(theme::border())
        .child(
            content
                .flex()
                .flex_col()
                .flex_1()
                .rounded(theme::radius_tag())
                .border_1()
                .border_color(theme::border())
                .bg(theme::panel()),
        )
        .child(cross().top(unit(-REACH)).left(unit(-REACH / 2.)))
        .child(cross().top(unit(-REACH)).right(unit(-REACH / 2.)))
        .child(cross().bottom(unit(-REACH)).left(unit(-REACH / 2.)))
        .child(cross().bottom(unit(-REACH)).right(unit(-REACH / 2.)))
}

/// @name hatch
/// @description A hatched band that separates two parts of a page, with its number and name at
/// the right end.
///
/// @example
/// ui::hatch("01 / RECLAIM")
pub fn hatch(label: impl Into<SharedString>) -> Div {
    let lines = canvas(
        |_, _, _| {},
        |area, (), window, _| {
            let rem = window.rem_size();
            let step = unit(size::HATCH_STEP).to_pixels(rem);
            let mut path = PathBuilder::stroke(unit(size::HAIR / 2.).to_pixels(rem));
            let mut x = area.left() - area.size.height;
            while x < area.right() {
                path.move_to(point(x, area.bottom()));
                path.line_to(point(x + area.size.height, area.top()));
                x += step;
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, theme::border());
            }
        },
    )
    .absolute()
    .size_full();
    div()
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_end()
        .h(unit(size::HATCH))
        .pr(unit(space::XL))
        .overflow_hidden()
        .border_t_1()
        .border_b_1()
        .border_color(theme::border())
        .child(lines)
        .child(
            note(label)
                .relative()
                .px(unit(space::M))
                .bg(theme::background()),
        )
}

pub fn heading(title: impl Into<SharedString>) -> Div {
    theme::label(div())
        .text_color(theme::faint())
        .child(title.into().to_uppercase())
}

/// @name caption
/// @description A small upper case label in the monospace typeface, as group names, column
/// headings and figure captions are set.
///
/// @example
/// ui::caption("Reclaimable")
pub fn caption(text: impl Into<SharedString>) -> Div {
    theme::label(div())
        .text_color(theme::faint())
        .child(text.into().to_uppercase())
}

pub fn stat(
    label: impl Into<SharedString>,
    value: impl Into<SharedString>,
    sub: impl Into<SharedString>,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(unit(space::XXS))
        .flex_1()
        .min_w(unit(size::STAT))
        .pl(unit(space::XL))
        .py(unit(space::XS))
        .border_l_1()
        .border_color(theme::border_strong())
        .child(
            div()
                .text_size(unit(font::SMALL))
                .text_color(theme::muted())
                .child(label.into()),
        )
        .child(tabular(
            theme::display(div())
                .text_size(unit(font::FIGURE))
                .child(value.into()),
        ))
        .child(
            div()
                .truncate()
                .text_size(unit(font::SMALL))
                .text_color(theme::faint())
                .child(sub.into()),
        )
}

/// A name, a thin bar filled to `fraction` and a value on one line, with a rule under it.
pub fn bar_row(
    label: impl Into<SharedString>,
    value: impl Into<SharedString>,
    fraction: f32,
    fill: Rgba,
) -> Div {
    div()
        .group("bar-row")
        .flex()
        .flex_none()
        .items_center()
        .gap(unit(space::L))
        .h(unit(size::SPACE_ROW))
        .border_b_1()
        .border_color(theme::border())
        .text_size(unit(font::SMALL))
        .text_color(theme::muted())
        .hover(|style| style.text_color(theme::text()))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .max_w(unit(size::LABEL))
                .truncate()
                .child(label.into()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h(unit(size::TRACK))
                .bg(theme::track())
                .child(
                    div()
                        .h_full()
                        .w(relative(fraction))
                        .min_w(unit(size::SLIVER))
                        .bg(fill)
                        .group_hover("bar-row", |style| style.bg(theme::bar())),
                ),
        )
        .child(figure(value).min_w(unit(size::FIGURE)))
}

pub fn empty(text: impl Into<SharedString>) -> Div {
    div()
        .p(unit(space::GUTTER))
        .text_color(theme::faint())
        .child(text.into())
}

/// @name rise
/// @description Lets a bar over the bottom of the content rise in when it opens and sink away
/// when it closes, over one motion step. With `appearance.motion` off it stands still.
///
/// @example
/// let bar = rise("toast-rise", open, panel);
pub fn rise(id: &'static str, open: bool, bar: impl Styled + IntoElement + 'static) -> AnyElement {
    if motion::reduced() {
        return bar.into_any_element();
    }
    bar.with_animation(
        (id, usize::from(open)),
        Animation::new(motion::STEP).with_easing(motion::ease_out),
        move |bar, progress| {
            let shown = if open { progress } else { 1.0 - progress };
            bar.opacity(shown)
                .relative()
                .top(unit(space::M * (1.0 - shown)))
        },
    )
    .into_any_element()
}

/// @name appear
/// @description Fades `element` in over one motion step the first time it is drawn under `id`,
/// and shows it at once when `appearance.motion` is off.
///
/// @example
/// let state = appear("scan-failed", div().child("The scan failed"));
pub fn appear(
    id: impl Into<ElementId>,
    element: impl Styled + IntoElement + 'static,
) -> AnyElement {
    if motion::reduced() {
        return element.into_any_element();
    }
    element
        .with_animation(
            id,
            Animation::new(motion::STEP).with_easing(motion::ease_out),
            |element, progress| element.opacity(progress),
        )
        .into_any_element()
}

pub fn safety_label(id: impl Into<ElementId>, review: bool) -> Stateful<Div> {
    let (label, tone, term) = if review {
        ("review", Tone::Review, Term::Review)
    } else {
        ("safe", Tone::Safe, Term::Safe)
    };
    tag(id, label, tone).tip(tooltip::term(term))
}

pub fn segment(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .h(unit(size::SEGMENT))
        .px(unit(space::INSET))
        .cursor_pointer()
        .text_size(unit(font::SMALL))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if active {
            theme::text()
        } else {
            theme::muted()
        })
        .bg(if active {
            theme::hover()
        } else {
            theme::background()
        })
        .when(!active, |this| {
            this.hover(|style| style.bg(theme::control()).text_color(theme::text()))
                .active(|style| style.bg(theme::hover()))
        })
        .child(label.into())
}

/// The bordered box around the choices of a segmented control. Its fill shows through the gaps
/// as the rules between the choices.
pub fn segments() -> Div {
    div()
        .flex()
        .flex_none()
        .gap(unit(size::HAIR))
        .rounded(theme::radius_control())
        .border_1()
        .border_color(theme::border())
        .bg(theme::border())
        .overflow_hidden()
}

pub fn option_row(label: impl Into<SharedString>, hint: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .gap(unit(space::XL))
        .min_h(unit(size::INPUT))
        .py(unit(space::row_y()))
        .border_t_1()
        .border_color(theme::border())
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(unit(space::XXS))
                .child(div().child(label.into()))
                .child(
                    div()
                        .text_size(unit(font::SMALL))
                        .text_color(theme::faint())
                        .child(hint.into()),
                ),
        )
}

pub fn kbd(key: impl Into<SharedString>) -> Div {
    kbd_on(key, theme::kbd(), theme::muted())
}

/// A key badge on a filled control, in the colors that read on that fill.
pub fn kbd_on(key: impl Into<SharedString>, fill: Rgba, color: Rgba) -> Div {
    theme::mono(div())
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .min_w(unit(size::KEY))
        .h(unit(size::KEY))
        .px(unit(space::XS))
        .rounded(theme::radius_tag())
        .border_1()
        .border_color(theme::border())
        .bg(fill)
        .text_color(color)
        .text_size(unit(font::TINY))
        .child(key.into())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Safe,
    Review,
    Danger,
}

pub fn tag(id: impl Into<ElementId>, label: impl Into<SharedString>, tone: Tone) -> Stateful<Div> {
    theme::mono(div())
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .h(unit(size::BADGE))
        .px(unit(space::S - size::HAIR))
        .rounded(theme::radius_tag())
        .border_1()
        .border_color(theme::border())
        .bg(theme::kbd())
        .text_size(unit(font::TINY))
        .text_color(match tone {
            Tone::Neutral | Tone::Safe => theme::muted(),
            Tone::Review => theme::review(),
            Tone::Danger => theme::danger(),
        })
        .child(label.into())
}

/// @name tabular
/// @description Gives digits a fixed width, so sizes and counts line up in columns and do not
/// shift while they change.
///
/// @example
/// ui::tabular(div().child(theme::bytes(bytes)))
pub fn tabular<E: Styled>(mut element: E) -> E {
    element
        .text_style()
        .get_or_insert_with(Default::default)
        .font_features = Some(FontFeatures(Arc::new(vec![("tnum".into(), 1)])));
    element
}

/// @name figure
/// @description A size or count in a table or the sidebar: monospace and right aligned.
///
/// @example
/// ui::figure(theme::bytes(bytes))
pub fn figure(value: impl Into<SharedString>) -> Div {
    theme::mono(div())
        .flex_none()
        .text_right()
        .text_size(unit(font::CAPTION))
        .child(value.into())
}

/// @name marker
/// @description The faint tint laid over the row that has the keyboard, on top of its own
/// background so it shows on selected rows too.
///
/// @example
/// row.child(ui::marker())
pub fn marker() -> Div {
    div().absolute().inset_0().bg(theme::cursor())
}

/// @name nav_item
/// @description A row of the sidebar or the settings navigation: icon, label and an optional
/// figure on the right. The open item is a fill, not a stripe.
///
/// @example
/// ui::nav_item("History", active).child(label)
pub fn nav_item(id: impl Into<ElementId>, active: bool) -> Stateful<Div> {
    div()
        .id(id)
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .gap(unit(space::M))
        .h(unit(size::NAV))
        .px(unit(space::M))
        .rounded(theme::radius_control())
        .border_1()
        .border_color(if active {
            theme::selected_border()
        } else {
            theme::transparent()
        })
        .cursor_pointer()
        .text_color(if active {
            theme::focus()
        } else {
            theme::muted()
        })
        .when(active, |this| this.bg(theme::selected()))
        .when(!active, |this| {
            this.hover(|style| style.bg(theme::control()).text_color(theme::text()))
                .active(|style| style.bg(theme::hover()))
        })
}

/// @name toolbar
/// @description The bar at the top of a section with its filters and totals, on the shared
/// gutter.
///
/// @example
/// ui::toolbar().child(ui::segments()).child(div().flex_1()).child(total)
pub fn toolbar() -> Div {
    div()
        .flex()
        .flex_none()
        .flex_wrap()
        .items_center()
        .gap_x(unit(space::L))
        .gap_y(unit(space::XS))
        .min_h(unit(size::toolbar()))
        .px(unit(space::GUTTER))
        .py(unit(space::bar_y()))
        .border_b_1()
        .border_color(theme::border())
        .text_color(theme::muted())
}

/// @name divider
/// @description A one pixel horizontal rule between groups in a menu or the sidebar.
///
/// @example
/// menu.child(ui::divider())
pub fn divider() -> Div {
    div()
        .flex_none()
        .h(unit(size::HAIR))
        .my(unit(space::XS))
        .bg(theme::border())
}
