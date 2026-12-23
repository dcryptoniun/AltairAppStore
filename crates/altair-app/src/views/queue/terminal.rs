use altair_core::QueueTask;
use gpui_kit::component::{ActiveTheme as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub(super) fn collect_filtered_queue_lines(
    queue: &[QueueTask],
    task_filter: Option<u64>,
    active_only: bool,
) -> Vec<String> {
    // Sort chronologically with inactive/completed tasks above active tasks so newly started
    // tasks always append at the bottom where Smart Auto-Scroll keeps the viewport anchored.
    let mut ordered: Vec<&QueueTask> = queue
        .iter()
        .filter(|t| task_filter.is_none_or(|target_id| t.id == target_id))
        .filter(|t| !active_only || t.status.is_active())
        .collect();
    ordered.sort_by_key(|t| (t.status.is_active(), t.id));

    let mut out = Vec::new();
    for t in ordered {
        out.push(format!(
            "=== [{}] {} ({}) ===",
            t.kind.label(),
            t.app_name,
            t.package_id
        ));
        for line in &t.logs {
            out.push(line.clone());
        }
    }
    out
}

pub(super) fn build_queue_terminal_full_logs(
    queue: &[QueueTask],
    task_filter: Option<u64>,
    active_only: bool,
) -> String {
    collect_filtered_queue_lines(queue, task_filter, active_only).join("\n")
}

pub(super) fn build_queue_terminal_display_lines(
    queue: &[QueueTask],
    task_filter: Option<u64>,
    active_only: bool,
    max_lines: usize,
) -> (Vec<String>, usize, usize) {
    let lines = collect_filtered_queue_lines(queue, task_filter, active_only);
    let total = lines.len();
    let char_len: usize = lines.iter().map(|s| s.len() + 1).sum();
    if total <= max_lines {
        return (lines, total, char_len);
    }
    let omitted = total - max_lines;
    let mut displayed = Vec::with_capacity(max_lines + 1);
    displayed.push(format!(
        "... ({omitted} earlier lines omitted in view — click Copy Log for full output) ..."
    ));
    displayed.extend(lines.into_iter().skip(omitted));
    (displayed, total, char_len)
}

pub(super) fn render_terminal_line(line: &str, cx: &App) -> Div {
    let is_section = line.starts_with("=== [");
    let lower = line.to_ascii_lowercase();
    let color = if is_section {
        cx.theme().accent
    } else if line.starts_with("... (") {
        cx.theme().muted_foreground
    } else if lower.contains("error")
        || lower.contains("failed")
        || lower.contains("timed out")
        || lower.contains("0x8a15")
    {
        cx.theme().danger
    } else if lower.contains("warning")
        || lower.contains("retry")
        || lower.contains("fallback")
        || lower.contains("paused")
        || lower.contains("skip")
    {
        cx.theme().warning
    } else if lower.contains("completed")
        || lower.contains("succeeded")
        || lower.contains("successfully installed")
        || lower.contains("verified")
    {
        cx.theme().success
    } else {
        rgba(0xCBD5_E1FF).into()
    };

    div()
        .w_full()
        .when(is_section, |d| d.pt_1().font_semibold())
        .text_color(color)
        .child(line.to_string())
}
