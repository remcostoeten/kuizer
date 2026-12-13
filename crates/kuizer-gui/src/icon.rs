use std::borrow::Cow;

use gpui::{AnyElement, AssetSource, Rgba, SharedString, prelude::*, svg};

use crate::mascot;
use crate::theme::{size, unit};

/// A monochrome line icon. Icons take the text color they are given, never a hue of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Overview,
    DiskUsage,
    Artifacts,
    Caches,
    Toolchains,
    Docker,
    Repos,
    AppCaches,
    Trash,
    System,
    LargeFiles,
    Duplicates,
    History,
    Issues,
    Sidebar,
    Search,
    Folder,
    Settings,
    Check,
    SidebarOpen,
    Play,
    Rescan,
    Arrow,
    ArrowDown,
    Close,
    Lock,
    Minus,
    Help,
}

impl Icon {
    pub const ALL: [Icon; 28] = [
        Self::Overview,
        Self::DiskUsage,
        Self::Artifacts,
        Self::Caches,
        Self::Toolchains,
        Self::Docker,
        Self::Repos,
        Self::AppCaches,
        Self::Trash,
        Self::System,
        Self::LargeFiles,
        Self::Duplicates,
        Self::History,
        Self::Issues,
        Self::Sidebar,
        Self::Search,
        Self::Folder,
        Self::Settings,
        Self::Check,
        Self::SidebarOpen,
        Self::Play,
        Self::Rescan,
        Self::Arrow,
        Self::ArrowDown,
        Self::Close,
        Self::Lock,
        Self::Minus,
        Self::Help,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Overview => "overview",
            Self::DiskUsage => "disk-usage",
            Self::Artifacts => "artifacts",
            Self::Caches => "caches",
            Self::Toolchains => "toolchains",
            Self::Docker => "docker",
            Self::Repos => "repos",
            Self::AppCaches => "app-caches",
            Self::Trash => "trash",
            Self::System => "system",
            Self::LargeFiles => "large-files",
            Self::Duplicates => "duplicates",
            Self::History => "history",
            Self::Issues => "issues",
            Self::Sidebar => "sidebar",
            Self::Search => "search",
            Self::Folder => "folder",
            Self::Settings => "settings",
            Self::Check => "check",
            Self::SidebarOpen => "sidebar-open",
            Self::Play => "play",
            Self::Rescan => "rescan",
            Self::Arrow => "arrow",
            Self::ArrowDown => "arrow-down",
            Self::Close => "close",
            Self::Lock => "lock",
            Self::Minus => "minus",
            Self::Help => "help",
        }
    }

    fn fragment(self) -> &'static str {
        match self {
            Self::Overview => {
                r#"<rect width="7" height="9" x="3" y="3" rx="1"/><rect width="7" height="5" x="14" y="3" rx="1"/><rect width="7" height="9" x="14" y="12" rx="1"/><rect width="7" height="5" x="3" y="16" rx="1"/>"#
            }
            Self::DiskUsage => {
                r#"<path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/>"#
            }
            Self::Artifacts => {
                r#"<path d="m18 16 4-4-4-4"/><path d="m6 8-4 4 4 4"/><path d="m14.5 4-5 16"/>"#
            }
            Self::Caches => r#"<path d="M12 19h8"/><path d="m4 17 6-6-6-6"/>"#,
            Self::Toolchains => {
                r#"<path d="M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.106-3.105c.32-.322.863-.22.983.218a6 6 0 0 1-8.259 7.057l-7.91 7.91a1 1 0 0 1-2.999-3l7.91-7.91a6 6 0 0 1 7.057-8.259c.438.12.54.662.219.984z"/>"#
            }
            Self::Docker => {
                r#"<path d="M2.97 12.92A2 2 0 0 0 2 14.63v3.24a2 2 0 0 0 .97 1.71l3 1.8a2 2 0 0 0 2.06 0L12 19v-5.5l-5-3-4.03 2.42Z"/><path d="m7 16.5-4.74-2.85"/><path d="m7 16.5 5-3"/><path d="M7 16.5v5.17"/><path d="M12 13.5V19l3.97 2.38a2 2 0 0 0 2.06 0l3-1.8a2 2 0 0 0 .97-1.71v-3.24a2 2 0 0 0-.97-1.71L17 10.5l-5 3Z"/><path d="m17 16.5-5-3"/><path d="m17 16.5 4.74-2.85"/><path d="M17 16.5v5.17"/><path d="M7.97 4.42A2 2 0 0 0 7 6.13v4.37l5 3 5-3V6.13a2 2 0 0 0-.97-1.71l-3-1.8a2 2 0 0 0-2.06 0l-3 1.8Z"/><path d="M12 8 7.26 5.15"/><path d="m12 8 4.74-2.85"/><path d="M12 13.5V8"/>"#
            }
            Self::Repos => {
                r#"<line x1="6" x2="6" y1="3" y2="15"/><circle cx="18" cy="6" r="3"/><circle cx="6" cy="18" r="3"/><path d="M18 9a9 9 0 0 1-9 9"/>"#
            }
            Self::AppCaches => {
                r#"<rect width="20" height="5" x="2" y="3" rx="1"/><path d="M4 8v11a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8"/><path d="M10 12h4"/>"#
            }
            Self::Trash => {
                r#"<path d="M10 11v6"/><path d="M14 11v6"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/><path d="M3 6h18"/><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>"#
            }
            Self::System => {
                r#"<line x1="22" x2="2" y1="12" y2="12"/><path d="M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z"/><line x1="6" x2="6.01" y1="16" y2="16"/><line x1="10" x2="10.01" y1="16" y2="16"/>"#
            }
            Self::LargeFiles => {
                r#"<path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/>"#
            }
            Self::Duplicates => {
                r#"<rect width="14" height="14" x="8" y="8" rx="2" ry="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/>"#
            }
            Self::History => r#"<path d="M12 6v6h4"/><circle cx="12" cy="12" r="10"/>"#,
            Self::Issues => {
                r#"<path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z"/><path d="M12 8v4"/><path d="M12 16h.01"/>"#
            }
            Self::Sidebar => {
                r#"<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M9 3v18"/><path d="m16 15-3-3 3-3"/>"#
            }
            Self::Search => r#"<path d="m21 21-4.34-4.34"/><circle cx="11" cy="11" r="8"/>"#,
            Self::Folder => {
                r#"<path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/>"#
            }
            Self::Settings => {
                r#"<path d="M14 17H5"/><path d="M19 7h-9"/><circle cx="17" cy="17" r="3"/><circle cx="7" cy="7" r="3"/>"#
            }
            Self::Check => r#"<path d="M20 6 9 17l-5-5"/>"#,
            Self::SidebarOpen => {
                r#"<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M9 3v18"/><path d="m14 9 3 3-3 3"/>"#
            }
            Self::Play => {
                r#"<path d="M5 5a2 2 0 0 1 3.008-1.728l11.997 6.998a2 2 0 0 1 .003 3.458l-12 7A2 2 0 0 1 5 19z"/>"#
            }
            Self::Rescan => {
                r#"<path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/>"#
            }
            Self::Arrow => r#"<path d="M5 12h14"/><path d="m12 5 7 7-7 7"/>"#,
            Self::ArrowDown => r#"<path d="M12 5v14"/><path d="m19 12-7 7-7-7"/>"#,
            Self::Close => r#"<path d="M18 6 6 18"/><path d="m6 6 12 12"/>"#,
            Self::Lock => {
                r#"<rect width="18" height="11" x="3" y="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/>"#
            }
            Self::Minus => r#"<path d="M5 12h14"/>"#,
            Self::Help => {
                r#"<circle cx="12" cy="12" r="10"/><path d="M9.09 9a3 3 0 0 1 5.83 1c0 2-3 3-3 3"/><path d="M12 17h.01"/>"#
            }
        }
    }

    fn path(self) -> SharedString {
        format!("icons/{}.svg", self.name()).into()
    }
}

