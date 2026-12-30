use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use gpui::{
    Background, FontFeatures, FontWeight, Hsla, Pixels, Rems, Rgba, Styled, hsla,
    linear_color_stop, linear_gradient, px, rems, rgb, rgba,
};
use kuizer::config::{Accent, Density, Theme};
use kuizer::detect::Category;
use kuizer::units::ByteSize;
pub use kuizer::units::age;

pub const REM: f32 = 16.;

pub fn unit(value: f32) -> Rems {
    rems(value / REM)
}

/// The spacing scale. Every gap, padding and margin in a view is one of these steps.
pub mod space {
    pub const XXS: f32 = 2.;
    pub const XS: f32 = 4.;
    pub const S: f32 = 6.;
    pub const M: f32 = 8.;
    pub const L: f32 = 12.;
    pub const XL: f32 = 16.;
    pub const XXL: f32 = 24.;
    /// The left and right edge shared by toolbars, lists and their footers.
    pub const GUTTER: f32 = 20.;
    /// The left and right edge of the section title and of pages without a table.
    pub const PAGE: f32 = 22.;
    /// The inset of a sidebar item inside the sidebar.
    pub const INSET: f32 = 10.;

    use super::compact;

    /// The vertical padding of rows that grow with their text, such as settings rows.
    pub fn row_y() -> f32 {
        if compact() { M } else { L }
    }

    /// The vertical padding of a toolbar around its controls.
    pub fn bar_y() -> f32 {
        if compact() { M } else { L }
    }
}

/// The type scale.
pub mod font {
    pub const TINY: f32 = 11.;
    pub const CAPTION: f32 = 12.;
    pub const SMALL: f32 = 13.;
    pub const BODY: f32 = 14.;
    pub const TITLE: f32 = 16.;
    pub const HEADING: f32 = 16.;
    pub const FIGURE: f32 = 19.;
    pub const START: f32 = 24.;
    pub const BRAND: f32 = 18.;
}

/// Fixed heights and widths of controls, bars and panels.
pub mod size {
    pub const HAIR: f32 = 1.;
    pub const MARKER: f32 = 2.;
    pub const DOT: f32 = 5.;
    pub const ICON: f32 = 16.;
    pub const CHECK: f32 = 16.;
    pub const GLYPH: f32 = 10.;
    pub const KEY: f32 = 19.;
    pub const BADGE: f32 = 19.;
    pub const CHIP: f32 = 22.;
    pub const SEGMENT: f32 = 30.;
    pub const CONTROL: f32 = 34.;
    pub const INPUT: f32 = 34.;
    pub const STATUS: f32 = 43.;
    pub const BAR: f32 = 54.;
    pub const SIDEBAR: f32 = 256.;
    pub const SIDEBAR_COLLAPSED: f32 = 64.;
    pub const TRACK: f32 = 5.;
    /// The least a bar or a bar segment draws of a nonzero value, so it stays visible.
    pub const SLIVER: f32 = 2.;
    /// The height of the composition strip above a list.
    pub const STRIP: f32 = 6.;
    /// The width of the size bar next to a size in a table row.
    pub const GAUGE: f32 = 96.;
    /// The narrowest the mode tag of the status bar gets, so its width holds between modes.
    pub const MODE: f32 = 56.;
    pub const LEGEND: f32 = 10.;
    pub const CARET: f32 = 14.;
    pub const COLUMNS: f32 = 97.;
    pub const CHART: f32 = 120.;
    pub const MAP: f32 = 200.;
    pub const MASCOT: f32 = 80.;
    pub const STAT: f32 = 140.;
    pub const ACTIONS: f32 = 196.;
    pub const LABEL: f32 = 240.;
    pub const KEYS: f32 = 250.;
    pub const FILTER: f32 = 300.;
    pub const LIST: f32 = 340.;
    pub const MENU: f32 = 225.;
    /// The width of the confirmations that rise over the bottom of the list.
    pub const SUMMARY: f32 = 540.;
    /// The height of the selection bar docked under the list.
    pub const SUMMARY_HEIGHT: f32 = 58.;
    pub const PALETTE: f32 = 520.;
    pub const PAGE: f32 = 778.;
    pub const SHORTCUTS: f32 = 820.;
    pub const SETTINGS_CONTENT: f32 = 650.;
    pub const CARD: f32 = 168.;
    pub const PREVIEW: f32 = 72.;
    pub const SETTINGS_NAV: f32 = 184.;
    pub const SWITCH: f32 = 36.;
    pub const SWITCH_HEIGHT: f32 = 21.;
    /// How far below the titlebar the command palette opens.
    pub const DROP: f32 = 110.;

