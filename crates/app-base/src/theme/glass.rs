//! Translucent fills. Never apply opacity to a container's children.
use gpui_kit::{
    Background, BoxShadow, Hsla, WindowBackgroundAppearance, linear_color_stop, linear_gradient,
    point, px, white,
};

use super::{Palette, Shade, color};

pub fn active() -> bool {
    super::scheme().is_glass() && super::shade() != Shade::HighContrast
}

/// Percentage of desktop light admitted through the window's base tint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Transparency(u8);

impl Default for Transparency {
    fn default() -> Self {
        Self::OPTIONS[1]
    }
}

impl Transparency {
    pub const OPTIONS: [Self; 5] = [Self(0), Self(35), Self(45), Self(65), Self(80)];

    pub const OPAQUE: Self = Self(0);

    pub fn from_percent(percent: u8) -> Option<Self> {
        Self::OPTIONS.into_iter().find(|choice| choice.0 == percent)
    }

    pub fn percent(self) -> u8 {
        self.0
    }

    fn enabled(self) -> bool {
        self.0 > 0 && active()
    }

    pub fn backdrop(self, blur: bool) -> WindowBackgroundAppearance {
        if !self.enabled() {
            WindowBackgroundAppearance::Opaque
        } else if !blur {
            WindowBackgroundAppearance::Transparent
        } else {
            WindowBackgroundAppearance::Blurred
        }
    }

    pub(super) fn ground(self) -> Background {
        let (start, end) = if super::shade().is_dark() {
            (0x15191a, 0x06090b)
        } else {
            (0xffffff, 0xf0f3f4)
        };
        let alpha = if self.enabled() {
            1. - f32::from(self.0) / 100.
        } else {
            1.
        };
        gradient(145., color(start).opacity(alpha), color(end).opacity(alpha))
    }
}

#[cfg(windows)]
pub fn transparency_enabled() -> bool {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    use windows::core::w;

    if !crate::notify::platform::direct_composition_enabled() {
        return false;
    }
    let mut enabled = 0u32;
    let mut size = std::mem::size_of_val(&enabled) as u32;
    // A missing preference is the Windows default (effects on).
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("EnableTransparency"),
            RRF_RT_REG_DWORD,
            None,
            Some(std::ptr::from_mut(&mut enabled).cast()),
            Some(&mut size),
        )
    };
    result == windows::Win32::Foundation::ERROR_FILE_NOT_FOUND || (result.is_ok() && enabled != 0)
}

#[cfg(not(windows))]
pub fn transparency_enabled() -> bool {
    false
}

fn gradient(angle: f32, from: Hsla, to: Hsla) -> Background {
    linear_gradient(
        angle,
        linear_color_stop(from, 0.),
        linear_color_stop(to, 1.),
    )
}

pub fn window_tint() -> Background {
    if active() {
        // The root already painted the tint. Keep it continuous across panes.
        gpui_kit::transparent_black().into()
    } else {
        super::background().into()
    }
}

/// Short stops keep the center of the conversation clear of the corner highlights.
pub fn reflections() -> [Background; 2] {
    [32., 217.].map(|angle| {
        linear_gradient(
            angle,
            linear_color_stop(white().opacity(0.055), 0.),
            linear_color_stop(white().opacity(0.), 0.33),
        )
    })
}

pub fn title_bar() -> Hsla {
    if active() {
        veil().opacity(0.09)
    } else {
        super::background()
    }
}

fn veil() -> Hsla {
    if super::shade().is_dark() {
        color(0x05090b)
    } else {
        white()
    }
}

pub fn panel() -> Background {
    if active() {
        gradient(150., veil().opacity(0.055), veil().opacity(0.115))
    } else {
        super::surface().into()
    }
}

pub fn field() -> Background {
    if active() {
        gradient(130., veil().opacity(0.26), veil().opacity(0.15))
    } else {
        super::surface_raised().into()
    }
}

pub fn selected() -> Background {
    if active() {
        gradient(
            117.,
            super::text().opacity(0.21),
            super::text().opacity(0.11),
        )
    } else {
        super::surface_raised().into()
    }
}

pub fn card() -> Background {
    if active() {
        gradient(125., veil().opacity(0.32), veil().opacity(0.23))
    } else {
        super::row_hover().into()
    }
}

pub fn bubble(own: bool) -> Background {
    let base = if own {
        super::bubble_own()
    } else {
        super::bubble_other()
    };
    if !active() {
        return base.into();
    }
    if own {
        gradient(120., base.opacity(0.43), base.opacity(0.28))
    } else {
        gradient(145., veil().opacity(0.32), veil().opacity(0.21))
    }
}

pub fn dialog() -> Background {
    let fill = super::popup();
    // Dialogs cover readable text, so keep them denser than the window.
    if active() {
        gradient(148., fill.opacity(0.91), super::surface().opacity(0.88))
    } else {
        fill.into()
    }
}

pub fn preview(palette: &Palette) -> Background {
    if palette.shade == Shade::HighContrast {
        color(palette.background).into()
    } else {
        gradient(135., color(0x879791), color(0x39464d))
    }
}

/// Reflected light catches the upper edge, while a soft shadow lifts the pane.
pub fn rim() -> Vec<BoxShadow> {
    if !active() {
        return Vec::new();
    }
    vec![
        BoxShadow {
            color: white().opacity(if super::shade().is_dark() { 0.34 } else { 0.9 }),
            offset: point(px(0.35), px(0.8)),
            blur_radius: px(0.7),
            spread_radius: px(0.32),
            inset: true,
        },
        BoxShadow {
            color: color(0x000000).opacity(0.065),
            offset: point(px(0.), px(3.)),
            blur_radius: px(8.),
            spread_radius: px(0.),
            inset: false,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{set_thread_scheme, set_thread_shade};

    #[test]
    fn only_glass_has_translucent_chrome_and_text_stays_solid() {
        for scheme in super::super::SCHEMES {
            set_thread_scheme(Some(scheme.id));
            for shade in Shade::ALL {
                set_thread_shade(Some(shade));
                let glass = scheme.is_glass() && shade != Shade::HighContrast;
                assert_eq!(active(), glass);
                assert_eq!(title_bar().a < 1., glass);
                assert_eq!(rim().is_empty(), !glass);
                for fill in [
                    panel(),
                    field(),
                    card(),
                    selected(),
                    bubble(true),
                    bubble(false),
                    dialog(),
                ] {
                    if glass {
                        assert!(fill.as_solid().is_none());
                    } else {
                        assert_eq!(fill.as_solid().unwrap().a, 1.);
                    }
                }
                assert_eq!(super::super::text().a, 1.);
                for choice in Transparency::OPTIONS {
                    let translucent = glass && choice.percent() != 0;
                    assert_eq!(
                        choice.backdrop(true) == WindowBackgroundAppearance::Blurred,
                        translucent
                    );
                    let expected = if translucent {
                        WindowBackgroundAppearance::Transparent
                    } else {
                        choice.backdrop(true)
                    };
                    assert_eq!(choice.backdrop(false), expected);
                }
            }
        }
        set_thread_shade(None);
        set_thread_scheme(None);
    }
}
