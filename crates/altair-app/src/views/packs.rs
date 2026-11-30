use crate::app::AltairApp;
use crate::components::{app_squircle_icon, badge_pill};
use crate::state::AltairState;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::*;

/// Screen 7: Starter Packs & PC Bundle Snapshot Export/Import.
pub fn render_packs(state: &AltairState, view: Entity<AltairApp>, cx: &App) -> impl IntoElement {
    let v_export = view.clone();
    let v_import = view.clone();

    v_flex()
        .gap_6()
        .w_full()
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .flex_wrap()
                .gap_3()
                .child(
                    v_flex()
                        .gap_1()
                        .child(
                            div()
                                .text_xl()
                                .font_bold()
                                .text_color(cx.theme().foreground)
                                .child("Starter Packs & PC Bundles"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child("One-click curated stacks or snapshot/restore your installed setup via .toml bundles."),
                        ),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            Button::new("bundle-export")
                                .outline()
                                .icon(IconName::Download)
                                .label("Export My PC (.toml)")
                                .on_click(move |_, window, cx| {
                                    v_export.update(cx, |app, cx| app.export_pc_bundle(false, window, cx));
                                }),
                        )
                        .child(
                            Button::new("bundle-import")
                                .primary()
                                .icon(IconName::Upload)
                                .label("Restore Snapshot")
                                .on_click(move |_, window, cx| {
                                    v_import.update(cx, |app, cx| app.import_pc_bundle(window, cx));
                                }),
                        ),
                ),
        )
        .child(
            div()
                .grid()
                .grid_cols(2)
                .gap_4()
                .children(state.starter_packs.iter().map(|pack| {
                    let apps: Vec<_> = pack
                        .app_slugs
                        .iter()
                        .filter_map(|slug| state.curated_apps.iter().find(|a| &a.slug == slug))
                        .collect();
                    let installed_count = apps
                        .iter()
                        .filter(|a| state.find_installed_for_app(a).is_some())
                        .count();
                    let slugs = pack.app_slugs.clone();
                    let v_install = view.clone();

                    div()
                        .p_5()
                        .rounded(px(14.0))
                        .bg(cx.theme().popover)
                        .border_1()
                        .border_color(cx.theme().border)
                        .child(
                            v_flex()
                                .gap_4()
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .items_start()
                                        .child(
                                            v_flex()
                                                .gap_1()
                                                .child(
                                                    div()
                                                        .text_lg()
                                                        .font_bold()
                                                        .text_color(cx.theme().foreground)
                                                        .child(pack.name.clone()),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().accent)
                                                        .font_medium()
                                                        .child(pack.tagline.clone()),
                                                ),
                                        )
                                        .child(badge_pill(
                                            &format!("{installed_count}/{} installed", apps.len()),
                                            cx.theme().muted_foreground,
                                            cx.theme().secondary,
                                        )),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(pack.description.clone()),
                                )
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .flex_wrap()
                                        .children(apps.iter().map(|app| {
                                            let slug = app.slug.clone();
                                            let v_det = view.clone();
                                            div()
                                                .id(SharedString::from(format!(
                                                    "pack-{}-{}",
                                                    pack.slug, app.slug
                                                )))
                                                .px_2p5()
                                                .py_1p5()
                                                .rounded(px(10.0))
                                                .bg(cx.theme().secondary)
                                                .cursor_pointer()
                                                .on_click(move |_, _, cx| {
                                                    let s = slug.clone();
                                                    v_det.update(cx, |this, cx| {
                                                        this.open_app_detail(&s, cx)
                                                    });
                                                })
                                                .child(
                                                    h_flex()
                                                        .gap_2()
                                                        .items_center()
                                                        .child(app_squircle_icon(app, 22.0))
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(cx.theme().foreground)
                                                                .child(app.name.clone()),
                                                        ),
                                                )
                                        })),
                                )
                                .child(
                                    h_flex().justify_end().child(
                                        Button::new(SharedString::from(format!(
                                            "pack-install-{}",
                                            pack.slug
                                        )))
                                        .primary()
                                        .icon(IconName::Download)
                                        .label("Install Missing Apps")
                                        .on_click(move |_, window, cx| {
                                            let list = slugs.clone();
                                            v_install.update(cx, |app, cx| {
                                                app.install_pack(&list, window, cx)
                                            });
                                        }),
                                    ),
                                ),
                        )
                })),
        )
}