    /// The height of a sidebar item and of a row in a menu.
    pub const NAV: f32 = 37.;
    /// The height of the bar with the title of a section.
    pub const PAGE_BAR: f32 = 58.;
    /// The height of a named item in the overview.
    pub const WIN: f32 = 41.;
    /// The height of a bar row in the overview.
    pub const SPACE_ROW: f32 = 34.;
    /// The least room a size takes at the end of a bar row.
    pub const FIGURE: f32 = 72.;

    use super::compact;

    /// The height of a one-line row. Every row of a virtualized list takes its height from here
    /// or from `row_tall`, so the list stays uniform.
    pub fn row() -> f32 {
        if compact() { 32. } else { 48. }
    }

    /// The height of a row with a second line of detail.
    pub fn row_tall() -> f32 {
        if compact() { 42. } else { 52. }
    }

    pub fn toolbar() -> f32 {
        if compact() { 44. } else { 52. }
    }
}

/// Widths of fixed table columns.
pub mod col {
    pub const XS: f32 = 56.;
    pub const S: f32 = 72.;
    pub const M: f32 = 96.;
    pub const L: f32 = 112.;
    pub const XL: f32 = 152.;
    pub const XXL: f32 = 176.;
    pub const WIDE: f32 = 240.;
}

pub const DISABLED: f32 = 0.4;

pub const DIM: f32 = 0.8;

static LIGHT: AtomicBool = AtomicBool::new(false);
static ACCENT: AtomicUsize = AtomicUsize::new(0);
static COMPACT: AtomicBool = AtomicBool::new(false);

/// @name set_density
/// @description Applies `appearance.density` from the config. Row heights and the paddings in
/// `size` and `space` that are functions follow it on the next render.
///
/// @example
/// set_density(config.appearance.density);
pub fn set_density(density: Density) {
    COMPACT.store(density == Density::Compact, Ordering::Relaxed);
}

fn compact() -> bool {
    COMPACT.load(Ordering::Relaxed)
}

/// @name configure
/// @description Applies `appearance.theme` and `appearance.accent` from the config. Every color
/// below follows them on the next render.
///
/// @example
/// configure(config.appearance.theme, config.appearance.accent);
pub fn configure(theme: Theme, accent: Accent) {
    LIGHT.store(theme == Theme::Light, Ordering::Relaxed);
    let slot = Accent::ALL
        .iter()
        .position(|known| *known == accent)
        .unwrap_or(0);
    ACCENT.store(slot, Ordering::Relaxed);
}

fn tint_of(accent: Accent) -> (u32, u32) {
    match accent {
        Accent::Neutral => (0x00ed_eded, 0x0017_1717),
        Accent::Orange => (0x00ff_8e41, 0x00ac_4700),
        Accent::Purple => (0x0096_8dfa, 0x006c_35f5),
        Accent::Blue => (0x005a_96ff, 0x0014_63e6),
        Accent::Teal => (0x0022_b8a9, 0x000a_7567),
        Accent::Pink => (0x00f0_66a0, 0x00c8_1e64),
    }
}

fn accent_in(theme: Theme) -> Rgba {
    let accent = Accent::ALL[ACCENT.load(Ordering::Relaxed)];
    let (dark, light_value) = tint_of(accent);
    pick_in(theme, dark, light_value)
}

/// `front` laid over `back` at `weight`, as one solid color.
pub fn mix(front: Rgba, back: Rgba, weight: f32) -> Rgba {
    let blend = |front: f32, back: f32| back + (front - back) * weight;
    Rgba {
        r: blend(front.r, back.r),
        g: blend(front.g, back.g),
        b: blend(front.b, back.b),
        a: 1.,
    }
}

