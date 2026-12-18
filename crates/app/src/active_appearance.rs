use gpui_kit::*;
use store::Store;

use crate::appearance::{self, AppearanceSettings, SystemTheme, ThemeChoice};
use crate::theme::{self, ColorScheme};
use crate::zoom;

#[derive(Default)]
pub struct ActiveAppearance {
    settings: AppearanceSettings,
    system: SystemTheme,
}

impl Global for ActiveAppearance {}

pub fn system_theme(appearance: WindowAppearance) -> SystemTheme {
    SystemTheme {
        dark: matches!(
            appearance,
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        ),
        high_contrast: appearance::system_high_contrast(),
        transparency: theme::glass::transparency_enabled(),
    }
}

pub fn install(store: &Store, cx: &mut App) {
    let settings = appearance::load(store);
    let system = system_theme(cx.window_appearance());
    theme::set_active_scheme(settings.color_scheme.id);
    theme::set_active_shade(settings.shade(system));
    zoom::set_factor(settings.zoom);
    cx.set_global(ActiveAppearance { settings, system });
}

/// Only regular content windows opt in. Notifications and screen-share overlays
/// use their own transparent windows and must keep their original composition.
#[cfg(windows)]
pub fn bind_backdrop<T: 'static>(window: &mut Window, cx: &mut Context<T>) {
    // Windows can change high contrast or transparency without changing
    // light/dark mode, in which case GPUI sends no appearance notification.
    cx.observe_window_activation(window, |_, window, cx| {
        if window.is_window_active() {
            system_appearance_changed(window.appearance(), cx);
        }
    })
    .detach();
    let backdrop = |cx: &App| transparency(cx).backdrop(current(cx).blur);
    let applied = std::cell::Cell::new(backdrop(cx));
    window.set_background_appearance(applied.get());
    window
        .observe_global::<ActiveAppearance>(cx, move |window, cx| {
            let next = backdrop(cx);
            if applied.replace(next) != next {
                window.set_background_appearance(next);
            }
        })
        .detach();
}

pub fn current(cx: &App) -> AppearanceSettings {
    cx.try_global::<ActiveAppearance>()
        .map(|active| active.settings)
        .unwrap_or_default()
}

pub fn transparency(cx: &App) -> theme::glass::Transparency {
    if system(cx).transparency {
        current(cx).transparency
    } else {
        theme::glass::Transparency::OPAQUE
    }
}

pub fn system(cx: &App) -> SystemTheme {
    cx.try_global::<ActiveAppearance>()
        .map(|active| active.system)
        .unwrap_or_default()
}

fn store_settings(settings: AppearanceSettings, store: &Store, cx: &mut App) {
    appearance::save(store, &settings);
    let system = system(cx);
    cx.set_global(ActiveAppearance { settings, system });
}

fn restyle(cx: &mut App) {
    let active = cx.global::<ActiveAppearance>();
    let shade = active.settings.shade(active.system);
    let scheme = active.settings.color_scheme.id;
    if theme::scheme().id != scheme || theme::shade() != shade || theme::glass::active() {
        theme::set_active_scheme(scheme);
        theme::set_active_shade(shade);
        theme::apply(cx, transparency(cx));
    }
    cx.refresh_windows();
}

pub fn set_color_scheme(scheme: &'static ColorScheme, store: &Store, cx: &mut App) {
    let settings = AppearanceSettings {
        color_scheme: scheme,
        ..current(cx)
    };
    store_settings(settings, store, cx);
    restyle(cx);
}

pub fn set_transparency(transparency: theme::glass::Transparency, store: &Store, cx: &mut App) {
    let settings = AppearanceSettings {
        transparency,
        ..current(cx)
    };
    store_settings(settings, store, cx);
    restyle(cx);
}

pub fn set_glass_blur(blur: bool, store: &Store, cx: &mut App) {
    store_settings(
        AppearanceSettings {
            blur,
            ..current(cx)
        },
        store,
        cx,
    );
    cx.refresh_windows();
}

pub fn set_theme(choice: ThemeChoice, store: &Store, cx: &mut App) {
    let settings = AppearanceSettings {
        theme: choice,
        ..current(cx)
    };
    store_settings(settings, store, cx);
    restyle(cx);
}

pub fn system_appearance_changed(appearance: WindowAppearance, cx: &mut App) {
    apply_system_theme(system_theme(appearance), cx);
}

fn apply_system_theme(system: SystemTheme, cx: &mut App) {
    if cx.try_global::<ActiveAppearance>().is_none() || self::system(cx) == system {
        return;
    }
    let settings = current(cx);
    cx.set_global(ActiveAppearance { settings, system });
    restyle(cx);
}

/// The dock and app grid show the `.desktop` icon; it follows the chosen app icon.
#[cfg(target_os = "linux")]
pub fn show_app_icon_on_desktop(cx: &App) {
    let icon = current(cx).app_icon;
    app_base::linux_desktop::show_app_icon(icon.png(), icon == appearance::AppIcon::default());
}

pub fn set_zoom(zoom: f32, store: &Store, cx: &mut App) -> bool {
    let current = current(cx);
    if (current.zoom - zoom).abs() < f32::EPSILON {
        return false;
    }
    let settings = AppearanceSettings { zoom, ..current };
    store_settings(settings, store, cx);
    zoom::set_factor(zoom);
    cx.refresh_windows();
    true
}

#[cfg(test)]
mod tests {
    use std::sync::{Mutex, MutexGuard};

    use gpui_kit::{TestAppContext, WindowAppearance};
    use store::Store;

    use super::{
        current, install, set_color_scheme, set_theme, set_zoom, system_appearance_changed,
    };
    use crate::appearance::{self, AppearanceSettings, ThemeChoice};
    use crate::theme::{self, Shade};

