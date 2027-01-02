use altair_core::{
    BadgeKind, CatalogApp, InstalledApp, PackageSourceKind, QueueTask, QueueTaskKind,
    QueueTaskStatus,
};
use gpui_kit::assets::IconName;
use gpui_kit::base::InteractiveElementExt as _;
use gpui_kit::component::animation::{EffectTransition, ease_out_cubic};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::time::Duration;

/// Palette of rich gradient-style squircle backgrounds for deterministic monogram fallback icons.
const SQUIRCLE_PALETTE: &[(u32, u32)] = &[
    (0x4F46_E5FF, 0xE0E7_FFFF), // Indigo
    (0x0284_C7FF, 0xE0F2_FEFF), // Sky
    (0x0596_69FF, 0xD1FA_E5FF), // Emerald
    (0xD977_06FF, 0xFEF3_C7FF), // Amber
    (0xDB27_77FF, 0xFCE7_F3FF), // Pink
    (0x7C3A_EDFF, 0xEDE9_FEFF), // Violet
    (0x0D94_88FF, 0xCCFB_F1FF), // Teal
    (0xDC26_26FF, 0xFEE2_E2FF), // Rose
];

/// Renders Altair's official brand application icon from embedded PNG assets (`DEV` badge in debug builds).
pub fn altair_logo(size_px: f32) -> Img {
    let src = if altair_core::is_debug_build() {
        "icons/altair-dev.png"
    } else {
        "icons/altair.png"
    };
    img(src)
        .size(px(size_px))
        .flex_shrink_0()
        .rounded(px((size_px * 0.22).max(4.0)))
}

/// Renders an unmistakable amber `DEV` build pill with explanatory hover tooltip in debug builds.
pub fn dev_build_badge(id: impl Into<SharedString>, cx: &App) -> Stateful<Div> {
    let warning = cx.theme().warning;
    div()
        .id(id.into())
        .px_2()
        .py(px(2.0))
        .rounded(px(6.0))
        .bg(warning.opacity(0.2))
        .border_1()
        .border_color(warning.opacity(0.55))
        .text_color(warning)
        .text_xs()
        .font_bold()
        .tooltip(|window, cx| {
            Tooltip::new("Debug Development Build — isolated settings, cache, icon, and logs")
                .build(window, cx)
        })
        .child("DEV")
}

/// Applies smooth frame-interpolated mouse-wheel scrolling to any vertical `ScrollHandle` container.
///
/// Touchpad / precision pixel deltas (`event.delta.precise()`) pass through untouched for native
/// 1:1 scrolling, while discrete mouse wheel ticks (`ScrollDelta::Lines`) ease smoothly at monitor
/// refresh rate unless `reduced_motion` is active.
#[derive(Default)]
struct SmoothScrollAnimState {
    target_y: Option<f32>,
    last_step_y: Option<f32>,
    last_max_scroll: Option<f32>,
    last_frame_at: Option<std::time::Instant>,
    animating: bool,
    anim_gen: u64,
}

impl SmoothScrollAnimState {
    fn reset(&mut self) {
        self.target_y = None;
        self.last_step_y = None;
        self.last_max_scroll = None;
        self.last_frame_at = None;
        self.animating = false;
        self.anim_gen = self.anim_gen.wrapping_add(1);
    }

    fn recover_if_stale(&mut self, max_age: std::time::Duration) -> bool {
        if self.animating
            && self
                .last_frame_at
                .is_some_and(|last| last.elapsed() > max_age)
        {
            self.reset();
            return true;
        }
        false
    }
}

fn step_smooth_scroll_frame(
    handle: ScrollHandle,
    state: std::rc::Rc<std::cell::RefCell<SmoothScrollAnimState>>,
    expected_gen: u64,
    window: &mut Window,
) {
    let max_scroll = handle.max_offset().y.as_f32().max(0.0);
    if max_scroll <= 0.0 {
        let mut st = state.borrow_mut();
        if st.anim_gen == expected_gen {
            st.reset();
        }
        return;
    }

    let current = handle.offset();
    let cur_y = current.y.as_f32().clamp(-max_scroll, 0.0);

    let (clamped_target, last_step_y, prev_max_scroll, last_frame_at) = {
        let mut st = state.borrow_mut();
        if st.anim_gen != expected_gen {
            return;
        }
        let Some(target) = st.target_y else {
            st.reset();
            return;
        };
        (
            target.clamp(-max_scroll, 0.0),
            st.last_step_y,
            st.last_max_scroll.unwrap_or(max_scroll),
            st.last_frame_at,
        )
    };

    // Only yield to manual scrollbar drag when `cur_y` moved externally (not from container shrink clamp).
    let prev_clamped = last_step_y.map(|p| p.clamp(-max_scroll, 0.0));
    let shrank_clamp = (max_scroll - prev_max_scroll).abs() > 1.0;
    if let Some(prev_y) = prev_clamped
        && !shrank_clamp
        && (cur_y - prev_y).abs() > 3.0
    {
        state.borrow_mut().reset();
        return;
    }

    let now = std::time::Instant::now();
    let dt = last_frame_at
        .map(|prev| now.saturating_duration_since(prev).as_secs_f32())
        .unwrap_or(1.0 / 60.0)
        .clamp(0.001, 0.05);
    let alpha = 1.0 - (-22.0 * dt).exp();

    let diff = clamped_target - cur_y;
    if diff.abs() < 0.5 {
        handle.set_offset(point(current.x, px(clamped_target)));
        state.borrow_mut().reset();
        window.refresh();
        return;
    }

    let next_y = (cur_y + diff * alpha).clamp(-max_scroll, 0.0);
    handle.set_offset(point(current.x, px(next_y)));
    {
        let mut st = state.borrow_mut();
        if st.anim_gen != expected_gen {
            return;
        }
        st.target_y = Some(clamped_target);
        st.last_step_y = Some(next_y);
        st.last_max_scroll = Some(max_scroll);
        st.last_frame_at = Some(now);
    }
    window.refresh();
    window.on_next_frame(move |window, _cx| {
        step_smooth_scroll_frame(handle, state, expected_gen, window);
    });
}