/// @name accent_of
/// @description The bar color of an accent in the active theme, for previewing an accent that
/// is not the active one.
///
/// @example
/// let dot = accent_of(Accent::Teal);
pub fn accent_of(accent: Accent) -> Rgba {
    let (dark, light_value) = tint_of(accent);
    pick(dark, light_value)
}

fn light() -> bool {
    LIGHT.load(Ordering::Relaxed)
}

fn current() -> Theme {
    if light() { Theme::Light } else { Theme::Dark }
}

fn pick_in(theme: Theme, dark: u32, light_value: u32) -> Rgba {
    rgb(if theme == Theme::Light {
        light_value
    } else {
        dark
    })
}

fn pick(dark: u32, light_value: u32) -> Rgba {
    pick_in(current(), dark, light_value)
}

/// The colors of one theme, for drawing a preview of it while another theme is active.
pub struct Swatch {
    pub background: Rgba,
    pub panel: Rgba,
    pub text: Rgba,
    pub muted: Rgba,
    pub accent: Rgba,
}

/// @name swatch
/// @description The main colors of `theme`, independent of the theme that is active.
///
/// @example
/// let preview = swatch(Theme::Light);
pub fn swatch(theme: Theme) -> Swatch {
    Swatch {
        background: background_in(theme),
        panel: panel_in(theme),
        text: text_in(theme),
        muted: muted_in(theme),
        accent: accent_in(theme),
    }
}

fn pick_alpha(dark: u32, light_value: u32) -> Rgba {
    rgba(if light() { light_value } else { dark })
}

fn background_in(theme: Theme) -> Rgba {
    pick_in(theme, 0x000a_0a0a, 0x00ff_ffff)
}

pub fn background() -> Rgba {
    background_in(current())
}

pub fn transparent() -> Rgba {
    rgba(0x0000_0000)
}

pub fn shadow() -> Hsla {
    hsla(0., 0., 0., if light() { 0.14 } else { 0.35 })
}

/// The tight contact shadow under a floating bar, paired with `shadow`.
pub fn shadow_contact() -> Hsla {
    hsla(0., 0., 0., if light() { 0.1 } else { 0.3 })
}

pub fn scrim() -> Rgba {
    pick_alpha(0x0a0a_0aa3, 0xffff_ffb3)
}

fn panel_in(theme: Theme) -> Rgba {
    pick_in(theme, 0x000a_0a0a, 0x00fa_fafa)
}

/// The titlebar, the sidebar, the status bar and the inside of framed panels and fields.
pub fn panel() -> Rgba {
    panel_in(current())
}

/// The fill of a card.
pub fn card() -> Rgba {
    pick(0x000f_0f0f, 0x00ff_ffff)
}

/// Floating panels.
pub fn elevated() -> Rgba {
    pick(0x000f_0f0f, 0x00ff_ffff)
}

/// The selected row, the open section and the bar under the content.
pub fn active() -> Rgba {
    pick(0x0017_1717, 0x00f0_f0f0)
}

/// Text one step softer than `text`, for legends and secondary labels.
pub fn soft() -> Rgba {
    pick(0x00c4_c4c4, 0x003d_3d3d)
}

/// The fill of a button.
pub fn control() -> Rgba {
    pick(0x001c_1c1c, 0x00f0_f0f0)
}

pub fn hover() -> Rgba {
    pick(0x0026_2626, 0x00e0_e0e0)
}

/// The fill under a pointer resting on a list row or a sidebar item, softer than the cursor.
pub fn hover_row() -> Rgba {
    pick(0x0014_1414, 0x00f5_f5f5)
}

/// The fill of a key badge and of a tag.
pub fn kbd() -> Rgba {
    pick(0x001c_1c1c, 0x00f0_f0f0)
}

/// The fill of a selected row, the open section and the main action.
pub fn selected() -> Rgba {
    mix(focus(), background(), 0.06)
}

/// `selected` under a pointer.
pub fn selected_hover() -> Rgba {
    mix(focus(), background(), 0.12)
}

/// The fill of a button while it is pressed.
pub fn pressed() -> Rgba {
    pick(0x0033_3333, 0x00cf_cfcf)
}