/// @name view
/// @description Draws an icon at the standard icon size in the given color.
///
/// @example
/// icon::view(Icon::History, theme::muted())
pub fn view(icon: Icon, color: Rgba) -> AnyElement {
    sized(icon, color, size::ICON)
}

/// @name sized
/// @description Draws an icon like `view`, at `extent` instead of the standard icon size, for a
/// glyph inside a checkbox or a small button.
///
/// @example
/// icon::sized(Icon::Check, theme::on_accent(), size::GLYPH)
pub fn sized(icon: Icon, color: Rgba, extent: f32) -> AnyElement {
    svg()
        .path(icon.path())
        .text_color(color)
        .flex_none()
        .size(unit(extent))
        .into_any_element()
}

fn source(fragment: &str) -> Vec<u8> {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">{fragment}</svg>"#
    )
    .into_bytes()
}

fn icon_source(path: &str) -> Option<Vec<u8>> {
    let name = path.strip_prefix("icons/")?.strip_suffix(".svg")?;
    let icon = Icon::ALL.into_iter().find(|icon| icon.name() == name)?;
    Some(source(icon.fragment()))
}

/// The icons and the mascot, built into the binary and served to GPUI's `svg()` and `img()`.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok(icon_source(path)
            .map(Cow::Owned)
            .or_else(|| mascot::source(path)))
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(Icon::ALL
            .into_iter()
            .map(Icon::path)
            .filter(|candidate| candidate.starts_with(path))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_is_served_as_an_svg() {
        for icon in Icon::ALL {
            let bytes = Assets.load(&icon.path()).expect("loads").expect("exists");
            assert!(bytes.starts_with(b"<svg"), "{icon:?}");
        }
        assert!(Assets.load("icons/missing.svg").expect("loads").is_none());
        assert_eq!(Assets.list("icons/").expect("lists").len(), Icon::ALL.len());
    }
}
