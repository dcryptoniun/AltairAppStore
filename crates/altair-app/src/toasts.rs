use crate::components::animate_fade;
use altair_core::NotificationPlacement;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::time::{Duration, Instant};

const MAX_VISIBLE_TOASTS: usize = 4;

/// Curated semantic severity for jitter-free in-app toast banners.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastLevel {
    Info,
    Success,
    Warning,
    Error,
}

/// Active in-app toast entry displayed inside `AltairApp`'s overlay layer.
#[derive(Debug, Clone)]
pub struct ToastItem {
    pub id: u64,
    pub title: Option<String>,
    pub message: String,
    pub level: ToastLevel,
    pub created_at: Instant,
    pub duration_secs: u64,
    pub hovered: bool,
}

/// Pure helper appending a toast and capping visible history at `MAX_VISIBLE_TOASTS`.
pub fn push_toast_item(
    toasts: &mut Vec<ToastItem>,
    next_id: &mut u64,
    title: Option<String>,
    message: String,
    level: ToastLevel,
    duration_secs: u64,
    now: Instant,
) -> u64 {
    // Coalesce identical consecutive messages cleanly so duplicate clicks don't stack noise.
    if let Some(existing) = toasts
        .iter_mut()
        .find(|t| t.message == message && t.title == title && t.level == level)
    {
        existing.created_at = now;
        existing.duration_secs = duration_secs.clamp(2, 15);
        return existing.id;
    }

    let id = *next_id;
    *next_id += 1;
    toasts.push(ToastItem {
        id,
        title: title.filter(|s| !s.trim().is_empty()),
        message,
        level,
        created_at: now,
        duration_secs: duration_secs.clamp(2, 15),
        hovered: false,
    });
    if toasts.len() > MAX_VISIBLE_TOASTS {
        let drop_n = toasts.len() - MAX_VISIBLE_TOASTS;
        toasts.drain(..drop_n);
    }
    id
}

/// Removes non-hovered toasts whose display lifetime has elapsed, returning `true` if any dropped.
pub fn prune_expired_toasts(toasts: &mut Vec<ToastItem>, now: Instant) -> bool {
    let before = toasts.len();
    toasts.retain(|t| {
        t.hovered || now.duration_since(t.created_at) < Duration::from_secs(t.duration_secs)
    });
    toasts.len() != before
}

/// Removes a toast explicitly by ID.
pub fn dismiss_toast_item(toasts: &mut Vec<ToastItem>, id: u64) -> bool {
    let before = toasts.len();
    toasts.retain(|t| t.id != id);
    toasts.len() != before
}

/// Infers semantic toast level cleanly from plain title/message phrasing.
pub fn infer_toast_level(title: Option<&str>, message: &str) -> ToastLevel {
    let combined = format!("{} {message}", title.unwrap_or("")).to_ascii_lowercase();
    if combined.contains("failed") || combined.contains("error") || combined.contains("1603") {
        ToastLevel::Error
    } else if combined.contains("warning")
        || combined.contains("skipped")
        || combined.contains("leftover")
        || combined.contains("cancelled")
    {
        ToastLevel::Warning
    } else if combined.contains("completed")
        || combined.contains("updated")
        || combined.contains("saved")
        || combined.contains("cleared")
        || combined.contains("copied")
        || combined.contains("installed")
        || combined.contains("active")
        || combined.contains("succeeded")
    {
        ToastLevel::Success
    } else {
        ToastLevel::Info
    }
}

/// Maps `NotificationPlacement` to `gpui_kit::Anchor` for built-in widget theme alignment.
pub const fn to_gpui_anchor(placement: NotificationPlacement) -> Anchor {
    match placement {
        NotificationPlacement::TopRight => Anchor::TopRight,
        NotificationPlacement::TopLeft => Anchor::TopLeft,
        NotificationPlacement::TopCenter => Anchor::TopCenter,
        NotificationPlacement::BottomRight => Anchor::BottomRight,
        NotificationPlacement::BottomLeft => Anchor::BottomLeft,
        NotificationPlacement::BottomCenter => Anchor::BottomCenter,
    }
}