/// The border of the main action.
pub fn action_border() -> Rgba {
    mix(focus(), border(), 0.4)
}

/// The color of whatever has the keyboard: the open section, a focused field.
pub fn focus() -> Rgba {
    accent_in(current())
}

/// The tint over the row that has the keyboard.
pub fn cursor() -> Rgba {
    pick_alpha(0xffff_ff14, 0x0000_0012)
}

pub fn border() -> Rgba {
    pick(0x001f_1f1f, 0x00e5_e5e5)
}

/// The rule between two rows of a table, softer than `border`.
pub fn border_row() -> Rgba {
    border()
}

pub fn border_strong() -> Rgba {
    pick(0x0049_4949, 0x00b8_b8b8)
}

fn text_in(theme: Theme) -> Rgba {
    pick_in(theme, 0x00ed_eded, 0x000a_0a0a)
}

pub fn text() -> Rgba {
    text_in(current())
}

fn muted_in(theme: Theme) -> Rgba {
    pick_in(theme, 0x008a_8a8a, 0x0069_6969)
}

pub fn muted() -> Rgba {
    muted_in(current())
}

pub fn faint() -> Rgba {
    pick(0x008a_8a8a, 0x0069_6969)
}

pub fn bar() -> Rgba {
    accent_in(current())
}

/// Text and glyphs drawn on top of the accent color.
pub fn on_accent() -> Rgba {
    pick(0x0011_1010, 0x00ff_ffff)
}

/// The status dot of an item that is safe to remove.
pub fn ok() -> Rgba {
    pick(0x002f_d6b5, 0x000a_7567)
}

pub fn bar_strong() -> Rgba {
    pick(0x0095_9595, 0x0055_5555)
}

pub fn bar_mid() -> Rgba {
    pick(0x0055_5555, 0x0086_8686)
}

pub fn bar_soft() -> Rgba {
    pick(0x0044_4444, 0x00a8_a8a8)
}

pub fn bar_rest() -> Rgba {
    pick(0x0033_3333, 0x00ce_cece)
}

pub fn track() -> Rgba {
    pick(0x001a_1a1a, 0x00ec_ecec)
}

pub fn review() -> Rgba {
    pick(0x00ff_d166, 0x0079_5700)
}

pub fn review_soft() -> Rgba {
    pick_alpha(0xffd1_661f, 0x7957_001a)
}

pub fn danger() -> Rgba {
    pick(0x00ff_8a8a, 0x00c9_2a2f)
}

/// The fill of the button that deletes for good.
pub fn danger_soft() -> Rgba {
    mix(danger(), background(), 0.12)
}

pub fn danger_hover() -> Rgba {
    mix(danger(), background(), 0.2)
}

/// `danger_soft` while it is pressed.
pub fn danger_pressed() -> Rgba {
    mix(danger(), background(), 0.3)
}

/// A folder tile of the space map: set back from the items it holds.
pub fn tile_folder() -> Rgba {
    pick(0x001e_1e1e, 0x00f0_f0f0)
}

/// The "n smaller" tile of the space map.
pub fn tile_rest() -> Rgba {
    pick(0x0017_1717, 0x00f4_f4f4)
}

/// An item tile of the space map. Categories differ by a small step in grey, never by hue.
pub fn tile(category: Category) -> Rgba {
    match category {
        Category::Dependencies => pick(0x002a_2a2a, 0x00d3_d3d3),
        Category::Build => pick(0x0027_2727, 0x00d9_d9d9),
        Category::Cache => pick(0x0024_2424, 0x00df_dfdf),
        Category::Temp => pick(0x0021_2121, 0x00e5_e5e5),
        Category::Logs => pick(0x0020_2020, 0x00e8_e8e8),
        Category::Trash => pick(0x001e_1e1e, 0x00eb_ebeb),
        Category::Files => pick(0x001c_1c1c, 0x00ee_eeee),
    }
}

