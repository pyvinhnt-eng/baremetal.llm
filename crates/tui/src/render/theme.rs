//! Presentation themes for the TUI.
//!
//! A [`Theme`] only carries `0x00RRGGBB` colour roles; switching a theme
//! never touches inference state, conversation data or telemetry.

/// Named built-in themes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ThemeId {
    /// Default: near-black background, muted phosphor-green text, amber
    /// prompts/warnings, red reserved for genuine errors.
    #[default]
    PhosphorGreen,
    AmberTerminal,
    Monochrome,
    Cyberpunk,
}

impl ThemeId {
    pub const ALL: [Self; 4] = [
        Self::PhosphorGreen,
        Self::AmberTerminal,
        Self::Monochrome,
        Self::Cyberpunk,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::PhosphorGreen => "Phosphor Green",
            Self::AmberTerminal => "Amber Terminal",
            Self::Monochrome => "Monochrome",
            Self::Cyberpunk => "Cyberpunk",
        }
    }

    /// Next theme in [`ThemeId::ALL`], wrapping around.
    pub const fn next(self) -> Self {
        match self {
            Self::PhosphorGreen => Self::AmberTerminal,
            Self::AmberTerminal => Self::Monochrome,
            Self::Monochrome => Self::Cyberpunk,
            Self::Cyberpunk => Self::PhosphorGreen,
        }
    }

    /// Previous theme in [`ThemeId::ALL`], wrapping around.
    pub const fn prev(self) -> Self {
        match self {
            Self::PhosphorGreen => Self::Cyberpunk,
            Self::AmberTerminal => Self::PhosphorGreen,
            Self::Monochrome => Self::AmberTerminal,
            Self::Cyberpunk => Self::Monochrome,
        }
    }
}

/// Colour roles used by the renderer, widgets and screens.
///
/// `foreground` and `dim` are compatibility aliases for `text` and `text_dim`
/// kept so existing app/screen code keeps compiling while Agent A threads the
/// active theme through in wave 2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Theme {
    pub id: ThemeId,
    /// Screen background (near-black).
    pub background: u32,
    /// Raised panels, tiles, button faces.
    pub surface: u32,
    /// Thin borders and dividers.
    pub border: u32,
    /// Primary text.
    pub text: u32,
    /// Secondary metadata / labels.
    pub text_dim: u32,
    /// Highlighted values, selection and active controls.
    pub accent: u32,
    /// User prompts (amber in colour themes).
    pub user_prompt: u32,
    /// Warnings and pacing / thermal notices (amber in colour themes).
    pub warning: u32,
    /// Genuine errors only (red in colour themes).
    pub error: u32,
    /// Sparkline / plot line.
    pub graph_line: u32,
    /// Sparkline / plot fill.
    pub graph_fill: u32,
    /// Pressed control fill.
    pub pressed: u32,
    /// Compatibility alias for [`Theme::text`].
    pub foreground: u32,
    /// Compatibility alias for [`Theme::text_dim`].
    pub dim: u32,
}

/// The colour halfway between two.
const fn midway(a: u32, b: u32) -> u32 {
    ((a & 0xFEFEFE) >> 1) + ((b & 0xFEFEFE) >> 1)
}

impl Theme {
    /// Background of the user's messages in the chat.
    pub const fn user_band(&self) -> u32 {
        midway(self.surface, self.pressed)
    }

    /// Background of the model's replies.
    pub const fn reply_band(&self) -> u32 {
        self.surface
    }

    /// Phosphor Green: the default theme.
    pub const PHOSPHOR_GREEN: Self = Self {
        id: ThemeId::PhosphorGreen,
        background: 0x050805,
        surface: 0x0C120C,
        border: 0x2A4A2A,
        text: 0x9FD89F,
        text_dim: 0x5F7F5F,
        accent: 0x7FE6A0,
        user_prompt: 0xE0C060,
        warning: 0xE0B040,
        error: 0xE05A5A,
        graph_line: 0x6FD08A,
        graph_fill: 0x173020,
        pressed: 0x1E3320,
        foreground: 0x9FD89F,
        dim: 0x5F7F5F,
    };