/// Attaches smooth mouse-wheel interpolation to a scrollable child element backed by `handle`.
pub fn attach_smooth_scroll<E: StatefulInteractiveElement>(
    element: E,
    id: impl Into<ElementId>,
    handle: ScrollHandle,
    reduced_motion: bool,
    window: &mut Window,
    cx: &mut App,
) -> E {
    let smooth_state = window
        .use_keyed_state((id.into(), "smooth-wheel"), cx, |_, _| {
            std::rc::Rc::new(std::cell::RefCell::new(SmoothScrollAnimState::default()))
        })
        .read(cx)
        .clone();

    element.on_scroll(move |event: &ScrollEvent, window, cx| {
        if reduced_motion || event.delta.precise() || event.modifiers.control {
            smooth_state.borrow_mut().reset();
            return;
        }
        let delta_px = event.delta.pixel_delta(px(36.0));
        if delta_px.y.as_f32().abs() < 0.1 {
            return;
        }
        let max_scroll = handle.max_offset().y.as_f32().max(0.0);
        if max_scroll <= 0.0 {
            smooth_state.borrow_mut().reset();
            return;
        }
        let cur_y = handle.offset().y.as_f32().clamp(-max_scroll, 0.0);
        let mut st = smooth_state.borrow_mut();
        st.recover_if_stale(std::time::Duration::from_millis(120));
        let base_y = st.target_y.filter(|_| st.animating).unwrap_or(cur_y);
        let new_target = (base_y + delta_px.y.as_f32()).clamp(-max_scroll, 0.0);
        if (new_target - cur_y).abs() < 0.2 && !st.animating {
            st.reset();
            return;
        }
        st.target_y = Some(new_target);
        st.last_max_scroll = Some(max_scroll);
        let start_loop = !st.animating;
        let frame_gen = if start_loop {
            st.anim_gen = st.anim_gen.wrapping_add(1);
            st.animating = true;
            st.last_step_y = Some(cur_y);
            st.last_frame_at = Some(std::time::Instant::now());
            st.anim_gen
        } else {
            st.anim_gen
        };
        drop(st);
        cx.stop_propagation();
        if start_loop {
            let h = handle.clone();
            let s = smooth_state.clone();
            window.on_next_frame(move |window, _cx| {
                step_smooth_scroll_frame(h, s, frame_gen, window);
            });
        }
    })
}

#[derive(IntoElement)]
struct SmoothVerticalContainer {
    id: ElementId,
    reduced_motion: bool,
    top_padding: bool,
    body: AnyElement,
}

impl RenderOnce for SmoothVerticalContainer {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scroll_handle = window
            .use_keyed_state((self.id.clone(), "scroll-handle"), cx, |_, _| {
                ScrollHandle::default()
            })
            .read(cx)
            .clone();

        // Keep `flex_none` + `h_auto` + `min_h_full` so Taffy measures natural height and overflows `scroll_area`.
        let content = attach_smooth_scroll(
            v_flex()
                .id((self.id.clone(), "content"))
                .flex_none()
                .w_full()
                .h_auto()
                .min_h_full()
                .when(self.top_padding, |this| this.pt_4())
                .when(!self.top_padding, |this| this.pr_3())
                .gap_4()
                .child(self.body),
            self.id.clone(),
            scroll_handle.clone(),
            self.reduced_motion,
            window,
            cx,
        );

        let scroll_area = div()
            .id((self.id.clone(), "area"))
            .size_full()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .lock_scroll_axis()
            .track_scroll(&scroll_handle)
            .child(content);

        div()
            .id(self.id.clone())
            .relative()
            .w_full()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(
                gpui_kit::base::ScrollBounce::new((self.id, "bounce"), &scroll_handle, scroll_area)
                    .scroll_wheel(false)
                    .motion(
                        gpui_kit::base::ScrollBounceMotion::default()
                            .with_tracking(0.05)
                            .with_response(Duration::from_millis(190))
                            .with_max_stretch(18.0),
                    )
                    .enabled(!self.reduced_motion),
            )
            .vertical_scrollbar(&scroll_handle)
    }
}

/// Layouts any screen with a pinned non-scrolling header above a screen-isolated smooth-scrolling body.
pub fn sticky_page(
    scroll_id: &'static str,
    reduced_motion: bool,
    header: impl IntoElement,
    body: impl IntoElement,
    cx: &App,
) -> Div {
    sticky_page_with_footer(scroll_id, reduced_motion, header, body, None, cx)
}

/// Layouts any screen with a pinned non-scrolling header and a caller-provided scrollable viewport (e.g. `VirtualList`).
pub fn sticky_page_viewport(
    header: impl IntoElement,
    viewport_body: impl IntoElement,
    cx: &App,
) -> Div {
    v_flex()
        .size_full()
        .min_h_0()
        .gap_0()
        .child(
            div()
                .flex_shrink_0()
                .w_full()
                .pb_3()
                .border_b_1()
                .border_color(cx.theme().border.opacity(0.65))
                .child(header),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .pt_4()
                .flex()
                .flex_col()
                .child(viewport_body),
        )
}

/// Layouts any screen with a pinned header, an independently smooth-scrollable body, and an optional pinned footer.
pub fn sticky_page_with_footer(
    scroll_id: &'static str,
    reduced_motion: bool,
    header: impl IntoElement,
    body: impl IntoElement,
    footer: Option<AnyElement>,
    cx: &App,
) -> Div {
    v_flex()
        .size_full()
        .min_h_0()
        .gap_0()
        .child(
            div()
                .flex_shrink_0()
                .w_full()
                .pb_3()
                .border_b_1()
                .border_color(cx.theme().border.opacity(0.65))
                .child(header),
        )
        .child(SmoothVerticalContainer {
            id: ElementId::Name(SharedString::from(scroll_id)),
            reduced_motion,
            top_padding: true,
            body: body.into_any_element(),
        })
        .when_some(footer, |this, footer_el| {
            this.child(
                div()
                    .flex_shrink_0()
                    .w_full()
                    .pt_3()
                    .border_t_1()
                    .border_color(cx.theme().border.opacity(0.65))
                    .child(footer_el),
            )
        })
}

/// Computes a crisp 1–2 uppercase character monogram and deterministic palette bucket for any app name.
pub fn name_monogram_and_bucket(name: &str) -> (String, usize) {
    let words: Vec<&str> = name.split_whitespace().collect();
    let monogram = if words.len() >= 2 {
        let mut s = String::with_capacity(2);
        if let Some(c) = words[0].chars().next() {
            s.push(c.to_ascii_uppercase());
        }
        if let Some(c) = words[1].chars().next() {
            s.push(c.to_ascii_uppercase());
        }
        if s.is_empty() { "A".to_string() } else { s }
    } else {
        let trimmed = name.trim();
        let mut s = String::with_capacity(2);
        for c in trimmed.chars().take(2) {
            s.push(c.to_ascii_uppercase());
        }
        if s.is_empty() { "A".to_string() } else { s }
    };
    let hash = name.bytes().fold(5381_usize, |acc, b| {
        acc.wrapping_mul(33).wrapping_add(b as usize)
    });
    (monogram, hash % SQUIRCLE_PALETTE.len())
}

