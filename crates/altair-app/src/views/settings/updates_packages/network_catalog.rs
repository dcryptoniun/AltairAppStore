use crate::app::AltairApp;
use crate::components::badge_pill;
use crate::views::settings::{field_label, settings_section, toggle_row};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub(super) fn render_network_catalog_section(
    app_root: &AltairApp,
    view: Entity<AltairApp>,
    cx: &App,
) -> AnyElement {
    let state = &app_root.state;
    let s = &state.settings;

    let proxy_buf = app_root.proxy_url_input.read(cx).value().trim().to_string();
    let proxy_saved = s.proxy_url.as_deref().unwrap_or("").trim();
    let proxy_dirty = proxy_buf != proxy_saved;

    let cat_buf = app_root
        .catalog_url_input
        .read(cx)
        .value()
        .trim()
        .to_string();
    let cat_saved = s.catalog_manifest_url.as_deref().unwrap_or("").trim();
    let cat_dirty = cat_buf != cat_saved;

    let v_prx = view.clone();
    let v_test_prx = view.clone();
    let v_clr_prx = view.clone();
    let v_off = view.clone();
    let v_toggle = view.clone();
    let v_cat = view.clone();
    let v_clr_cat = view.clone();
    let enabled = s.use_official_catalog;

    settings_section(
        &state.t("settings-network-catalog-section"),
        v_flex()
            .gap_3()
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .flex_wrap()
                    .child(field_label(&state.t("settings-proxy-label"), cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(220.0))
                            .child(Input::new(&app_root.proxy_url_input).cleanable(true)),
                    )
                    .child(
                        Button::new("set-test-proxy")
                            .outline()
                            .small()
                            .icon(IconName::Globe)
                            .label("Test")
                            .tooltip("Verify HTTP connectivity using the proxy URL above")
                            .on_click(move |_, _, cx| {
                                v_test_prx.update(cx, |app, cx| app.test_proxy_connectivity(cx));
                            }),
                    )
                    .child(
                        Button::new("set-apply-proxy")
                            .when(proxy_dirty, |b| b.primary())
                            .when(!proxy_dirty, |b| b.outline())
                            .small()
                            .label(if proxy_dirty {
                                format!("{} *", state.t("settings-btn-apply-proxy"))
                            } else {
                                state.t("settings-btn-apply-proxy")
                            })
                            .tooltip("Route Altair HTTP downloads and API checks via this proxy")
                            .on_click(move |_, window, cx| {
                                v_prx.update(cx, |app, cx| app.apply_proxy_setting(window, cx));
                            }),
                    )
                    .when(s.proxy_url.is_some(), |this| {
                        this.child(
                            Button::new("set-clear-proxy")
                                .ghost()
                                .small()
                                .icon(IconName::X)
                                .tooltip("Clear saved proxy URL")
                                .on_click(move |_, window, cx| {
                                    v_clr_prx.update(cx, |app, cx| {
                                        app.proxy_url_input
                                            .update(cx, |inp, cx| inp.set_value("", window, cx));
                                        app.apply_proxy_setting(window, cx);
                                    });
                                }),
                        )
                    }),
            )
            .child(
                div()
                    .p_3()
                    .rounded(px(10.0))
                    .bg(cx.theme().secondary)
                    .border_1()
                    .border_color(cx.theme().border)
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .flex_wrap()
                            .gap_3()
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w(px(240.0))
                                    .gap_1()
                                    .child(
                                        h_flex()
                                            .gap_2()
                                            .items_center()
                                            .flex_wrap()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_medium()
                                                    .text_color(cx.theme().foreground)
                                                    .child("Official Altair Catalog (dcryptoniun/altair-catalog)"),
                                            )
                                            .child(badge_pill(
                                                if enabled { "Read-Only" } else { "Disabled" },
                                                cx.theme().muted_foreground,
                                                cx.theme().muted_foreground.opacity(0.14),
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(if enabled {
                                                cx.theme().muted_foreground
                                            } else {
                                                cx.theme().muted_foreground.opacity(0.55)
                                            })
                                            .child(altair_catalog::DEFAULT_CATALOG_MANIFEST_URL),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .child(
                                        Button::new("set-sync-official")
                                            .outline()
                                            .small()
                                            .icon(IconName::RefreshCw)
                                            .disabled(!enabled || state.syncing_remote_catalog)
                                            .label(if state.syncing_remote_catalog {
                                                state.t("settings-btn-checking")
                                            } else {
                                                state.t("settings-btn-check-catalog")
                                            })
                                            .tooltip("Sync official dcryptoniun/altair-catalog updates without updating Altair")
                                            .on_click(move |_, _, cx| {
                                                v_off.update(cx, |app, cx| {
                                                    app.sync_official_catalog(cx);
                                                });
                                            }),
                                    )
                                    .child(
                                        Switch::new("cat-official-enable")
                                            .checked(enabled)
                                            .on_change(move |val, _, cx| {
                                                let c = *val;
                                                v_toggle.update(cx, |app, cx| {
                                                    app.state.settings.use_official_catalog = c;
                                                    app.state.save_settings();
                                                    app.audit_setting_change(
                                                        "Official Altair Catalog",
                                                        if c { "Enabled" } else { "Disabled" },
                                                    );
                                                    cx.notify();
                                                });
                                            }),
                                    ),
                            ),
                    ),
            )
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .flex_wrap()
                    .child(field_label("Custom Catalog URL", cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(220.0))
                            .child(Input::new(&app_root.catalog_url_input).cleanable(true)),
                    )
                    .child(
                        Button::new("set-sync-catalog")
                            .when(cat_dirty, |b| b.primary())
                            .when(!cat_dirty, |b| b.outline())
                            .small()
                            .icon(IconName::RefreshCw)
                            .disabled(state.syncing_remote_catalog)
                            .label(if state.syncing_remote_catalog {
                                state.t("settings-btn-checking")
                            } else if cat_dirty {
                                "Apply & Sync *".to_string()
                            } else {
                                "Apply & Sync".to_string()
                            })
                            .tooltip("Apply and sync an optional custom third-party HTTPS catalog manifest URL without altering the official catalog")
                            .on_click(move |_, window, cx| {
                                v_cat.update(cx, |app, cx| {
                                    app.apply_custom_catalog_url(window, cx);
                                });
                            }),
                    )
                    .when(s.catalog_manifest_url.is_some(), |this| {
                        this.child(
                            Button::new("set-clear-custom-catalog")
                                .outline()
                                .small()
                                .icon(IconName::X)
                                .label("Clear")
                                .tooltip("Remove custom catalog URL and return to Official Altair Catalog")
                                .on_click(move |_, window, cx| {
                                    v_clr_cat.update(cx, |app, cx| {
                                        app.clear_custom_catalog_url(window, cx);
                                    });
                                }),
                        )
                    }),
            )
            .child(toggle_row(
                "cat-auto-sync",
                &state.t("settings-auto-sync-catalog"),
                s.auto_sync_remote_catalog,
                Some("Automatically check dcryptoniun/altair-catalog for nightly SHA-256 verified catalog updates"),
                cx,
                {
                    let v = view.clone();
                    move |c, cx| {
                        v.update(cx, |app, cx| {
                            app.state.settings.auto_sync_remote_catalog = c;
                            app.state.save_settings();
                            app.audit_setting_change(
                                "Auto-Sync Remote Catalog",
                                if c { "Enabled" } else { "Disabled" },
                            );
                            cx.notify();
                        })
                    }
                },
            )),
        cx,
    )
    .into_any_element()
}