    /// The active scheme and shade are process-wide (`theme::set_active_scheme` and
    /// friends), and every test here writes and reads them end to end. The harness
    /// runs tests in parallel threads, so without this lock a sibling `install()`
    /// resets the scheme to the default between one test's write and its assertion.
    static THEME_STATE: Mutex<()> = Mutex::new(());

    fn theme_state() -> MutexGuard<'static, ()> {
        THEME_STATE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    #[gpui_kit::test]
    fn switching_saves_and_applies_live(cx: &mut TestAppContext) {
        let _theme_state = theme_state();
        let store = Store::open_in_memory().expect("in-memory store");
        cx.update(|cx| {
            gpui_kit::init(cx);
            install(&store, cx);
            theme::set_thread_scheme(None);
            theme::set_thread_shade(None);
            assert_eq!(current(cx), AppearanceSettings::default());
            let teams = theme::scheme_by_id("teams").expect("teams scheme");
            set_color_scheme(teams, &store, cx);
            assert_eq!(theme::scheme().id, "teams");
            assert_eq!(theme::accent(), theme::color(teams.dark.accent));
            assert_eq!(appearance::load(&store), current(cx));
            set_theme(ThemeChoice::Light, &store, cx);
            assert_eq!(theme::shade(), Shade::Light);
            assert_eq!(theme::background(), theme::color(teams.light.background));
            assert_eq!(appearance::load(&store).theme, ThemeChoice::Light);
            set_color_scheme(theme::default_scheme(), &store, cx);
            set_theme(ThemeChoice::Dark, &store, cx);
            assert_eq!(theme::scheme(), theme::default_scheme());
            assert_eq!(theme::shade(), Shade::Dark);
        });
    }

    #[cfg(windows)]
    #[gpui_kit::test]
    fn changing_glass_and_restoring_a_solid_scheme_updates_the_window_root(
        cx: &mut TestAppContext,
    ) {
        let _theme_state = theme_state();
        let store = Store::open_in_memory().unwrap();
        cx.update(|cx| {
            gpui_kit::init(cx);
            install(&store, cx);
            theme::set_thread_scheme(None);
            theme::set_thread_shade(None);
            let glass = theme::scheme_by_id("clear-glass").unwrap();
            set_color_scheme(glass, &store, cx);
            let background = |cx: &gpui_kit::App| {
                gpui_kit::component::Theme::global(cx)
                    .tokens
                    .background
                    .background
            };
            let enabled = appearance::SystemTheme {
                dark: true,
                high_contrast: false,
                transparency: true,
            };
            super::apply_system_theme(enabled, cx);
            let tinted = background(cx);
            let choice = current(cx).transparency;
            let zero = theme::glass::Transparency::OPAQUE;
            assert_eq!(super::transparency(cx), choice);
            super::apply_system_theme(
                appearance::SystemTheme {
                    transparency: false,
                    ..enabled
                },
                cx,
            );
            assert_eq!(super::transparency(cx), zero);
            assert_eq!(current(cx).transparency, choice);
            let opaque = background(cx);
            assert_ne!(opaque, tinted);
            super::apply_system_theme(enabled, cx);
            assert_eq!(background(cx), tinted);
            assert_eq!(super::transparency(cx), choice);
            super::apply_system_theme(
                appearance::SystemTheme {
                    high_contrast: true,
                    ..enabled
                },
                cx,
            );
            assert_eq!(theme::shade(), Shade::HighContrast);
            super::apply_system_theme(enabled, cx);
            assert_eq!(theme::shade(), Shade::Dark);
            super::set_transparency(zero, &store, cx);
            assert_eq!(appearance::load(&store).transparency, zero);
            assert_eq!(background(cx), opaque);
            assert!(background(cx).as_solid().is_none());
            set_color_scheme(theme::scheme_by_id("rusty-teams").unwrap(), &store, cx);
            assert_eq!(background(cx).as_solid(), Some(theme::background()));
            set_color_scheme(glass, &store, cx);
            set_theme(ThemeChoice::HighContrast, &store, cx);
            assert_eq!(background(cx).as_solid(), Some(theme::background()));
            set_theme(ThemeChoice::Dark, &store, cx);
            set_color_scheme(theme::default_scheme(), &store, cx);
        });
    }

    #[gpui_kit::test]
    fn follow_os_tracks_the_window_appearance_at_runtime(cx: &mut TestAppContext) {
        let _theme_state = theme_state();
        let store = Store::open_in_memory().expect("in-memory store");
        cx.update(|cx| {
            gpui_kit::init(cx);
            install(&store, cx);
            set_theme(ThemeChoice::FollowOperatingSystem, &store, cx);
            system_appearance_changed(WindowAppearance::Dark, cx);
            assert_eq!(theme::shade(), Shade::Dark);
            system_appearance_changed(WindowAppearance::Light, cx);
            assert_eq!(theme::shade(), Shade::Light);
            set_theme(ThemeChoice::Dark, &store, cx);
            system_appearance_changed(WindowAppearance::Light, cx);
            assert_eq!(theme::shade(), Shade::Dark);
        });
    }

    #[gpui_kit::test]
    fn zoom_is_saved_and_unchanged_steps_report_nothing(cx: &mut TestAppContext) {
        let _theme_state = theme_state();
        let store = Store::open_in_memory().expect("in-memory store");
        cx.update(|cx| {
            gpui_kit::init(cx);
            install(&store, cx);
            assert!(set_zoom(1.25, &store, cx));
            assert!(!set_zoom(1.25, &store, cx));
            assert_eq!(appearance::load(&store).zoom, 1.25);
            assert!(set_zoom(1., &store, cx));
        });
    }
}