/// Shared icon renderer used across Catalog, Library, Updates, and Queue views.
fn render_squircle_icon(
    monogram: String,
    bucket: usize,
    cached_icon: Option<&std::path::Path>,
    size_px: f32,
) -> Div {
    let radius = (size_px * 0.24).max(8.0);
    // `state.icon_paths` only contains validated PNG paths, avoiding per-frame `stat()` calls.
    if let Some(path) = cached_icon {
        return div()
            .w(px(size_px))
            .h(px(size_px))
            .flex_shrink_0()
            .rounded(px(radius))
            .bg(rgba(0x1616_1CFF))
            .border_1()
            .border_color(rgba(0xFFFF_FF22))
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .child(
                img(path.to_path_buf())
                    .size(px((size_px - 4.0).max(16.0)))
                    .rounded(px((radius - 2.0).max(4.0))),
            );
    }
    let (bg_hex, fg_hex) = SQUIRCLE_PALETTE[bucket % SQUIRCLE_PALETTE.len()];
    let font_size = (size_px * 0.36).max(11.0);
    div()
        .w(px(size_px))
        .h(px(size_px))
        .flex_shrink_0()
        .rounded(px(radius))
        .bg(rgba(bg_hex))
        .border_1()
        .border_color(rgba(0xFFFF_FF28))
        .flex()
        .items_center()
        .justify_center()
        .text_color(rgba(fg_hex))
        .text_size(px(font_size))
        .font_bold()
        .child(monogram)
}

/// Renders a cached PNG application icon when available, falling back to a crisp monogram squircle.
pub fn app_squircle_icon_with_cache(
    app: &CatalogApp,
    cached_icon: Option<&std::path::Path>,
    size_px: f32,
) -> Div {
    render_squircle_icon(app.monogram(), app.accent_bucket(), cached_icon, size_px)
}

/// Renders a cached PNG icon or deterministic monogram squircle for any named app (e.g. Library/Updates/Queue).
pub fn installed_app_icon_with_cache(
    name: &str,
    cached_icon: Option<&std::path::Path>,
    size_px: f32,
) -> Div {
    let (monogram, bucket) = name_monogram_and_bucket(name);
    render_squircle_icon(monogram, bucket, cached_icon, size_px)
}

/// Renders a crisp squircle application icon with deterministic monogram & accent fill.
#[allow(dead_code)]
pub fn app_squircle_icon(app: &CatalogApp, size_px: f32) -> Div {
    render_squircle_icon(app.monogram(), app.accent_bucket(), None, size_px)
}

/// Renders a standardized `…` overflow menu button anchored at `TopRight` for dense list rows.
pub fn overflow_menu_button(
    id: impl Into<SharedString>,
    tooltip_text: impl Into<SharedString>,
    builder: impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
) -> impl IntoElement {
    let tip = tooltip_text.into();
    Button::new(id.into())
        .ghost()
        .xsmall()
        .icon(IconName::Ellipsis)
        .tooltip(tip)
        .dropdown_menu_with_anchor(Anchor::TopRight, builder)
}

/// Visual layout mode for [`EmptyState`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmptyStateVariant {
    /// Centered full-content-area treatment (`76px` rounded container + `48px` icon).
    Page,
    /// Compact panel treatment for sections, tabs, and filtered inline regions.
    Compact,
}

/// Semantic accent tone for [`EmptyState`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmptyStateTone {
    Neutral,
    Primary,
    Success,
    Warning,
    Danger,
}

/// Builder for consistent, theme-aware, reduced-motion-friendly empty, loading, and error states.
pub struct EmptyState {
    id: SharedString,
    icon: IconName,
    title: String,
    description: String,
    status_label: Option<String>,
    action: Option<AnyElement>,
    secondary_actions: Vec<AnyElement>,
    variant: EmptyStateVariant,
    tone: EmptyStateTone,
    reduced_motion: bool,
}

impl EmptyState {
    pub fn new(
        id: impl Into<SharedString>,
        icon: IconName,
        title: impl Into<String>,
        description: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            icon,
            title: title.into(),
            description: description.into(),
            status_label: None,
            action: None,
            secondary_actions: Vec::new(),
            variant: EmptyStateVariant::Page,
            tone: EmptyStateTone::Neutral,
            reduced_motion: false,
        }
    }

    pub fn variant(mut self, variant: EmptyStateVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn tone(mut self, tone: EmptyStateTone) -> Self {
        self.tone = tone;
        self
    }

    pub fn status_label(mut self, label: impl Into<String>) -> Self {
        let s = label.into();
        if !s.trim().is_empty() {
            self.status_label = Some(s);
        }
        self
    }

    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }

    pub fn action_opt(mut self, action: Option<AnyElement>) -> Self {
        self.action = action;
        self
    }

    pub fn secondary_actions(mut self, actions: Vec<AnyElement>) -> Self {
        self.secondary_actions = actions;
        self
    }

    pub fn reduced_motion(mut self, reduced_motion: bool) -> Self {
        self.reduced_motion = reduced_motion;
        self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let (icon_fg, icon_bg, icon_border) = match self.tone {
            EmptyStateTone::Neutral => (
                cx.theme().muted_foreground,
                cx.theme().secondary,
                cx.theme().border.opacity(0.65),
            ),
            EmptyStateTone::Primary => (
                cx.theme().primary,
                cx.theme().primary.opacity(0.14),
                cx.theme().primary.opacity(0.32),
            ),
            EmptyStateTone::Success => (
                cx.theme().success,
                cx.theme().success.opacity(0.14),
                cx.theme().success.opacity(0.32),
            ),
            EmptyStateTone::Warning => (
                cx.theme().warning,
                cx.theme().warning.opacity(0.14),
                cx.theme().warning.opacity(0.35),
            ),
            EmptyStateTone::Danger => (
                cx.theme().danger,
                cx.theme().danger.opacity(0.14),
                cx.theme().danger.opacity(0.35),
            ),
        };
        let has_actions = self.action.is_some() || !self.secondary_actions.is_empty();
        let id = self.id;
        let anim_id = SharedString::from(format!("{id}-anim"));

        let card = match self.variant {
            EmptyStateVariant::Page => div()
                .id(id)
                .flex_1()
                .w_full()
                .min_h(px(240.0))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .px_6()
                .py_8()
                .child(
                    v_flex()
                        .max_w(px(460.0))
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .w(px(76.0))
                                .h(px(76.0))
                                .rounded(px(18.0))
                                .bg(icon_bg)
                                .border_1()
                                .border_color(icon_border)
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_color(icon_fg)
                                .child(Icon::new(self.icon).size(px(48.0))),
                        )
                        .when_some(self.status_label, |this, status| {
                            this.child(badge_pill(&status, icon_fg, icon_bg))
                        })
                        .child(
                            div()
                                .text_lg()
                                .font_semibold()
                                .text_color(cx.theme().foreground)
                                .text_center()
                                .child(self.title),
                        )
                        .child(
                            div()
                                .max_w(px(420.0))
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .text_center()
                                .child(self.description),
                        )
                        .when(has_actions, |this| {
                            this.child(
                                h_flex()
                                    .pt_1()
                                    .gap_2()
                                    .flex_wrap()
                                    .justify_center()
                                    .when_some(self.action, |row, act| row.child(act))
                                    .children(self.secondary_actions),
                            )
                        }),
                ),
            EmptyStateVariant::Compact => div()
                .id(id)
                .p_6()
                .w_full()
                .rounded(px(12.0))
                .bg(cx.theme().popover)
                .border_1()
                .border_color(cx.theme().border)
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .flex_wrap()
                        .gap_3()
                        .child(
                            h_flex()
                                .gap_3()
                                .items_center()
                                .flex_1()
                                .min_w(px(220.0))
                                .child(
                                    div()
                                        .w(px(44.0))
                                        .h(px(44.0))
                                        .flex_shrink_0()
                                        .rounded(px(10.0))
                                        .bg(icon_bg)
                                        .border_1()
                                        .border_color(icon_border)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_color(icon_fg)
                                        .child(Icon::new(self.icon).size(px(22.0))),
                                )
                                .child(
                                    v_flex()
                                        .gap_1()
                                        .flex_1()
                                        .min_w_0()
                                        .when_some(self.status_label, |col, status| {
                                            col.child(
                                                h_flex()
                                                    .child(badge_pill(&status, icon_fg, icon_bg)),
                                            )
                                        })
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_semibold()
                                                .text_color(cx.theme().foreground)
                                                .child(self.title),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(self.description),
                                        ),
                                ),
                        )
                        .when(has_actions, |this| {
                            this.child(
                                h_flex()
                                    .gap_2()
                                    .flex_wrap()
                                    .when_some(self.action, |row, act| row.child(act))
                                    .children(self.secondary_actions),
                            )
                        }),
                ),
        };

        animate_pop_in(anim_id, self.reduced_motion, card).into_any_element()
    }
}