    pub const AMBER_TERMINAL: Self = Self {
        id: ThemeId::AmberTerminal,
        background: 0x0A0803,
        surface: 0x171205,
        border: 0x4A3A12,
        text: 0xFFB84D,
        text_dim: 0x9A7A3A,
        accent: 0xFFD27A,
        user_prompt: 0xFFC857,
        warning: 0xFFB000,
        error: 0xFF5A4A,
        graph_line: 0xFFB84D,
        graph_fill: 0x3A2A0A,
        pressed: 0x2E2408,
        foreground: 0xFFB84D,
        dim: 0x9A7A3A,
    };

    /// Monochrome keeps all roles in grayscale; `error` is the brightest
    /// foreground and is still only used for genuine errors.
    pub const MONOCHROME: Self = Self {
        id: ThemeId::Monochrome,
        background: 0x000000,
        surface: 0x101010,
        border: 0x3A3A3A,
        text: 0xE0E0E0,
        text_dim: 0x808080,
        accent: 0xFFFFFF,
        user_prompt: 0xD0D0D0,
        warning: 0xB0B0B0,
        error: 0xFFFFFF,
        graph_line: 0xD0D0D0,
        graph_fill: 0x303030,
        pressed: 0x282828,
        foreground: 0xE0E0E0,
        dim: 0x808080,
    };

    pub const CYBERPUNK: Self = Self {
        id: ThemeId::Cyberpunk,
        background: 0x0A0014,
        surface: 0x160A24,
        border: 0x4A2A6A,
        text: 0xD8F8FF,
        text_dim: 0x8A7AA8,
        accent: 0xFF2BD6,
        user_prompt: 0xFFC857,
        warning: 0xFFB000,
        error: 0xFF3B5C,
        graph_line: 0x00F0FF,
        graph_fill: 0x08304A,
        pressed: 0x3A1040,
        foreground: 0xD8F8FF,
        dim: 0x8A7AA8,
    };

    /// Compatibility alias used by app.rs/screens until wave 2 threads the
    /// active theme. Equal to `Theme::get(ThemeId::PhosphorGreen)`.
    pub const DEFAULT: Self = Self::PHOSPHOR_GREEN;

    /// Resolves a theme id to its colour table.
    pub const fn get(id: ThemeId) -> Self {
        match id {
            ThemeId::PhosphorGreen => Self::PHOSPHOR_GREEN,
            ThemeId::AmberTerminal => Self::AMBER_TERMINAL,
            ThemeId::Monochrome => Self::MONOCHROME,
            ThemeId::Cyberpunk => Self::CYBERPUNK,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_alias_matches_phosphor_green() {
        assert_eq!(ThemeId::default(), ThemeId::PhosphorGreen);
        assert_eq!(Theme::DEFAULT, Theme::get(ThemeId::PhosphorGreen));
        assert_eq!(Theme::DEFAULT.foreground, Theme::DEFAULT.text);
        assert_eq!(Theme::DEFAULT.dim, Theme::DEFAULT.text_dim);
    }

    #[test]
    fn switching_themes_changes_presentation_only() {
        let mut seen = alloc::vec::Vec::new();
        for id in ThemeId::ALL {
            let t = Theme::get(id);
            assert_eq!(t.id, id);
            assert_eq!(t.foreground, t.text);
            assert_eq!(t.dim, t.text_dim);
            assert!(!seen.contains(&(t.background, t.text, t.accent)));
            seen.push((t.background, t.text, t.accent));
            // Cycling wraps in both directions.
            assert_eq!(id.next().prev(), id);
            assert_eq!(id.prev().next(), id);
        }
        assert_eq!(ThemeId::ALL.len(), 4);
    }

    #[test]
    fn colour_themes_reserve_red_for_errors_and_amber_for_prompt_warning() {
        for id in [
            ThemeId::PhosphorGreen,
            ThemeId::AmberTerminal,
            ThemeId::Cyberpunk,
        ] {
            let t = Theme::get(id);
            let r = (t.error >> 16) & 0xFF;
            let g = (t.error >> 8) & 0xFF;
            let b = t.error & 0xFF;
            assert!(r > g && r > b, "{id:?} error should be red");
            for c in [t.user_prompt, t.warning] {
                let r = (c >> 16) & 0xFF;
                let g = (c >> 8) & 0xFF;
                let b = c & 0xFF;
                assert!(r > b && g > b, "{id:?} prompt/warning should be amber");
            }
        }
        let m = Theme::get(ThemeId::Monochrome);
        assert_eq!((m.text >> 16) & 0xFF, m.text & 0xFF);
    }
}