/// The thin top edge of an item tile, a second neutral cue for its category.
pub fn tile_edge(category: Category) -> Rgba {
    match category {
        Category::Dependencies => pick(0x006e_6e6e, 0x008a_8a8a),
        Category::Build => pick(0x0056_5656, 0x009f_9f9f),
        Category::Cache => pick(0x0044_4444, 0x00b1_b1b1),
        Category::Temp => pick(0x0036_3636, 0x00c2_c2c2),
        Category::Logs => pick(0x0030_3030, 0x00ca_caca),
        Category::Trash => pick(0x002a_2a2a, 0x00d2_d2d2),
        Category::Files => pick(0x0026_2626, 0x00da_dada),
    }
}

pub fn tile_selected() -> Rgba {
    selected_hover()
}

pub fn radius_button() -> Pixels {
    px(8.)
}

pub fn radius_control() -> Pixels {
    px(8.)
}

pub fn radius_panel() -> Pixels {
    px(16.)
}

pub fn radius_dialog() -> Pixels {
    px(14.)
}

/// Key badges, tags and chips.
pub fn radius_tag() -> Pixels {
    px(4.)
}

pub fn radius_checkbox() -> Pixels {
    px(5.)
}

pub fn radius_dot() -> Pixels {
    px(2.)
}

pub fn radius_pill() -> Pixels {
    px(999.)
}

/// The one typeface of the app.
pub const FONT: &str = "Geist";

/// @name label
/// @description Styles a small label the way table headings and group names are set.
///
/// @example
/// theme::label(div()).child("Size")
pub fn label<E: Styled>(element: E) -> E {
    tabular(element.text_size(unit(font::CAPTION)))
}

/// @name display
/// @description Sets an element the way titles and the largest figures are set.
///
/// @example
/// theme::display(div()).text_size(unit(font::HEADING)).child("Overview")
pub fn display<E: Styled>(element: E) -> E {
    tabular(element).font_weight(FontWeight::SEMIBOLD)
}

/// @name tabular
/// @description Gives digits a fixed width, so sizes and counts line up in columns and do not
/// shift while they change.
///
/// @example
/// theme::tabular(div()).child(theme::bytes(bytes))
pub fn tabular<E: Styled>(mut element: E) -> E {
    element
        .text_style()
        .get_or_insert_with(Default::default)
        .font_features = Some(FontFeatures(Arc::new(vec![("tnum".into(), 1)])));
    element
}

/// @name chart
/// @description The color of the chart series at `index`, repeating after the last one.
///
/// @example
/// let fill = theme::chart(0);
pub fn chart(index: usize) -> Rgba {
    const SERIES: [u32; 7] = [
        0x009b_5cf6,
        0x00e6_2ee6,
        0x00ff_8a3d,
        0x002f_d6b5,
        0x00ff_5c8a,
        0x00f5_b8ff,
        0x00ff_d166,
    ];
    rgb(SERIES[index % SERIES.len()])
}

/// @name mark
/// @description The gradient of the small square in front of a card title, repeating after the
/// last one.
///
/// @example
/// let fill = theme::mark(1);
pub fn mark(index: usize) -> Background {
    const MARKS: [(f32, u32, u32); 5] = [
        (135., 0x007d_f0c0, 0x00f0_a0d8),
        (160., 0x00e6_2ee6, 0x00ff_b02e),
        (135., 0x00ff_8a3d, 0x008b_2fc9),
        (180., 0x00ff_2d55, 0x00ff_6ad5),
        (135., 0x00f5_b8ff, 0x002f_d6b5),
    ];
    let (angle, from, to) = MARKS[index % MARKS.len()];
    linear_gradient(
        angle,
        linear_color_stop(rgb(from), 0.),
        linear_color_stop(rgb(to), 1.),
    )
}

pub fn bytes(value: u64) -> String {
    ByteSize(value).to_string()
}

/// @name share
/// @description Returns `part` as a fraction of `whole` between 0 and 1, for bar widths.
///
/// @example
/// assert_eq!(share(1, 4), 0.25);
#[allow(
    clippy::cast_precision_loss,
    reason = "bar widths only need a few significant digits"
)]
pub fn share(part: u64, whole: u64) -> f32 {
    if whole == 0 {
        return 0.0;
    }
    (part as f64 / whole as f64).clamp(0.0, 1.0) as f32
}