/// Renders a compact pill badge (e.g., `FOSS`, `Portable`, `WinGet`).
pub fn badge_pill(label: &str, text_color: Hsla, bg_color: Hsla) -> Div {
    div()
        .px_2()
        .py(px(2.0))
        .rounded(px(6.0))
        .bg(bg_color)
        .text_color(text_color)
        .text_xs()
        .font_medium()
        .child(label.to_string())
}

/// Applies a crisp opacity settle on screen switches without delaying layout or blocking interaction.
pub fn animate_enter(
    id: impl Into<SharedString>,
    reduced_motion: bool,
    element: impl IntoElement + Styled + 'static,
) -> AnyElement {
    if reduced_motion {
        element.into_any_element()
    } else {
        EffectTransition::new(Duration::from_millis(65))
            .ease(ease_out_cubic)
            .fade(0.85, 1.0)
            .apply(element, id.into())
            .into_any_element()
    }
}

/// Applies a subtle fade + gentle vertical slide-in transition for dynamically appearing bars, banners, and modals.
pub fn animate_pop_in(
    id: impl Into<SharedString>,
    reduced_motion: bool,
    element: impl IntoElement + Styled + 'static,
) -> AnyElement {
    if reduced_motion {
        element.into_any_element()
    } else {
        EffectTransition::new(Duration::from_millis(140))
            .ease(ease_out_cubic)
            .slide_y(px(5.0), px(0.0))
            .fade(0.0, 1.0)
            .apply(element, id.into())
            .into_any_element()
    }
}

/// Applies subtle hover border and surface elevation to an interactive card or list row.
pub fn hover_card_div(id: impl Into<SharedString>, cx: &App) -> Stateful<Div> {
    selectable_hover_row(id, false, cx)
}

/// Applies subtle hover, press, and selection styling uniformly to list rows and selectable cards.
pub fn selectable_hover_row(
    id: impl Into<SharedString>,
    selected: bool,
    cx: &App,
) -> Stateful<Div> {
    let elevated = cx.theme().secondary;
    let primary = cx.theme().primary;
    div()
        .id(id.into())
        .bg(if selected {
            elevated
        } else {
            cx.theme().popover
        })
        .border_1()
        .border_color(if selected {
            primary.opacity(0.6)
        } else {
            cx.theme().border
        })
        .hover(move |s| {
            s.bg(if selected {
                elevated
            } else {
                elevated.opacity(0.7)
            })
            .border_color(primary.opacity(if selected { 0.8 } else { 0.55 }))
            .shadow_sm()
        })
        .active(move |s| s.opacity(0.95).border_color(primary.opacity(0.85)))
}

/// Theme-adaptive KPI summary card used in the 4-card header strip on Library, Updates, Startup, and Queue.
pub fn kpi_stat_card(
    label: &str,
    value: &str,
    subtitle: Option<&str>,
    accent: Option<Hsla>,
    action: Option<AnyElement>,
    footer: Option<AnyElement>,
    cx: &App,
) -> Div {
    let primary = cx.theme().primary;
    let val_color = accent.unwrap_or(cx.theme().foreground);
    v_flex()
        .flex_1()
        .min_w(px(160.0))
        .px_4()
        .py_3()
        .rounded(px(12.0))
        .justify_between()
        .gap_1p5()
        .bg(cx.theme().popover)
        .border_1()
        .border_color(cx.theme().border)
        .hover(move |s| s.border_color(primary.opacity(0.42)))
        .child(
            div()
                .text_xs()
                .font_medium()
                .text_color(cx.theme().muted_foreground)
                .truncate()
                .child(label.to_string()),
        )
        .child(
            h_flex()
                .w_full()
                .justify_between()
                .items_center()
                .gap_2()
                .child(
                    v_flex()
                        .min_w_0()
                        .gap_0p5()
                        .child(
                            div()
                                .text_lg()
                                .font_bold()
                                .text_color(val_color)
                                .truncate()
                                .child(value.to_string()),
                        )
                        .when_some(subtitle, |col, sub| {
                            col.child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .truncate()
                                    .child(sub.to_string()),
                            )
                        }),
                )
                .when_some(action, |row, el| row.child(el)),
        )
        .when_some(footer, |col, el| col.child(el))
}

/// Sleek theme-adaptive proportional segmented bar (for drive usage, enabled/disabled ratios, etc.).
pub fn segmented_bar(segments: &[(f32, Hsla)], height_px: f32, cx: &App) -> Div {
    let total: f32 = segments.iter().map(|(v, _)| (*v).max(0.0)).sum();
    let track = cx.theme().secondary.opacity(0.85);
    h_flex()
        .w_full()
        .h(px(height_px))
        .rounded_full()
        .overflow_hidden()
        .bg(track)
        .gap(px(1.5))
        .when(total > 0.0, |bar| {
            bar.children(segments.iter().filter(|(v, _)| *v > 0.0).map(|(v, color)| {
                let frac = (*v / total).max(0.03);
                div().h_full().w(relative(frac)).bg(*color)
            }))
        })
}