/// Renders the jitter-free, GPU-faded in-app toast overlay positioned according to `placement`.
pub fn render_toast_overlay(
    toasts: &[ToastItem],
    placement: NotificationPlacement,
    reduced_motion: bool,
    floating_pill_visible: bool,
    on_hover: impl Fn(u64, bool, &mut App) + Clone + 'static,
    on_dismiss: impl Fn(u64, &mut App) + Clone + 'static,
    cx: &App,
) -> Option<AnyElement> {
    if toasts.is_empty() {
        return None;
    }

    let is_bottom = matches!(
        placement,
        NotificationPlacement::BottomRight
            | NotificationPlacement::BottomLeft
            | NotificationPlacement::BottomCenter
    );
    let ordered: Vec<&ToastItem> = if is_bottom {
        toasts.iter().collect()
    } else {
        toasts.iter().rev().collect()
    };

    let width_px = px(360.0);
    let stack = v_flex()
        .id("altair-toast-stack")
        .gap_2()
        .w(width_px)
        .children(ordered.into_iter().map(|item| {
            let tid = item.id;
            let hover_cb = on_hover.clone();
            let dismiss_cb = on_dismiss.clone();
            let click_dismiss_cb = on_dismiss.clone();
            let (icon_name, accent_color) = match item.level {
                ToastLevel::Info => (IconName::Info, cx.theme().primary),
                ToastLevel::Success => (IconName::CircleCheck, cx.theme().success),
                ToastLevel::Warning => (IconName::TriangleAlert, cx.theme().warning),
                ToastLevel::Error => (IconName::CircleX, cx.theme().danger),
            };

            let card = div()
                .id(SharedString::from(format!("altair-toast-{tid}")))
                .occlude()
                .w_full()
                .px_3p5()
                .py_3()
                .rounded(px(12.0))
                .bg(cx.theme().popover)
                .border_1()
                .border_color(accent_color.opacity(0.45))
                .shadow_lg()
                .on_hover(move |hovered, _, cx| {
                    hover_cb(tid, *hovered, cx);
                })
                .on_click(move |_, _, cx| {
                    click_dismiss_cb(tid, cx);
                })
                .child(
                    h_flex()
                        .gap_2p5()
                        .items_start()
                        .child(
                            div()
                                .pt(px(2.0))
                                .flex_shrink_0()
                                .child(Icon::new(icon_name).small().text_color(accent_color)),
                        )
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_0p5()
                                .when_some(item.title.clone(), |this, title| {
                                    this.child(
                                        div()
                                            .text_xs()
                                            .font_semibold()
                                            .text_color(cx.theme().foreground)
                                            .child(title),
                                    )
                                })
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(if item.title.is_some() {
                                            cx.theme().muted_foreground
                                        } else {
                                            cx.theme().foreground
                                        })
                                        .child(item.message.clone()),
                                ),
                        )
                        .child(
                            Button::new(SharedString::from(format!("altair-toast-close-{tid}")))
                                .ghost()
                                .xsmall()
                                .icon(IconName::Close)
                                .on_click(move |_, _, cx| {
                                    cx.stop_propagation();
                                    dismiss_cb(tid, cx);
                                }),
                        ),
                );

            animate_fade(format!("altair-toast-anim-{tid}"), reduced_motion, card)
        }));

    let container = match placement {
        NotificationPlacement::TopRight => div().absolute().top_4().right_5().child(stack),
        NotificationPlacement::TopLeft => div().absolute().top_4().left_5().child(stack),
        NotificationPlacement::TopCenter => div()
            .absolute()
            .top_4()
            .left(relative(0.5))
            .ml(-width_px / 2.0)
            .child(stack),
        NotificationPlacement::BottomRight => div()
            .absolute()
            .right_5()
            .bottom(if floating_pill_visible {
                px(72.0)
            } else {
                px(20.0)
            })
            .child(stack),
        NotificationPlacement::BottomLeft => div().absolute().bottom_5().left_5().child(stack),
        NotificationPlacement::BottomCenter => div()
            .absolute()
            .bottom_5()
            .left(relative(0.5))
            .ml(-width_px / 2.0)
            .child(stack),
    };

    Some(container.into_any_element())
}

#[cfg(test)]
mod tests {
    use super::{
        MAX_VISIBLE_TOASTS, ToastLevel, dismiss_toast_item, prune_expired_toasts, push_toast_item,
    };
    use std::time::{Duration, Instant};

    #[test]
    fn toast_lifecycle_coalesces_caps_and_respects_hover() {
        let mut list = Vec::new();
        let mut next_id = 1u64;
        let t0 = Instant::now();

        let id1 = push_toast_item(
            &mut list,
            &mut next_id,
            None,
            "Saved".into(),
            ToastLevel::Success,
            5,
            t0,
        );
        let id_dup = push_toast_item(
            &mut list,
            &mut next_id,
            None,
            "Saved".into(),
            ToastLevel::Success,
            5,
            t0 + Duration::from_secs(2),
        );
        assert_eq!(id1, id_dup);
        assert_eq!(list.len(), 1);

        for i in 0..5 {
            push_toast_item(
                &mut list,
                &mut next_id,
                Some("Queue".into()),
                format!("Item {i}"),
                ToastLevel::Info,
                4,
                t0,
            );
        }
        assert_eq!(list.len(), MAX_VISIBLE_TOASTS);

        // Hover pauses expiration for first entry while others expire.
        list[0].hovered = true;
        let kept_id = list[0].id;
        assert!(prune_expired_toasts(
            &mut list,
            t0 + Duration::from_secs(10)
        ));
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, kept_id);

        assert!(dismiss_toast_item(&mut list, kept_id));
        assert!(list.is_empty());
    }
}
