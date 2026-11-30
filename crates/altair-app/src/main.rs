#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod components;
mod state;
mod theme_loader;
mod views;

use app::AltairApp;
use gpui_kit::assets::AllAssets;
use gpui_kit::component::TitleBar;
use gpui_kit::*;
use std::borrow::Cow;

const ALTAIR_ICON_PNG: &[u8] = include_bytes!("../../../assets/icons/altair.png");
const ALTAIR_ICON_SVG: &[u8] = include_bytes!("../../../assets/icons/altair.svg");

/// Asset source combining `gpui_kit::assets::AllAssets` with Altair's brand assets.
struct AltairAssets;

impl AssetSource for AltairAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == "icons/altair.png" {
            return Ok(Some(Cow::Borrowed(ALTAIR_ICON_PNG)));
        }
        if path == "icons/altair.svg" {
            return Ok(Some(Cow::Borrowed(ALTAIR_ICON_SVG)));
        }
        AllAssets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut items = AllAssets.list(path).unwrap_or_default();
        for custom in ["icons/altair.png", "icons/altair.svg"] {
            if custom.starts_with(path) {
                items.push(custom.into());
            }
        }
        Ok(items)
    }
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "altair=info".into()),
        )
        .init();

    gpui_kit::application().with_assets(AltairAssets).run(|cx| {
        gpui_kit::init(cx);

        let bounds = Bounds::centered(None, size(px(1240.0), px(820.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(900.0), px(620.0))),
            titlebar: Some(TitleBar::title_bar_options()),
            window_background: WindowBackgroundAppearance::Blurred,
            app_id: Some("com.dc.Altair".to_string()),
            ..Default::default()
        };

        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| AltairApp::new(window, cx))
        })
        .expect("Failed to open Altair App Store window");
    });
}