/// Outer container wrapping a column-header row and hairline-divided table rows.
pub fn table_shell(cx: &App) -> Div {
    v_flex()
        .w_full()
        .rounded(px(12.0))
        .bg(cx.theme().popover)
        .border_1()
        .border_color(cx.theme().border)
        .overflow_hidden()
}

/// Crisp column header strip sitting directly atop hairline-divided rows.
pub fn table_header_row(cx: &App) -> Div {
    h_flex()
        .w_full()
        .px_4()
        .py_2()
        .gap_3()
        .items_center()
        .bg(cx.theme().secondary.opacity(0.60))
        .border_b_1()
        .border_color(cx.theme().border)
        .text_xs()
        .font_semibold()
        .text_color(cx.theme().muted_foreground)
}

/// Fixed-width or flexible column header label with optional right alignment.
pub fn table_col_header(label: &str, width: Option<f32>, align_right: bool) -> Div {
    let d = div().text_xs().font_semibold().truncate();
    let d = if let Some(w) = width {
        d.w(px(w)).flex_shrink_0()
    } else {
        d.flex_1().min_w_0()
    };
    let d = if align_right { d.text_right() } else { d };
    d.child(label.to_string())
}

/// Seamless hairline-divided table row adapting cleanly to every light/dark/glass theme.
pub fn table_data_row(
    id: impl Into<SharedString>,
    selected: bool,
    is_odd: bool,
    cx: &App,
) -> Stateful<Div> {
    let base_bg = if selected {
        cx.theme().primary.opacity(0.12)
    } else if is_odd {
        cx.theme().secondary.opacity(0.16)
    } else {
        cx.theme().popover.opacity(0.0)
    };
    let hover_bg = if selected {
        cx.theme().primary.opacity(0.18)
    } else {
        cx.theme().secondary.opacity(0.52)
    };
    div()
        .id(id.into())
        .w_full()
        .bg(base_bg)
        .border_b_1()
        .border_color(cx.theme().border.opacity(0.65))
        .hover(move |s| s.bg(hover_bg))
}

/// Formats a count with proper singular/plural grammar (`1 app`, `2 apps`).
pub fn pluralize(count: usize, singular: &str, plural: &str) -> String {
    if count == 1 {
        format!("1 {singular}")
    } else {
        format!("{count} {plural}")
    }
}

/// Semantic theme-adaptive pill colors for package sources across Library and Updates tables.
pub fn ecosystem_badge_colors(
    source: PackageSourceKind,
    github_linked: bool,
    cx: &App,
) -> (Hsla, Hsla) {
    if github_linked && source == PackageSourceKind::Unknown {
        return (cx.theme().accent, cx.theme().accent.opacity(0.15));
    }
    match source {
        PackageSourceKind::Winget => (cx.theme().primary, cx.theme().primary.opacity(0.15)),
        PackageSourceKind::Scoop => (cx.theme().success, cx.theme().success.opacity(0.15)),
        PackageSourceKind::Chocolatey => (cx.theme().warning, cx.theme().warning.opacity(0.15)),
        PackageSourceKind::GitHub => (cx.theme().accent, cx.theme().accent.opacity(0.15)),
        PackageSourceKind::MsStore => (cx.theme().info, cx.theme().info.opacity(0.15)),
        PackageSourceKind::Unknown => (cx.theme().muted_foreground, cx.theme().secondary),
        _ => (cx.theme().accent, cx.theme().secondary),
    }
}

/// Reusable themed badge pill for table Source columns with optional subtle border.
pub fn ecosystem_pill(
    label: &str,
    source: PackageSourceKind,
    github_linked: bool,
    cx: &App,
) -> Div {
    let (fg, bg) = ecosystem_badge_colors(source, github_linked, cx);
    div()
        .px_2()
        .py(px(2.0))
        .rounded(px(6.0))
        .bg(bg)
        .border_1()
        .border_color(fg.opacity(0.28))
        .text_color(fg)
        .text_xs()
        .font_semibold()
        .truncate()
        .child(label.to_string())
}

/// Applies a pure opacity fade-in transition without altering layout coordinates.
pub fn animate_fade(
    id: impl Into<SharedString>,
    reduced_motion: bool,
    element: impl IntoElement + Styled + 'static,
) -> AnyElement {
    if reduced_motion {
        element.into_any_element()
    } else {
        EffectTransition::new(Duration::from_millis(140))
            .ease(ease_out_cubic)
            .fade(0.0, 1.0)
            .apply(element, id.into())
            .into_any_element()
    }
}

/// Formats a concise active status label for an ongoing `QueueTask`.
pub fn format_task_status_label(task: &QueueTask) -> String {
    if task.cancelling && task.status.is_active() {
        return "Cancelling...".to_string();
    }
    let verb = match task.kind {
        QueueTaskKind::Install | QueueTaskKind::Adopt => "Installing",
        QueueTaskKind::Update => "Updating",
        QueueTaskKind::Uninstall => "Uninstalling",
    };
    match task.status {
        QueueTaskStatus::Queued => "Queued".to_string(),
        QueueTaskStatus::Downloading if task.progress >= 1.0 => {
            format!("Downloading {:.0}%", task.progress)
        }
        QueueTaskStatus::Downloading => format!("{verb}..."),
        QueueTaskStatus::Installing if task.progress >= 1.0 => {
            format!("{verb} {:.0}%", task.progress)
        }
        QueueTaskStatus::Installing => format!("{verb}..."),
        QueueTaskStatus::Completed => "Completed".to_string(),
        QueueTaskStatus::Failed => "Failed".to_string(),
        QueueTaskStatus::Cancelled => "Cancelled".to_string(),
    }
}

/// Renders an inline active-task indicator pill with spinner.
pub fn active_task_pill(task: &QueueTask, cx: &App) -> Div {
    let color = match task.kind {
        QueueTaskKind::Uninstall => cx.theme().warning,
        _ => cx.theme().primary,
    };
    h_flex()
        .gap_1p5()
        .items_center()
        .px_2p5()
        .py_1()
        .rounded(px(8.0))
        .bg(color.opacity(0.16))
        .border_1()
        .border_color(color.opacity(0.32))
        .text_color(color)
        .text_xs()
        .font_semibold()
        .child(
            Spinner::new()
                .icon(IconName::LoaderCircle)
                .xsmall()
                .color(color),
        )
        .child(format_task_status_label(task))
}

