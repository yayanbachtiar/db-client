//! Native macOS vibrancy (`NSVisualEffectView`) backing for Liquid Glass themes.
//!
//! Uses GPU/WindowServer compositing behind a transparent `eframe` OpenGL surface so
//! blurred translucency costs virtually zero CPU while idle.

use crate::theme::ThemeMode;

#[cfg(target_os = "macos")]
mod imp {
    use super::ThemeMode;
    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2_app_kit::{
        NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
        NSAutoresizingMaskOptions, NSColor, NSView, NSVisualEffectBlendingMode,
        NSVisualEffectMaterial, NSVisualEffectState, NSVisualEffectView, NSWindow,
        NSWindowOrderingMode,
    };
    use objc2_foundation::NSString;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    pub struct VibrancyState {
        effect_view: Option<Retained<NSVisualEffectView>>,
        window: Option<Retained<NSWindow>>,
        last_mode: Option<ThemeMode>,
    }

    pub fn attach(cc: &eframe::CreationContext<'_>) -> VibrancyState {
        let Some(mtm) = MainThreadMarker::new() else {
            return VibrancyState {
                effect_view: None,
                window: None,
                last_mode: None,
            };
        };

        let Ok(handle) = cc.window_handle() else {
            return VibrancyState {
                effect_view: None,
                window: None,
                last_mode: None,
            };
        };

        let RawWindowHandle::AppKit(appkit) = handle.as_raw() else {
            return VibrancyState {
                effect_view: None,
                window: None,
                last_mode: None,
            };
        };

        // SAFETY: `appkit.ns_view` comes directly from the live eframe/winit window handle on the main thread.
        let ns_view: &NSView = unsafe { appkit.ns_view.cast::<NSView>().as_ref() };
        let Some(window) = ns_view.window() else {
            return VibrancyState {
                effect_view: None,
                window: None,
                last_mode: None,
            };
        };

        let Some(content_view) = window.contentView() else {
            return VibrancyState {
                effect_view: None,
                window: Some(window),
                last_mode: None,
            };
        };

        let bounds = content_view.bounds();
        let effect = NSVisualEffectView::initWithFrame(mtm.alloc(), bounds);
        effect.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        effect.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
        effect.setState(NSVisualEffectState::Active);
        effect.setMaterial(NSVisualEffectMaterial::UnderWindowBackground);

        // Place vibrancy behind the OpenGL view so glass panels show live macOS blur.
        content_view.addSubview_positioned_relativeTo(
            &effect,
            NSWindowOrderingMode::Below,
            Some(ns_view),
        );

        let mut state = VibrancyState {
            effect_view: Some(effect),
            window: Some(window),
            last_mode: None,
        };
        state.sync(crate::theme::theme_mode());
        state
    }

    impl VibrancyState {
        pub fn sync(&mut self, mode: ThemeMode) {
            if self.last_mode == Some(mode) {
                return;
            }
            self.last_mode = Some(mode);

            let (Some(effect), Some(window)) = (&self.effect_view, &self.window) else {
                return;
            };

            match mode {
                ThemeMode::GlassLight => {
                    effect.setHidden(false);
                    effect.setMaterial(NSVisualEffectMaterial::UnderWindowBackground);
                    effect.setState(NSVisualEffectState::Active);
                    window.setOpaque(false);
                    window.setBackgroundColor(Some(&NSColor::clearColor()));
                    let name = unsafe { NSAppearanceNameAqua };
                    if let Some(app) = NSAppearance::appearanceNamed(name) {
                        effect.setAppearance(Some(&app));
                        window.setAppearance(Some(&app));
                    }
                }
                ThemeMode::GlassDark => {
                    effect.setHidden(false);
                    effect.setMaterial(NSVisualEffectMaterial::UnderWindowBackground);
                    effect.setState(NSVisualEffectState::Active);
                    window.setOpaque(false);
                    window.setBackgroundColor(Some(&NSColor::clearColor()));
                    let name = unsafe { NSAppearanceNameDarkAqua };
                    if let Some(app) = NSAppearance::appearanceNamed(name) {
                        effect.setAppearance(Some(&app));
                        window.setAppearance(Some(&app));
                    }
                }
                ThemeMode::Clean | ThemeMode::NeoBrutal => {
                    effect.setHidden(true);
                    window.setOpaque(true);
                    let name = NSString::from_str("NSAppearanceNameAqua");
                    if let Some(app) = NSAppearance::appearanceNamed(&name) {
                        window.setAppearance(Some(&app));
                    }
                }
            }
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use super::ThemeMode;

    pub struct VibrancyState;

    pub fn attach(_cc: &eframe::CreationContext<'_>) -> VibrancyState {
        VibrancyState
    }

    impl VibrancyState {
        pub fn sync(&mut self, _mode: ThemeMode) {}
    }
}

pub use imp::{VibrancyState, attach};
