use altair_core::QueueTask;
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

#[derive(Debug, Clone)]
pub(super) struct ConsoleFilterOptions<'a> {
    pub task_filter: Option<u64>,
    pub active_only: bool,
    pub errors_only: bool,
    pub search_query: &'a str,
}

impl<'a> ConsoleFilterOptions<'a> {
    #[cfg(test)]
    pub(super) fn simple(task_filter: Option<u64>, active_only: bool) -> Self {
        Self {
            task_filter,
            active_only,
            errors_only: false,
            search_query: "",
        }
    }
}

pub(super) fn collect_filtered_console_lines(
    tasks: &[QueueTask],
    opts: &ConsoleFilterOptions<'_>,
) -> Vec<String> {
    // Sort chronologically with inactive/completed tasks above active tasks so newly started
    // tasks always append at the bottom where Follow keeps the viewport anchored.
    let mut ordered: Vec<&QueueTask> = tasks
        .iter()
        .filter(|t| opts.task_filter.is_none_or(|target_id| t.id == target_id))
        .filter(|t| !opts.active_only || t.status.is_active())
        .collect();
    ordered.sort_by_key(|t| (t.status.is_active(), t.id));

    let needle = opts.search_query.trim().to_ascii_lowercase();
    let has_needle = !needle.is_empty();

    let mut out = Vec::new();
    for t in ordered {
        let mut task_lines: Vec<&str> = Vec::new();
        for line in &t.logs {
            if opts.errors_only && !is_error_or_warning_line(line) {
                continue;
            }
            if has_needle && !line.to_ascii_lowercase().contains(&needle) {
                continue;
            }
            task_lines.push(line.as_str());
        }
        // Always show header when unfiltered, or when at least one line matched.
        if (!opts.errors_only && !has_needle) || !task_lines.is_empty() {
            out.push(format!(
                "=== [{}] {} ({}) ===",
                t.kind.label(),
                t.app_name,
                t.package_id
            ));
            for line in task_lines {
                out.push(line.to_string());
            }
        }
    }
    out
}

#[cfg(test)]
pub(super) fn collect_filtered_queue_lines(
    queue: &[QueueTask],
    task_filter: Option<u64>,
    active_only: bool,
) -> Vec<String> {
    collect_filtered_console_lines(
        queue,
        &ConsoleFilterOptions::simple(task_filter, active_only),
    )
}

pub(super) fn build_queue_terminal_full_logs(
    tasks: &[QueueTask],
    opts: &ConsoleFilterOptions<'_>,
) -> String {
    collect_filtered_console_lines(tasks, opts).join("\n")
}

pub(super) fn build_queue_terminal_display_lines(
    tasks: &[QueueTask],
    opts: &ConsoleFilterOptions<'_>,
    max_lines: usize,
) -> (Vec<String>, usize, usize) {
    let lines = collect_filtered_console_lines(tasks, opts);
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

pub(super) fn is_error_or_warning_line(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    lower.contains("error")
        || lower.contains("failed")
        || lower.contains("timed out")
        || lower.contains("0x8a15")
        || lower.contains("warning")
        || lower.contains("denied")
        || lower.contains("exception")
        || lower.contains("exit code")
        || lower.contains("shortcut-guard")
}

/// Splits an optional leading `[HH:MM:SS] ` timestamp from the line body.
pub(super) fn split_timestamp_prefix(line: &str) -> (Option<&str>, &str) {
    let b = line.as_bytes();
    if b.len() >= 11
        && b[0] == b'['
        && b[1].is_ascii_digit()
        && b[2].is_ascii_digit()
        && b[3] == b':'
        && b[4].is_ascii_digit()
        && b[5].is_ascii_digit()
        && b[6] == b':'
        && b[7].is_ascii_digit()
        && b[8].is_ascii_digit()
        && b[9] == b']'
        && b[10] == b' '
    {
        (Some(&line[1..9]), &line[11..])
    } else {
        (None, line)
    }
}

pub(super) fn render_terminal_line(line: &str, cx: &App) -> Div {
    let (timestamp, body) = split_timestamp_prefix(line);
    let is_section = body.starts_with("=== [");
    let lower = body.to_ascii_lowercase();
    let color = if is_section {
        cx.theme().accent
    } else if body.starts_with("... (") {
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
        || lower.contains("shortcut-guard")
    {
        cx.theme().warning
    } else if lower.contains("completed")
        || lower.contains("succeeded")
        || lower.contains("successfully installed")
        || lower.contains("verified")
    {
        cx.theme().success
    } else {
        cx.theme().foreground.opacity(0.86)
    };

    h_flex()
        .w_full()
        .items_start()
        .gap_2()
        .when(is_section, |d| d.pt_1p5().font_semibold())
        .when_some(timestamp, |d, ts| {
            d.child(
                div()
                    .flex_shrink_0()
                    .text_color(cx.theme().muted_foreground.opacity(0.68))
                    .child(ts.to_string()),
            )
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_color(color)
                .child(body.to_string()),
        )
}