/// Renders an inline loading / refreshing banner with an animated `Spinner`.
pub fn loading_banner(message: &str, cx: &App) -> Div {
    h_flex()
        .w_full()
        .items_center()
        .gap_2p5()
        .px_4()
        .py_2p5()
        .rounded(px(10.0))
        .bg(cx.theme().secondary)
        .border_1()
        .border_color(cx.theme().primary.opacity(0.3))
        .child(
            Spinner::new()
                .icon(IconName::LoaderCircle)
                .small()
                .color(cx.theme().primary),
        )
        .child(
            div()
                .text_xs()
                .font_medium()
                .text_color(cx.theme().foreground)
                .child(message.to_string()),
        )
}

/// Shared pulse period for synchronized skeleton loading placeholders.
const SKELETON_PULSE_DURATION: Duration = Duration::from_millis(1600);

fn skeleton_pulse_group(
    id: impl Into<SharedString>,
    reduced_motion: bool,
    content: impl IntoElement + Styled + 'static,
) -> AnyElement {
    if reduced_motion {
        content.into_any_element()
    } else {
        content
            .with_animation(
                id.into(),
                Animation::new(SKELETON_PULSE_DURATION)
                    .repeat_synced()
                    .with_easing(bounce(ease_in_out)),
                move |el, delta| el.opacity(1.0 - delta * 0.45),
            )
            .into_any_element()
    }
}

fn skeleton_bar(
    width: impl Into<Length> + Clone,
    height: Pixels,
    radius: Pixels,
    color: Hsla,
) -> Div {
    div()
        .w(width)
        .h(height)
        .rounded(radius)
        .bg(color)
        .flex_shrink_0()
}

/// Renders a responsive grid of animated app-card skeleton placeholders matching Discover/Browse cards.
pub fn skeleton_card_grid(
    id_prefix: &str,
    columns: u16,
    count: usize,
    compact: bool,
    reduced_motion: bool,
    cx: &App,
) -> Div {
    let bone = cx.theme().skeleton;
    let bone_soft = bone.opacity(0.65);
    let pad = if compact { 12.0 } else { 16.0 };
    let icon_sz = if compact { 40.0 } else { 48.0 };
    let card_h = if compact { 150.0 } else { 168.0 };
    let title_widths = [0.68_f32, 0.56, 0.74, 0.62];
    let pub_widths = [0.42_f32, 0.36, 0.48, 0.39];

    let cards = (0..count).map(|idx| {
        let tw = title_widths[idx % title_widths.len()];
        let pw = pub_widths[idx % pub_widths.len()];
        let inner = v_flex()
            .gap_3()
            .h_full()
            .justify_between()
            .child(
                h_flex()
                    .gap_3()
                    .items_start()
                    .child(skeleton_bar(px(icon_sz), px(icon_sz), px(10.0), bone))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1p5()
                            .pt_0p5()
                            .child(skeleton_bar(relative(tw), px(13.0), px(4.0), bone))
                            .child(skeleton_bar(relative(pw), px(10.0), px(4.0), bone_soft)),
                    )
                    .child(skeleton_bar(px(20.0), px(20.0), px(6.0), bone_soft)),
            )
            .child(
                v_flex()
                    .gap_1p5()
                    .child(skeleton_bar(relative(0.94), px(10.0), px(4.0), bone_soft))
                    .child(skeleton_bar(relative(0.70), px(10.0), px(4.0), bone_soft)),
            )
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .gap_2()
                    .child(
                        h_flex()
                            .gap_1p5()
                            .child(skeleton_bar(px(56.0), px(18.0), px(6.0), bone_soft))
                            .child(skeleton_bar(px(44.0), px(18.0), px(6.0), bone_soft)),
                    )
                    .child(skeleton_bar(px(64.0), px(26.0), px(8.0), bone)),
            );

        div()
            .min_h(px(card_h))
            .p(px(pad))
            .rounded(px(12.0))
            .bg(cx.theme().popover)
            .border_1()
            .border_color(cx.theme().border)
            .child(skeleton_pulse_group(
                format!("{id_prefix}-card-{idx}"),
                reduced_motion,
                inner,
            ))
    });

    div()
        .w_full()
        .grid()
        .grid_cols(columns.max(1))
        .gap_3()
        .children(cards)
}

/// Renders the initial Discover storefront skeleton (hero banner + two responsive card rails).
pub fn skeleton_discover_page(
    hero_cols: u16,
    rail_cols: u16,
    compact: bool,
    reduced_motion: bool,
    cx: &App,
) -> Div {
    let bone = cx.theme().skeleton;
    let bone_soft = bone.opacity(0.65);

    let hero_inner = v_flex()
        .h_full()
        .justify_between()
        .gap_4()
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(skeleton_bar(px(110.0), px(20.0), px(6.0), bone))
                .child(skeleton_bar(px(84.0), px(20.0), px(6.0), bone_soft)),
        )
        .child(
            v_flex()
                .gap_2()
                .child(skeleton_bar(relative(0.46), px(24.0), px(6.0), bone))
                .child(skeleton_bar(relative(0.68), px(12.0), px(4.0), bone_soft))
                .child(skeleton_bar(relative(0.52), px(12.0), px(4.0), bone_soft)),
        )
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .flex_wrap()
                .gap_3()
                .child(
                    h_flex()
                        .gap_2()
                        .children((0..4).map(|_| skeleton_bar(px(36.0), px(36.0), px(8.0), bone))),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .child(skeleton_bar(px(108.0), px(32.0), px(8.0), bone_soft))
                        .child(skeleton_bar(px(124.0), px(32.0), px(8.0), bone)),
                ),
        );

    let hero = div()
        .w_full()
        .min_h(px(230.0))
        .p_6()
        .rounded(px(16.0))
        .bg(cx.theme().secondary)
        .border_1()
        .border_color(cx.theme().border)
        .child(skeleton_pulse_group(
            "disc-skel-hero",
            reduced_motion,
            hero_inner,
        ));

    let section_title = |id: String, width: f32| {
        skeleton_pulse_group(
            id,
            reduced_motion,
            h_flex()
                .w_full()
                .justify_between()
                .items_center()
                .child(skeleton_bar(px(width), px(18.0), px(5.0), bone))
                .child(skeleton_bar(px(64.0), px(12.0), px(4.0), bone_soft)),
        )
    };

    v_flex()
        .gap_6()
        .w_full()
        .child(hero)
        .child(
            v_flex()
                .gap_3()
                .w_full()
                .child(section_title("disc-skel-h1".to_string(), 160.0))
                .child(skeleton_card_grid(
                    "disc-skel-daily",
                    hero_cols,
                    usize::from(hero_cols.max(1)),
                    compact,
                    reduced_motion,
                    cx,
                )),
        )
        .child(
            v_flex()
                .gap_3()
                .w_full()
                .child(section_title("disc-skel-h2".to_string(), 190.0))
                .child(skeleton_card_grid(
                    "disc-skel-rail",
                    rail_cols,
                    usize::from(rail_cols.max(1)),
                    compact,
                    reduced_motion,
                    cx,
                )),
        )
}

/// Renders a vertical stack of animated list-row skeleton placeholders for Library, Updates, and Startup.
pub fn skeleton_row_list(
    id_prefix: &str,
    count: usize,
    row_height: f32,
    reduced_motion: bool,
    cx: &App,
) -> Div {
    let bone = cx.theme().skeleton;
    let bone_soft = bone.opacity(0.65);
    let title_widths = [0.34_f32, 0.28, 0.40, 0.31];
    let sub_widths = [0.54_f32, 0.46, 0.60, 0.49];

    let rows = (0..count).map(|idx| {
        let tw = title_widths[idx % title_widths.len()];
        let sw = sub_widths[idx % sub_widths.len()];
        let inner = h_flex()
            .w_full()
            .justify_between()
            .items_center()
            .gap_3()
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap_3()
                    .child(skeleton_bar(px(36.0), px(36.0), px(9.0), bone))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1p5()
                            .child(skeleton_bar(relative(tw), px(13.0), px(4.0), bone))
                            .child(skeleton_bar(relative(sw), px(10.0), px(4.0), bone_soft)),
                    ),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .flex_shrink_0()
                    .child(skeleton_bar(px(58.0), px(20.0), px(6.0), bone_soft))
                    .child(skeleton_bar(px(72.0), px(28.0), px(8.0), bone)),
            );

        div()
            .w_full()
            .min_h(px(row_height))
            .px_4()
            .py_2p5()
            .rounded(px(10.0))
            .bg(cx.theme().popover)
            .border_1()
            .border_color(cx.theme().border)
            .flex()
            .items_center()
            .child(skeleton_pulse_group(
                format!("{id_prefix}-row-{idx}"),
                reduced_motion,
                inner,
            ))
    });

    v_flex().gap_2().w_full().children(rows)
}

/// Renders a section heading with optional right-aligned subtitle or count.
pub fn section_header(title: &str, subtitle: Option<&str>, cx: &App) -> Div {
    h_flex()
        .w_full()
        .justify_between()
        .items_baseline()
        .child(
            div()
                .text_lg()
                .font_semibold()
                .text_color(cx.theme().foreground)
                .child(title.to_string()),
        )
        .when_some(subtitle, |this, sub| {
            this.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(sub.to_string()),
            )
        })
}

/// Action triggered by clicking the smart action button on an AppCard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardAction {
    OpenDetail,
    Install,
    Update,
}

/// Renders a compact Star toggle button used for Favorites across Discover, Browse, Library, and Detail.
pub fn favorite_star_button(
    id: impl Into<SharedString>,
    favorited: bool,
    cx: &App,
    on_toggle: impl Fn(&mut Window, &mut App) + 'static,
) -> Button {
    let gold = cx.theme().warning;
    Button::new(id.into())
        .ghost()
        .xsmall()
        .label(if favorited { "★" } else { "☆" })
        .when(favorited, |b| b.text_color(gold))
        .tooltip(if favorited {
            "Remove from Favorites"
        } else {
            "Add to Favorites"
        })
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            on_toggle(window, cx);
        })
}

/// Renders a compact icon-only Share Link button that copies a smart HTTPS link
/// (`altair.gerstudio.com`) without triggering card navigation.
pub fn share_link_button(
    id: impl Into<SharedString>,
    share_url: String,
    tooltip: impl Into<SharedString>,
    on_copied: impl Fn(String, &mut Window, &mut App) + 'static,
) -> Button {
    let tip = tooltip.into();
    Button::new(id.into())
        .ghost()
        .xsmall()
        .icon(IconName::Link2)
        .tooltip(tip)
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            cx.write_to_clipboard(ClipboardItem::new_string(share_url.clone()));
            on_copied(share_url.clone(), window, cx);
        })
}

/// Renders an app catalog card with checkbox selection, favorite star, dynamic icon-only
/// smart Share Link button, primary action button, badges, and version.
#[allow(clippy::too_many_arguments)]
pub fn render_app_card_with_selection(
    id_prefix: &str,
    app: &CatalogApp,
    cached_icon: Option<&std::path::Path>,
    installed: Option<&InstalledApp>,
    active_task: Option<&QueueTask>,
    compact: bool,
    selected: bool,
    favorited: bool,
    localizer: &altair_core::Localizer,
    on_toggle_select: impl Fn(&mut Window, &mut App) + 'static,
    on_toggle_favorite: impl Fn(&mut Window, &mut App) + 'static,
    on_share: impl Fn(String, &mut Window, &mut App) + 'static,
    cx: &App,
    on_open_detail: impl Fn(&mut Window, &mut App) + 'static,
    on_action: impl Fn(CardAction, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let selection = Some((selected, on_toggle_select));
    let primary = cx.theme().primary;
    let accent = cx.theme().accent;
    let success = cx.theme().success;
    let muted_fg = cx.theme().muted_foreground;
    let is_selected = selection.as_ref().is_some_and(|(s, _)| *s);
    let surface = if is_selected {
        cx.theme().secondary
    } else {
        cx.theme().popover
    };
    let elevated = cx.theme().secondary;
    let border = if is_selected {
        primary.opacity(0.65)
    } else {
        cx.theme().border
    };

    let has_update = installed.is_some_and(|i| i.has_pending_update());
    let is_installed = installed.is_some();

    let (btn_label, action_kind, is_primary, is_success) = if has_update {
        ("action-update", CardAction::Update, true, false)
    } else if is_installed {
        ("action-installed", CardAction::OpenDetail, false, true)
    } else {
        ("action-get", CardAction::Install, true, false)
    };

    let pad = if compact { 12.0 } else { 16.0 };
    let slug_for_chk = app.slug.clone();

    div()
        .id(SharedString::from(format!("{id_prefix}-card-{}", app.slug)))
        .p(px(pad))
        .rounded(px(12.0))
        .bg(surface)
        .border_1()
        .border_color(border)
        .cursor_pointer()
        .hover(move |s| {
            s.bg(elevated)
                .border_color(primary.opacity(0.58))
                .shadow_md()
        })
        .active(move |s| {
            s.bg(elevated.opacity(0.92))
                .border_color(primary.opacity(0.82))
                .shadow_sm()
        })
        .tooltip({
            let nm = app.name.clone();
            move |window, cx| Tooltip::new(format!("Open {nm} details")).build(window, cx)
        })
        .on_click(move |_, window, cx| on_open_detail(window, cx))
        .child(
            v_flex()
                .gap_3()
                .child(
                    h_flex()
                        .gap_3()
                        .items_start()
                        .when_some(selection, |this, (checked, on_toggle)| {
                            this.child(
                                Button::new(SharedString::from(format!(
                                    "{id_prefix}-chk-{slug_for_chk}"
                                )))
                                .ghost()
                                .xsmall()
                                .icon(if checked {
                                    IconName::Check
                                } else {
                                    IconName::Square
                                })
                                .tooltip(if checked {
                                    "Deselect from batch selection"
                                } else {
                                    "Select for batch install or pack creation"
                                })
                                .on_click(
                                    move |_, window, cx| {
                                        cx.stop_propagation();
                                        on_toggle(window, cx);
                                    },
                                ),
                            )
                        })
                        .child(app_squircle_icon_with_cache(
                            app,
                            cached_icon,
                            if compact { 40.0 } else { 48.0 },
                        ))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_semibold()
                                        .text_color(cx.theme().foreground)
                                        .truncate()
                                        .child(app.name.clone()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(muted_fg)
                                        .truncate()
                                        .child(app.publisher.clone()),
                                ),
                        )
                        .child(favorite_star_button(
                            format!("{id_prefix}-fav-{}", app.slug),
                            favorited,
                            cx,
                            on_toggle_favorite,
                        ))
                        .child(if let Some(task) = active_task {
                            active_task_pill(task, cx).into_any_element()
                        } else {
                            let btn = Button::new(SharedString::from(format!(
                                "{id_prefix}-btn-{}",
                                app.slug
                            )))
                            .small()
                            .label(localizer.t(btn_label))
                            .tooltip(match action_kind {
                                CardAction::Update => "Queue update for this installed app",
                                CardAction::Install => "Queue silent install for this app",
                                CardAction::OpenDetail => "View details, launch, or manage options",
                            });
                            let btn = if is_primary {
                                btn.primary()
                            } else if is_success {
                                btn.success().outline()
                            } else {
                                btn.outline()
                            };
                            btn.on_click(move |_, window, cx| {
                                cx.stop_propagation();
                                on_action(action_kind, window, cx);
                            })
                            .into_any_element()
                        }),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(muted_fg)
                        .overflow_hidden()
                        .h(px(32.0))
                        .child(app.summary.clone()),
                )
                .when_some(active_task, |this, task| {
                    this.child(
                        Progress::new(SharedString::from(format!("{id_prefix}-prog-{}", app.slug)))
                            .loading(task.progress <= 0.5)
                            .value(task.progress),
                    )
                })
                .child(
                    h_flex()
                        .gap_1p5()
                        .overflow_hidden()
                        .h(px(22.0))
                        .items_center()
                        .when(app.has_badge(BadgeKind::Foss), |this| {
                            this.child(badge_pill("FOSS", success, success.opacity(0.14)))
                        })
                        .when(app.sources.portable_available, |this| {
                            this.child(badge_pill("Portable", accent, accent.opacity(0.14)))
                        })
                        .when(app.sources.winget.is_some(), |this| {
                            this.child(badge_pill("WinGet", muted_fg, elevated))
                        })
                        .child(
                            h_flex()
                                .ml_auto()
                                .gap_1()
                                .items_center()
                                .flex_shrink_0()
                                .when(!app.version.is_empty(), |r| {
                                    r.child(
                                        div()
                                            .text_xs()
                                            .text_color(muted_fg)
                                            .child(format!("v{}", app.version)),
                                    )
                                })
                                .when_some(altair_core::build_smart_share_url(app), |r, url| {
                                    r.child(share_link_button(
                                        format!("{id_prefix}-share-{}", app.slug),
                                        url,
                                        localizer.t("share-tooltip-smart"),
                                        on_share,
                                    ))
                                }),
                        ),
                ),
        )
}

/// Renders a simple Lucide icon + label filter chip button with subtle hover accent feedback.
pub fn filter_chip(
    id: &str,
    label: &str,
    active: bool,
    icon: Option<IconName>,
    cx: &App,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    filter_chip_with_hint(id, label, active, icon, None, cx, on_click)
}

/// Renders a filter chip with an optional hover tooltip explaining what it filters or triggers.
pub fn filter_chip_with_hint(
    id: &str,
    label: &str,
    active: bool,
    icon: Option<IconName>,
    hint: Option<&str>,
    cx: &App,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let primary = cx.theme().primary;
    let primary_fg = cx.theme().primary_foreground;
    let elevated = cx.theme().secondary;
    let fg = cx.theme().foreground;
    let border = cx.theme().border;
    let hint_owned = hint.map(SharedString::from);

    div()
        .id(SharedString::from(id.to_string()))
        .px_3()
        .py_1p5()
        .rounded_full()
        .cursor_pointer()
        .border_1()
        .border_color(if active { primary } else { border })
        .bg(if active { primary } else { elevated })
        .when(active, |b| b.shadow_sm())
        .text_color(if active { primary_fg } else { fg })
        .text_xs()
        .font_medium()
        .hover(move |s| {
            s.bg(if active {
                primary.opacity(0.9)
            } else {
                elevated.opacity(0.82)
            })
            .border_color(primary.opacity(if active { 1.0 } else { 0.65 }))
            .shadow_sm()
        })
        .active(move |s| s.opacity(0.84))
        .when_some(hint_owned, |this, text| {
            this.tooltip(move |window, cx| Tooltip::new(text.clone()).build(window, cx))
        })
        .on_click(move |_, window, cx| on_click(window, cx))
        .child(
            h_flex()
                .gap_1p5()
                .items_center()
                .when_some(icon, |this, ic| this.child(Icon::new(ic).small()))
                .child(label.to_string()),
        )
}

#[cfg(test)]
mod tests {
    use super::{SmoothScrollAnimState, name_monogram_and_bucket};
    use std::time::{Duration, Instant};

    #[test]
    fn smooth_scroll_state_recovers_from_passthrough_and_stale_frame() {
        let mut st = SmoothScrollAnimState {
            target_y: Some(-240.0),
            last_step_y: Some(-120.0),
            last_max_scroll: Some(800.0),
            last_frame_at: Some(Instant::now()),
            animating: true,
            anim_gen: 1,
        };
        st.reset();
        assert!(!st.animating);
        assert!(st.target_y.is_none());
        assert_eq!(st.anim_gen, 2);

        st.animating = true;
        st.target_y = Some(-300.0);
        st.last_frame_at = Some(Instant::now() - Duration::from_millis(250));
        assert!(st.recover_if_stale(Duration::from_millis(120)));
        assert!(!st.animating);
        assert_eq!(st.anim_gen, 3);
    }

    #[test]
    fn monogram_extracts_initials_and_stable_bucket() {
        let (m1, b1) = name_monogram_and_bucket("Visual Studio Code");
        let (m2, b2) = name_monogram_and_bucket("Visual Studio Code");
        assert_eq!(m1, "VS");
        assert_eq!(m1, m2);
        assert_eq!(b1, b2);

        let (single, _) = name_monogram_and_bucket("7zip");
        assert_eq!(single, "7Z");

        let (empty, _) = name_monogram_and_bucket("   ");
        assert_eq!(empty, "A");
    }
}
