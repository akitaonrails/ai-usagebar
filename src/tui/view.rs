//! TUI rendering — Bubble Tea-style shell + vendor detail card + footer.

use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui_bubbletea_components::{Help, KeyBinding, ListItem, SelectList};

use crate::format::local_time_hms;
use crate::tui::app::TabId;
use crate::tui::app::TabSource;
use crate::tui::app::TabState;
use crate::tui::app::{App, FooterAction, NavTarget};
use crate::tui::panels;
use crate::tui::style::{bubble_theme, color, severity_color};
use crate::vendor::VendorId;

const WIDE_LAYOUT_MIN_WIDTH: u16 = 86;
const SIDEBAR_WIDTH: u16 = 28;
const FOOTER_SEPARATOR_WIDTH: u16 = 3;

#[derive(Clone, Copy)]
struct FooterBinding {
    action: Option<FooterAction>,
    key: &'static str,
    description: &'static str,
}

impl FooterBinding {
    fn width(self) -> u16 {
        (crate::display::text_width(self.key) as u16)
            .saturating_add(1)
            .saturating_add(crate::display::text_width(self.description) as u16)
    }
}

pub fn draw(f: &mut Frame, app: &mut App) {
    // Hit targets are rebuilt every frame: a rect from an earlier layout
    // would otherwise win first-match hit-testing after a scroll, resize or
    // focus change. The nav/footer draws assign theirs; settings::render
    // appends to settings_rows.
    {
        let mut hit = app.hit.borrow_mut();
        hit.nav_entries.clear();
        hit.footer_actions.clear();
        hit.settings_rows.clear();
    }
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // header
            Constraint::Min(1),    // nav + active panel
            Constraint::Length(1), // footer
        ])
        .split(f.area());

    draw_header(f, app, chunks[0]);
    draw_body(f, app, chunks[1]);
    draw_footer(f, app, chunks[2]);

    // Settings still floats on top of everything. render() scrolls the
    // overlay body to follow focus, which needs the mutable state.
    let mut hit = app.hit.borrow_mut();

    if app.settings.is_some() {
        let theme = app.theme.clone();
        if let Some(s) = app.settings.as_mut() {
            crate::tui::settings::render(f, f.area(), s, &theme, &mut hit.settings_rows);
        }
    }
}

/// The dashboard body, plus the context view docked into it when open: `full`
/// takes it over, `split` sits beside it, `bottom` sits below it.
fn draw_body(f: &mut Frame, app: &App, area: Rect) {
    use crate::config::ContextLayout;
    use crate::tui::context;

    let Some(state) = &app.context else {
        draw_main(f, app, area);
        return;
    };
    match state.layout {
        ContextLayout::Full => context::render(f, area, state, &app.theme),
        ContextLayout::Split => {
            let cols = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
                .split(area);
            draw_main(f, app, cols[0]);
            context::render(f, cols[1], state, &app.theme);
        }
        ContextLayout::Bottom => {
            let rows = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
                .split(area);
            draw_main(f, app, rows[0]);
            context::render(f, rows[1], state, &app.theme);
        }
    }
}

fn vendor_label(id: VendorId) -> &'static str {
    // The wide label adds product context for Z.AI; all canonical names live
    // on VendorId so new providers do not require another copied match table.
    if id == VendorId::Zai {
        "GLM (Z.AI)"
    } else {
        id.display_name()
    }
}

/// The source's own name: the wide vendor label for a built-in, the
/// configured `name` for a custom provider.
fn source_label(tab: &TabId) -> &str {
    match &tab.source {
        TabSource::Builtin(vendor) => vendor_label(*vendor),
        TabSource::Custom { name, .. } => name,
    }
}

/// The source's compact name: the canonical vendor name for a built-in, the
/// configured `short_name` for a custom provider.
fn compact_source_label(tab: &TabId) -> &str {
    match &tab.source {
        TabSource::Builtin(vendor) => vendor.display_name(),
        TabSource::Custom { short_name, .. } => short_name,
    }
}

/// The account name a tab shows after its source: its own label for a named
/// account, or `[anthropic] default_label` for the unnamed Claude account when
/// that is set (display only; the tab's identity stays `account: None`).
fn shown_account<'a>(tab: &'a TabId, default_label: Option<&'a str>) -> Option<&'a str> {
    match (&tab.account, &tab.source) {
        (Some(acct), _) => Some(acct),
        (None, TabSource::Builtin(VendorId::Anthropic)) => default_label
            .map(str::trim)
            .filter(|label| !label.is_empty()),
        (None, _) => None,
    }
}

/// Tab label for the header/sidebar/detail title. A named account appends its
/// label, e.g. `Claude · work` or `OpenRouter · personal`.
fn tab_label(tab: &TabId, default_label: Option<&str>) -> String {
    let label = match shown_account(tab, default_label) {
        Some(acct) => format!("{} · {}", source_label(tab), acct),
        None => source_label(tab).to_string(),
    };
    crate::display::sanitize_untrusted_field(&label)
}

/// Compact variant for the narrow top-nav strip.
fn compact_tab_label(tab: &TabId, default_label: Option<&str>) -> String {
    let label = match shown_account(tab, default_label) {
        Some(acct) => format!("{} · {}", compact_source_label(tab), acct),
        None => compact_source_label(tab).to_string(),
    };
    crate::display::sanitize_untrusted_field(&label)
}

/// The colour the status page itself gives the flagged status: yellow for
/// degraded performance, orange for a partial outage, red for a major outage,
/// blue for maintenance.
fn incident_fg(
    app_theme: &crate::theme::Theme,
    theme: &ratatui_bubbletea_theme::BubbleTheme,
    incident: &crate::incident::IncidentBanner,
) -> ratatui::style::Color {
    match incident.severity.as_str() {
        "major_outage" => theme.palette.error,
        "partial_outage" => {
            crate::tui::style::color(&app_theme.orange).unwrap_or(theme.palette.error)
        }
        "under_maintenance" => {
            crate::tui::style::color(&app_theme.blue).unwrap_or(theme.palette.focused_border)
        }
        _ => theme.palette.warning,
    }
}

/// `label` with the mark a provider carries while its status page flags
/// something, so the signal does not rest on the colour alone.
fn with_incident_mark(label: String, incident: Option<&crate::incident::IncidentBanner>) -> String {
    match incident {
        Some(_) => format!("{label} ▲"),
        None => label,
    }
}

fn draw_header(f: &mut Frame, app: &App, area: Rect) {
    let theme = bubble_theme(&app.theme);
    let block = theme.titled_block(" ai-usagebar ");
    let inner = block.inner(area);
    f.render_widget(block, area);

    let active = if app.overview {
        "Overview".to_string()
    } else {
        app.active_tab_id()
            .map(|tab| tab_label(tab, app.anthropic_default_label.as_deref()))
            .unwrap_or_else(|| "no vendor".to_string())
    };
    let line = Line::from(vec![
        theme.accent(format!(" {active}")),
        theme.muted(" · "),
        theme.span(format!("{} tabs", app.tabs_meta.len())),
        theme.muted(" · "),
        theme.muted(header_refresh_text(app)),
    ]);
    f.render_widget(Paragraph::new(line), inner);
}

/// The header's refresh stamp, read from the ACTIVE tab's own `fetched_at`.
///
/// This used to be a single `App::last_refresh` bumped by whichever vendor
/// finished last, so a tab that was still loading — or had failed minutes ago —
/// advertised a sibling's success as its own. A tab with no landed response has
/// no time to show, so it gets the same `—` the panels use for an unknown
/// fetched-at rather than a borrowed or invented one.
fn header_refresh_text(app: &App) -> String {
    let fetched_at = match app.tabs.get(app.active) {
        Some(TabState::Ready(ready)) => ready.fetched_at,
        _ => None,
    };
    match fetched_at {
        Some(at) => format!("last refresh {}", local_time_hms(at)),
        None => "last refresh —".to_string(),
    }
}

fn draw_main(f: &mut Frame, app: &App, area: Rect) {
    use crate::config::VendorBoxStyle;

    match app.vendor_box {
        VendorBoxStyle::Sidebar => {
            if area.width >= WIDE_LAYOUT_MIN_WIDTH {
                let chunks = Layout::default()
                    .direction(Direction::Horizontal)
                    .constraints([Constraint::Length(SIDEBAR_WIDTH), Constraint::Min(1)])
                    .split(area);
                draw_sidebar(f, app, chunks[0]);
                draw_detail(f, app, chunks[1]);
            } else {
                let chunks = Layout::default()
                    .direction(Direction::Vertical)
                    .constraints([Constraint::Length(3), Constraint::Min(1)])
                    .split(area);
                draw_top_nav(f, app, chunks[0]);
                draw_detail(f, app, chunks[1]);
            }
        }
        VendorBoxStyle::Navbar => {
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Length(3), Constraint::Min(1)])
                .split(area);
            draw_top_nav(f, app, chunks[0]);
            draw_detail(f, app, chunks[1]);
        }
        VendorBoxStyle::None => {
            draw_detail(f, app, area);
        }
    }
}

fn draw_sidebar(f: &mut Frame, app: &App, area: Rect) {
    let theme = bubble_theme(&app.theme);
    let block = theme
        .titled_block(" vendors ")
        .border_style(theme.focused_border);
    let inner = block.inner(area);
    f.render_widget(block, area);

    // The Overview is the virtual first entry, before the per-vendor tabs.
    let selected = if app.overview { 0 } else { app.active + 1 };
    let start = (selected + 1).saturating_sub(usize::from(inner.height));
    let mut items = Vec::new();
    let mut hits = Vec::new();
    let mut incident_rows = Vec::new();
    for (row, entry) in (0..=app.tabs_meta.len())
        .skip(start)
        .take(usize::from(inner.height))
        .enumerate()
    {
        let y = inner.y + row as u16;
        let (item, target) = if entry == 0 {
            (
                ListItem::new("Overview").description("all vendors"),
                NavTarget::Overview,
            )
        } else {
            let index = entry - 1;
            let incident = app.tab_incident(index);
            let label = with_incident_mark(
                tab_label(
                    &app.tabs_meta[index],
                    app.anthropic_default_label.as_deref(),
                ),
                incident,
            );
            if let Some(incident) = incident {
                let columns =
                    (crate::display::text_width(&label) + 2).min(usize::from(inner.width));
                incident_rows.push((y, columns as u16, incident_fg(&app.theme, &theme, incident)));
            }
            (
                ListItem::new(label).description(tab_status(
                    app.tabs.get(index),
                    app.tab_is_refreshing(index),
                )),
                NavTarget::Tab(index),
            )
        };
        items.push(item);
        hits.push((target, Rect::new(inner.x, y, inner.width, 1)));
    }
    let mut list = SelectList::new(items).theme(theme);
    list.select(Some(selected.saturating_sub(start)));
    f.render_widget(&list, inner);

    let buffer = f.buffer_mut();
    for (y, columns, fg) in incident_rows {
        for x in inner.x..inner.x + columns {
            buffer[(x, y)].set_fg(fg);
        }
    }
    app.hit.borrow_mut().nav_entries = hits;
}

fn draw_top_nav(f: &mut Frame, app: &App, area: Rect) {
    let theme = bubble_theme(&app.theme);
    let block = theme
        .titled_block(" vendors ")
        .border_style(theme.focused_border);
    let inner = block.inner(area);
    f.render_widget(block, area);

    // Entry list drives both the rendered spans and the mouse hit rects, so a
    // label/order change can never desync the two.
    let mut entries: Vec<(
        NavTarget,
        String,
        bool,
        Option<&crate::incident::IncidentBanner>,
    )> = vec![(
        NavTarget::Overview,
        "Overview".to_string(),
        app.overview,
        None,
    )];
    for (index, tab) in app.tabs_meta.iter().enumerate() {
        let selected = !app.overview && index == app.active;
        let inc = app.tab_incident(index);
        entries.push((
            NavTarget::Tab(index),
            with_incident_mark(
                compact_tab_label(tab, app.anthropic_default_label.as_deref()),
                inc,
            ),
            selected,
            inc,
        ));
    }

    // Keep the active entry visible when the strip cannot fit every provider.
    let selected = entries.iter().position(|entry| entry.2).unwrap_or(0);
    let available = usize::from(inner.width.saturating_sub(1));
    let mut width = crate::display::text_width(&entries[selected].1) + 2;
    let mut start = selected;
    while start > 0 {
        let previous = crate::display::text_width(&entries[start - 1].1) + 4;
        if width + previous > available {
            break;
        }
        width += previous;
        start -= 1;
    }
    let mut spans = vec![theme.muted(" ")];
    let mut hits: Vec<(NavTarget, ratatui::layout::Rect)> = Vec::new();
    let mut x = inner.x.saturating_add(1); // after the leading muted space
    let mut first = true;
    for (target, label, selected, inc) in entries.into_iter().skip(start) {
        // Column width, not character count: a CJK glyph is two cells and a
        // combining mark is zero, so a char count misplaces every later rect.
        let entry_width = crate::display::text_width(&label).saturating_add(2);
        if !first {
            spans.push(theme.muted("  "));
            x = x.saturating_add(2);
        }
        if x >= inner.right() || inner.height == 0 {
            break;
        }
        let visible_width = entry_width.min(usize::from(inner.right() - x)) as u16;
        let marker = if selected {
            theme.symbols.selected
        } else {
            theme.symbols.bullet
        };
        let marker_style = if selected { theme.accent } else { theme.muted };
        let base_style = if selected { theme.selected } else { theme.text };
        let label_style = match inc {
            Some(incident) => base_style.fg(incident_fg(&app.theme, &theme, incident)),
            None => base_style,
        };
        spans.push(Span::styled(marker, marker_style));
        spans.push(theme.span(" "));
        spans.push(Span::styled(label, label_style));
        // Marker + gap + label is the clickable region (symbols are one cell).
        hits.push((
            target,
            ratatui::layout::Rect::new(x, inner.y, visible_width, inner.height),
        ));
        x += visible_width;
        first = false;
    }
    f.render_widget(Paragraph::new(Line::from(spans)), inner);
    app.hit.borrow_mut().nav_entries = hits;
}

fn draw_detail(f: &mut Frame, app: &App, area: Rect) {
    let theme = bubble_theme(&app.theme);
    let title = if app.overview {
        " Overview ".to_string()
    } else {
        app.active_tab_id()
            .map(|tab| {
                let refreshing = if app.is_refreshing(tab) { " ↻" } else { "" };
                let label = with_incident_mark(
                    tab_label(tab, app.anthropic_default_label.as_deref()),
                    app.tab_incident(app.active),
                );
                format!(" {label}{refreshing} ")
            })
            .unwrap_or_else(|| " details ".to_string())
    };
    let block = theme.titled_block(title);
    let inner = block.inner(area);
    f.render_widget(block, area);

    // With no tab at all there is no detail to draw either; the Overview is
    // the view that says why and where to fix it.
    if app.overview || app.tabs_meta.is_empty() {
        draw_overview(f, app, inner);
        return;
    }

    let Some(tab) = app.tabs.get(app.active) else {
        return;
    };
    let body_area = if let Some(inc) = app.tab_incident(app.active)
        && inner.height >= 3
    {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(2), Constraint::Min(1)])
            .split(inner);
        let fg = incident_fg(&app.theme, &theme, inc);
        // The status page's own words: sanitized here, where they are drawn,
        // whoever built the banner.
        let title = crate::display::sanitize_untrusted_line(&inc.title);
        let url = crate::display::sanitize_untrusted_line(&inc.url);
        let banner = Line::from(vec![
            Span::styled(format!("  ▲ Incident: {title}"), Style::default().fg(fg)),
            theme.muted(format!(" ({url})")),
        ]);
        f.render_widget(Paragraph::new(banner), chunks[0]);
        chunks[1]
    } else {
        inner
    };
    let sections = panels::sections_for(tab, chrono::Utc::now(), 5);
    panels::render(f, body_area, &app.theme, &sections);
}

/// Render the Overview: one compact row per configured vendor — its name, a
/// plan/tier sub-label, and its key metric cells colored by severity.
/// Width of the per-row mini bar in the Overview (cells).
const OVERVIEW_BAR_W: usize = 12;

fn draw_overview(f: &mut Frame, app: &App, area: Rect) {
    let theme = bubble_theme(&app.theme);
    let idxs = app.overview_tabs();
    if idxs.is_empty() {
        // No tab at all is every provider turned off (a config edited while
        // the TUI runs) or every account named in `[ui] hidden_accounts`. The
        // line holds for both, and Settings is where either is turned on
        // again; no tab *listed* is `overview_vendors` naming none of them.
        let message = if app.tabs_meta.is_empty() {
            "  Nothing to show. Press s to turn a provider or account on in Settings."
        } else {
            "  No vendors to summarize."
        };
        f.render_widget(Paragraph::new(Line::from(theme.muted(message))), area);
        return;
    }
    const EXTRA_TOTALS_LABEL: &str = "Claude extra";
    let totals = panels::extra_usage_totals(idxs.iter().filter_map(|&i| match app.tabs.get(i) {
        Some(TabState::Ready(ready)) => Some(&ready.snapshot),
        _ => None,
    }));
    // Left-align the metric columns by padding the vendor-name column to the
    // widest name (bounded so one long account label can't blow out the layout).
    let name_w = idxs
        .iter()
        .map(|&i| {
            crate::display::text_width(&with_incident_mark(
                tab_label(&app.tabs_meta[i], app.anthropic_default_label.as_deref()),
                app.tab_incident(i),
            ))
        })
        .chain((!totals.is_empty()).then(|| crate::display::text_width(EXTRA_TOTALS_LABEL)))
        .max()
        .unwrap_or(6)
        .clamp(6, 24);

    let mut lines: Vec<Line> = Vec::new();
    for &i in &idxs {
        let inc = app.tab_incident(i);
        let name = with_incident_mark(
            tab_label(&app.tabs_meta[i], app.anthropic_default_label.as_deref()),
            inc,
        );
        let pad = name_w.saturating_sub(crate::display::text_width(&name));
        let name_style = match inc {
            Some(incident) => theme.text.fg(incident_fg(&app.theme, &theme, incident)),
            None => theme.text,
        };
        let mut spans = vec![
            Span::styled(name, name_style),
            theme.span(" ".repeat(pad + 2)),
        ];
        match app.tabs.get(i) {
            Some(TabState::Ready(r)) => {
                // Mini bar for the vendor's headline metric, mirroring the
                // menu-bar overview; balance-only vendors have none.
                if let Some(p) = panels::headline_pct(&r.snapshot) {
                    let filled = (p.clamp(0, 100) as usize * OVERVIEW_BAR_W).div_ceil(100);
                    let sev_color =
                        severity_color(&app.theme, &theme, crate::pango::severity_for(p));
                    spans.push(Span::styled(
                        "█".repeat(filled),
                        Style::default().fg(sev_color),
                    ));
                    let empty =
                        color(&app.theme.bar_empty).unwrap_or(theme.palette.selected_background);
                    spans.push(Span::styled(
                        "░".repeat(OVERVIEW_BAR_W - filled),
                        Style::default().fg(empty),
                    ));
                    spans.push(theme.span("  "));
                }
                let (plan, cells) = panels::compact_cells(&r.snapshot);
                if !plan.is_empty() {
                    spans.push(theme.muted(format!("{plan}  ")));
                }
                for (j, (text, sev)) in cells.iter().enumerate() {
                    if j > 0 {
                        spans.push(theme.span("  "));
                    }
                    let color = severity_color(&app.theme, &theme, *sev);
                    spans.push(Span::styled(text.clone(), Style::default().fg(color)));
                }
                if r.stale {
                    spans.push(theme.muted("  ⏸"));
                }
                if r.last_error.is_some() {
                    spans.push(theme.muted(" ⚠"));
                }
                if app.tab_is_refreshing(i) {
                    spans.push(theme.muted("  ↻"));
                }
            }
            Some(TabState::Error { .. }) => spans.push(Span::styled(
                "error",
                Style::default().fg(theme.palette.error),
            )),
            Some(TabState::Loading) | None => spans.push(theme.muted("fetching…")),
        }
        lines.push(Line::from(spans));
        lines.push(Line::from(""));
    }
    if !totals.is_empty() {
        let pad = name_w.saturating_sub(crate::display::text_width(EXTRA_TOTALS_LABEL));
        let mut spans = vec![
            Span::styled(EXTRA_TOTALS_LABEL, theme.text),
            theme.span(" ".repeat(pad + 2)),
        ];
        for (j, (text, sev)) in totals.iter().enumerate() {
            if j > 0 {
                spans.push(theme.span("  "));
            }
            let color = severity_color(&app.theme, &theme, *sev);
            spans.push(Span::styled(text.clone(), Style::default().fg(color)));
        }
        lines.push(Line::from(spans));
    }
    f.render_widget(Paragraph::new(lines), area);
}

fn tab_status(tab: Option<&TabState>, refreshing: bool) -> &'static str {
    match tab {
        Some(TabState::Ready(_)) if refreshing => "refreshing",
        Some(TabState::Loading) => "fetching",
        Some(TabState::Error { .. }) => "error",
        Some(TabState::Ready(ready)) if ready.stale => "stale cache",
        Some(TabState::Ready(ready))
            if ready
                .last_error
                .as_ref()
                .is_some_and(|(code, _)| *code != 0) =>
        {
            "cached"
        }
        Some(TabState::Ready(_)) => "ready",
        None => "waiting",
    }
}

fn draw_footer(f: &mut Frame, app: &App, area: ratatui::layout::Rect) {
    // The "updated HH:MM:SS" suffix used to live here, but it was
    // (a) redundant with the per-tab "Updated …" now right-aligned on the
    // title row of every panel, and (b) prone to getting cropped on narrow
    // 875x600 windows. Keep the footer to just the keybinding hints.
    let theme = bubble_theme(&app.theme);
    let mut bindings = vec![
        FooterBinding {
            action: None,
            key: "tab / shift+tab / ↑ / ↓ / ← / →",
            description: "switch",
        },
        FooterBinding {
            action: Some(FooterAction::Refresh),
            key: "r",
            description: "refresh",
        },
        FooterBinding {
            action: Some(FooterAction::RefreshAll),
            key: "R",
            description: "refresh all",
        },
        FooterBinding {
            action: Some(FooterAction::Settings),
            key: "s",
            description: "settings",
        },
    ];
    if app.context_enabled {
        bindings.push(FooterBinding {
            action: None,
            key: "c",
            description: "context",
        });
    }
    bindings.push(FooterBinding {
        action: Some(FooterAction::Quit),
        key: "q/esc",
        description: "quit",
    });
    let help = Help::new(
        bindings
            .iter()
            .map(|binding| KeyBinding::new(binding.key, binding.description)),
    )
    .theme(theme);
    f.render_widget(&help, area);

    // Help renders compact bindings as "key description • ". Record the same
    // cells so click targets stay aligned even when the footer is truncated.
    let right = area.x.saturating_add(area.width);
    let mut x = area.x;
    let mut actions = Vec::new();
    for binding in bindings {
        let width = binding.width();
        if let Some(action) = binding.action
            && x < right
        {
            let visible_width = width.min(right.saturating_sub(x));
            if visible_width > 0 {
                actions.push((action, Rect::new(x, area.y, visible_width, area.height)));
            }
        }
        x = x
            .saturating_add(width)
            .saturating_add(FOOTER_SEPARATOR_WIDTH);
    }
    app.hit.borrow_mut().footer_actions = actions;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Theme;
    use crate::tui::app::ReadyTab;
    use crate::usage::{OpenRouterSnapshot, VendorSnapshot};
    use chrono::{DateTime, TimeZone, Utc};

    fn ready_at(fetched_at: Option<DateTime<Utc>>) -> TabState {
        TabState::Ready(Box::new(ReadyTab {
            snapshot: VendorSnapshot::Openrouter(OpenRouterSnapshot {
                label: "test".into(),
                total_credits: 0.0,
                total_usage: 0.0,
                usage_daily: 0.0,
                usage_weekly: 0.0,
                usage_monthly: 0.0,
                is_free_tier: false,
                limit: None,
                limit_remaining: None,
                recent_models: Vec::new(),
            }),
            stale: false,
            last_error: None,
            fetched_at,
            display: Default::default(),
        }))
    }

    // `App::with_theme(.., Theme::default())` rather than `App::new`, which
    // would read the real Omarchy theme file + `$HOME`. The header stamp under
    // test is theme-agnostic.
    fn app_with(tabs: Vec<TabState>) -> App {
        let mut app = App::with_theme(
            vec![
                TabId::vendor(VendorId::Anthropic),
                TabId::vendor(VendorId::Openrouter),
            ],
            Theme::default(),
        );
        app.tabs = tabs;
        app
    }

    /// A settings overlay state covering every field, for hit-rect tests.
    fn settings_state() -> crate::tui::settings::SettingsState {
        use crate::tui::settings::{KeyInput, ProviderSwitch, SettingsState};

        SettingsState {
            focus: crate::tui::settings::Focus::Primary,
            primary_choices: vec![VendorId::Anthropic],
            primary: VendorId::Anthropic,
            primary_selected: true,
            keys: crate::tui::settings::KEY_VENDORS
                .iter()
                .map(|_| KeyInput::default())
                .collect(),
            vendors: VendorId::all()
                .iter()
                .map(|_| ProviderSwitch {
                    enabled: false,
                    dirty: false,
                })
                .collect(),
            accounts: Vec::new(),
            notify_enabled: true,
            notify_enabled_dirty: false,
            notify_threshold: KeyInput::from_config(Some("97")),
            status: String::new(),
            scroll: 0,
            picker: None,
        }
    }

    #[test]
    fn header_refresh_follows_the_active_tab() {
        let anthropic_at = Utc.with_ymd_and_hms(2026, 5, 23, 12, 0, 0).unwrap();
        let openrouter_at = Utc.with_ymd_and_hms(2026, 5, 23, 9, 30, 0).unwrap();
        let mut app = app_with(vec![
            ready_at(Some(anthropic_at)),
            ready_at(Some(openrouter_at)),
        ]);

        // Compare against the formatting helper, not a literal, so the test
        // doesn't depend on the machine's timezone.
        let anthropic_header = format!("last refresh {}", local_time_hms(anthropic_at));
        let openrouter_header = format!("last refresh {}", local_time_hms(openrouter_at));
        assert_ne!(anthropic_header, openrouter_header);

        assert_eq!(header_refresh_text(&app), anthropic_header);
        app.next_tab();
        assert_eq!(header_refresh_text(&app), openrouter_header);
    }

    #[test]
    fn header_refresh_is_dash_when_active_tab_never_fetched() {
        // The sibling's successful fetch is exactly what the old global clock
        // would have displayed here.
        let sibling = ready_at(Some(Utc.with_ymd_and_hms(2026, 5, 23, 12, 0, 0).unwrap()));
        let mut app = app_with(vec![TabState::Loading, sibling]);
        assert_eq!(header_refresh_text(&app), "last refresh —");

        app.tabs[0] = TabState::error("401 Unauthorized");
        assert_eq!(header_refresh_text(&app), "last refresh —");
    }

    #[test]
    fn header_refresh_is_dash_when_ready_tab_has_no_fetched_at() {
        // Ready but the cache never reported an age — show nothing rather than
        // passing off "now" as a response time.
        let app = app_with(vec![ready_at(None), TabState::Loading]);
        assert_eq!(header_refresh_text(&app), "last refresh —");
    }

    #[test]
    fn overview_keeps_metrics_visible_while_refreshing() {
        let fetched_at = Utc.with_ymd_and_hms(2026, 5, 23, 12, 0, 0).unwrap();
        let mut app = app_with(vec![ready_at(Some(fetched_at)), ready_at(Some(fetched_at))]);
        app.overview = true;
        let tab = app.tabs_meta[0].clone();
        assert!(app.begin_refresh(&tab));

        let out = body_text(&mut app);
        assert!(out.contains("$0.00"), "ready metrics disappeared: {out}");
        assert!(out.contains('↻'), "refresh indicator missing: {out}");
        assert!(!out.contains("fetching…"), "ready row flickered: {out}");
        assert_eq!(tab_status(app.tabs.first(), true), "refreshing");
    }

    fn app_with_context(layout: crate::config::ContextLayout) -> App {
        let mut app = app_with(vec![TabState::Loading, TabState::Loading]);
        app.context_enabled = true;
        app.context = Some({
            let mut state = crate::tui::context::ContextState::new(layout);
            state.apply_scan(0, Err("scan error".into()));
            state
        });
        app
    }

    fn body_text(app: &mut App) -> String {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;
        let mut terminal = Terminal::new(TestBackend::new(160, 40)).unwrap();
        terminal.draw(|frame| draw(frame, app)).unwrap();
        terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect::<Vec<_>>()
            .concat()
    }

    #[test]
    fn full_layout_takes_the_body_and_hides_the_vendor_sidebar() {
        use crate::config::ContextLayout;
        let out = body_text(&mut app_with_context(ContextLayout::Full));
        assert!(out.contains("Claude context"), "{out}");
        assert!(
            !out.contains("vendors"),
            "full layout must not leave the dashboard around it"
        );
    }

    #[test]
    fn split_and_bottom_layouts_keep_the_dashboard_visible() {
        use crate::config::ContextLayout;
        for layout in [ContextLayout::Split, ContextLayout::Bottom] {
            let out = body_text(&mut app_with_context(layout));
            assert!(out.contains("Claude context"), "{layout:?}: {out}");
            assert!(out.contains("vendors"), "{layout:?}: {out}");
        }
    }

    #[test]
    fn context_footer_hint_is_visible_only_when_the_feature_is_enabled() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        fn rendered(mut app: App, enabled: bool) -> String {
            app.context_enabled = enabled;
            let mut terminal = Terminal::new(TestBackend::new(160, 24)).unwrap();
            terminal.draw(|frame| draw(frame, &mut app)).unwrap();
            terminal
                .backend()
                .buffer()
                .content()
                .iter()
                .map(|cell| cell.symbol())
                .collect::<Vec<_>>()
                .concat()
        }

        let disabled = rendered(app_with(vec![TabState::Loading, TabState::Loading]), false);
        assert!(!disabled.contains("context"));

        let enabled = rendered(app_with(vec![TabState::Loading, TabState::Loading]), true);
        assert!(enabled.contains("context"));
    }

    /// With every account in `[ui] hidden_accounts`, or every provider
    /// turned off while the TUI runs, there is no tab. The TUI must still
    /// draw, and say where they are turned on again in words that hold for
    /// both causes, whether it was on the Overview or on a vendor tab.
    #[test]
    fn an_empty_tab_list_points_at_settings_instead_of_drawing_nothing() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        for overview in [true, false] {
            let mut app = App::with_theme(Vec::new(), Theme::default());
            app.overview = overview;
            let mut terminal = Terminal::new(TestBackend::new(160, 24)).unwrap();
            terminal.draw(|frame| draw(frame, &mut app)).unwrap();
            let screen = terminal
                .backend()
                .buffer()
                .content()
                .iter()
                .map(|cell| cell.symbol())
                .collect::<Vec<_>>()
                .concat();
            assert!(
                screen.contains(
                    "Nothing to show. Press s to turn a provider or account on in Settings."
                ),
                "overview = {overview}: {screen}"
            );
        }
    }

    /// Renders `draw_main` alone (no header/footer) into `width x height` and
    /// returns it as one string per row, so a test can inspect which titled
    /// blocks landed on which row — that's what tells a horizontal sidebar
    /// split (both titles on row 0) apart from a stacked navbar (nav title on
    /// row 0, detail title only once the 3-row nav strip ends).
    fn main_rows(app: &App, width: u16, height: u16) -> Vec<String> {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|frame| draw_main(frame, app, frame.area()))
            .unwrap();
        let buffer = terminal.backend().buffer();
        (0..height)
            .map(|row| {
                (0..width)
                    .map(|col| buffer[(col, row)].symbol())
                    .collect::<Vec<_>>()
                    .concat()
            })
            .collect()
    }

    #[test]
    fn vendor_box_sidebar_splits_horizontally_on_wide_terminals() {
        let mut app = app_with(vec![TabState::Loading, TabState::Loading]);
        app.overview = true;
        let rows = main_rows(&app, 160, 24);
        // Sidebar and detail panel sit side by side, so their titles share row 0.
        assert!(rows[0].contains("vendors"), "{:?}", rows[0]);
        assert!(rows[0].contains("Overview"), "{:?}", rows[0]);
    }

    #[test]
    fn vendor_box_sidebar_falls_back_to_top_nav_on_narrow_terminals() {
        let mut app = app_with(vec![TabState::Loading, TabState::Loading]);
        app.overview = true;
        let rows = main_rows(&app, 60, 24);
        assert!(rows[0].contains("vendors"), "{:?}", rows[0]);
        // Stacked layout: the detail panel's own title lands below the 3-row
        // nav strip, not sharing row 0 with it.
        assert!(!rows[0].contains(" Overview "), "{:?}", rows[0]);
        assert!(
            rows.iter().any(|r| r.contains(" Overview ")),
            "detail title missing entirely: {rows:?}"
        );
    }

    #[test]
    fn vendor_box_navbar_forces_top_nav_even_on_wide_terminals() {
        let mut app = app_with(vec![TabState::Loading, TabState::Loading]);
        app.overview = true;
        app.vendor_box = crate::config::VendorBoxStyle::Navbar;
        let rows = main_rows(&app, 160, 24);
        assert!(rows[0].contains("vendors"), "{:?}", rows[0]);
        assert!(
            !rows[0].contains(" Overview "),
            "navbar must stack, not sit beside the detail panel: {:?}",
            rows[0]
        );
    }

    #[test]
    fn vendor_box_none_hides_navigation_and_uses_full_width() {
        let mut app = app_with(vec![TabState::Loading, TabState::Loading]);
        app.overview = true;
        app.vendor_box = crate::config::VendorBoxStyle::None;
        let rows = main_rows(&app, 160, 24);
        assert!(
            !rows.iter().any(|r| r.contains("vendors")),
            "vendor nav must be fully hidden: {rows:?}"
        );
        assert!(rows[0].contains(" Overview "), "{:?}", rows[0]);
    }

    #[test]
    fn sidebar_records_nav_hit_rects_in_entry_order() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;
        let mut app = app_with(vec![TabState::Loading, TabState::Loading]);
        app.overview = true;
        let mut terminal = Terminal::new(TestBackend::new(160, 24)).unwrap();
        terminal.draw(|frame| draw(frame, &mut app)).unwrap();

        let hit = app.hit.borrow();
        assert_eq!(hit.nav_entries.len(), 3); // Overview + two tabs
        assert_eq!(hit.nav_entries[0].0, NavTarget::Overview);
        assert_eq!(hit.nav_entries[1].0, NavTarget::Tab(0));
        assert_eq!(hit.nav_entries[2].0, NavTarget::Tab(1));
        // Rows stack vertically, one line each.
        let (first, second, third) = (
            hit.nav_entries[0].1,
            hit.nav_entries[1].1,
            hit.nav_entries[2].1,
        );
        assert_eq!(first.y + 1, second.y);
        assert_eq!(second.y + 1, third.y);
        assert_eq!(first.width, second.width);
        assert_eq!(first.height, 1);
    }

    #[test]
    fn sidebar_hit_rects_skip_rows_the_panel_does_not_render() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        // 8 rows: header 3 + body 4 + footer 1. The sidebar's inner height is
        // 2 (body minus borders), so SelectList renders Overview and the
        // first tab only; the second tab's row would otherwise sit on the
        // border and steal footer clicks.
        let mut app = app_with(vec![TabState::Loading, TabState::Loading]);
        app.overview = true;
        let mut terminal = Terminal::new(TestBackend::new(160, 8)).unwrap();
        terminal.draw(|frame| draw(frame, &mut app)).unwrap();

        let hit = app.hit.borrow();
        assert_eq!(hit.nav_entries.len(), 2, "Overview and first tab only");
        assert_eq!(hit.nav_entries[0].0, NavTarget::Overview);
        assert_eq!(hit.nav_entries[1].0, NavTarget::Tab(0));
        for (target, rect) in &hit.nav_entries {
            assert!(
                rect.y + rect.height <= 6,
                "{target:?} escapes the sidebar's inner area: {rect:?}"
            );
        }
    }

    #[test]
    fn compact_navigation_keeps_the_active_provider_visible_and_clickable() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        let mut app = app_with(vec![TabState::Loading, TabState::Loading]);
        app.overview = false;
        app.active = 1;
        for (width, height) in [(100, 8), (16, 12)] {
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal.draw(|frame| draw(frame, &mut app)).unwrap();
            let hit = app.hit.borrow();
            let (target, rect) = hit.nav_entries.last().unwrap();
            assert_eq!(*target, NavTarget::Tab(1));
            assert!(rect.right() < width);
            assert!(rect.bottom() < height);
            assert!(
                (rect.x..rect.right())
                    .any(|x| terminal.backend().buffer()[(x, rect.y)].symbol() == "O")
            );
        }
    }

    #[test]
    fn top_nav_records_hit_rects_in_entry_order() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;
        let mut app = app_with(vec![TabState::Loading, TabState::Loading]);
        app.overview = true;
        app.vendor_box = crate::config::VendorBoxStyle::Navbar;
        let mut terminal = Terminal::new(TestBackend::new(160, 24)).unwrap();
        terminal.draw(|frame| draw(frame, &mut app)).unwrap();

        let hit = app.hit.borrow();
        assert_eq!(hit.nav_entries.len(), 3);
        assert_eq!(hit.nav_entries[0].0, NavTarget::Overview);
        // Horizontal layout: entries are separated by a two-column gap, so the
        // next entry starts right after it.
        let (first, second) = (hit.nav_entries[0].1, hit.nav_entries[1].1);
        assert_eq!(first.x + first.width + 2, second.x);
        assert_eq!(first.y, second.y);
    }

    #[test]
    fn top_nav_hit_rect_spans_cjk_label_columns() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        // `漢` is one character but two terminal columns. A char-count width
        // would make this entry's rect one cell too narrow, so its rightmost
        // visible cell falls outside the clickable region.
        let mut app = App::with_theme(
            vec![TabId {
                source: TabSource::Custom {
                    id: "cjk".into(),
                    name: "漢".into(),
                    short_name: "漢".into(),
                },
                account: None,
                desktop: false,
            }],
            Theme::default(),
        );
        app.tabs = vec![TabState::Loading];
        app.overview = true;
        app.vendor_box = crate::config::VendorBoxStyle::Navbar;
        let mut terminal = Terminal::new(TestBackend::new(160, 24)).unwrap();
        terminal.draw(|frame| draw(frame, &mut app)).unwrap();

        let hit = app.hit.borrow();
        let tab = &hit.nav_entries[1];
        let label = compact_tab_label(&app.tabs_meta[0], app.anthropic_default_label.as_deref());
        assert_eq!(tab.0, NavTarget::Tab(0));
        // Marker (1) + gap (1) + label columns == clickable width.
        assert_eq!(tab.1.width, crate::display::text_width(&label) as u16 + 2);
        // The rightmost visible label cell is the last cell of the rect.
        assert_eq!(
            tab.1.x + tab.1.width - 1,
            tab.1.x + 1 + crate::display::text_width(&label) as u16
        );
    }

    #[test]
    fn top_nav_hit_rect_does_not_steal_separator_for_combining_mark() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        // `e` + combining acute is two characters but one terminal column. A
        // char-count width would make this entry's rect one cell too wide and
        // swallow a separator column that belongs to no entry.
        let mut app = App::with_theme(
            vec![TabId {
                source: TabSource::Custom {
                    id: "comb".into(),
                    name: "e\u{0301}".into(),
                    short_name: "e\u{0301}".into(),
                },
                account: None,
                desktop: false,
            }],
            Theme::default(),
        );
        app.tabs = vec![TabState::Loading];
        app.overview = true;
        app.vendor_box = crate::config::VendorBoxStyle::Navbar;
        let mut terminal = Terminal::new(TestBackend::new(160, 24)).unwrap();
        terminal.draw(|frame| draw(frame, &mut app)).unwrap();

        let hit = app.hit.borrow();
        let tab = &hit.nav_entries[1];
        let label = compact_tab_label(&app.tabs_meta[0], app.anthropic_default_label.as_deref());
        assert_eq!(tab.0, NavTarget::Tab(0));
        assert_eq!(tab.1.width, crate::display::text_width(&label) as u16 + 2);
        // Column-aware width (1) means the rect ends exactly at the label, not
        // into the two-column separator.
        assert_eq!(tab.1.width, 3);
    }

    #[test]
    fn footer_records_click_targets_for_mouse_actions() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        let mut app = app_with(vec![TabState::Loading, TabState::Loading]);
        let mut terminal = Terminal::new(TestBackend::new(160, 24)).unwrap();
        terminal.draw(|frame| draw(frame, &mut app)).unwrap();

        let hit = app.hit.borrow();
        assert_eq!(
            hit.footer_actions
                .iter()
                .map(|(action, _)| *action)
                .collect::<Vec<_>>(),
            vec![
                FooterAction::Refresh,
                FooterAction::RefreshAll,
                FooterAction::Settings,
                FooterAction::Quit,
            ]
        );
        assert!(hit.footer_actions.iter().all(|(_, rect)| rect.height == 1));
    }

    #[test]
    fn settings_draw_renders_all_key_rows_and_records_hits() {
        use crate::tui::settings::{Focus as SFocus, SettingsRow};
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        let mut app = app_with(vec![TabState::Loading, TabState::Loading]);
        app.settings = Some(settings_state());
        // Reserve two lines per provider/key plus room for section headings
        // and footer controls. The short-terminal test covers clipped rows.
        let rows = crate::tui::settings::KEY_VENDORS.len() + crate::vendor::VendorId::all().len();
        let height = u16::try_from(rows * 2 + 20).unwrap();
        let mut terminal = Terminal::new(TestBackend::new(160, height)).unwrap();
        terminal.draw(|frame| draw(frame, &mut app)).unwrap();

        let hit = app.hit.borrow();
        assert!(
            hit.settings_rows
                .iter()
                .any(|(row, _)| matches!(row, SettingsRow::Focus(SFocus::Save)))
        );
        for index in 0..crate::tui::settings::KEY_VENDORS.len() {
            assert!(
                hit.settings_rows.iter().any(
                    |(row, _)| matches!(row, SettingsRow::Focus(SFocus::Key(i)) if *i == index)
                ),
                "missing hit target for key provider {index}"
            );
        }
    }

    #[test]
    fn settings_draw_clamps_hit_rects_on_short_terminals() {
        use crate::tui::settings::{Focus as SFocus, SettingsRow};
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        let mut app = app_with(vec![TabState::Loading, TabState::Loading]);
        app.settings = Some(settings_state());
        // 12 rows tall: modal body cannot fit all key vendors and the save row
        let mut terminal = Terminal::new(TestBackend::new(160, 12)).unwrap();
        terminal.draw(|frame| draw(frame, &mut app)).unwrap();

        let hit = app.hit.borrow();
        // Clamped: Save row is clipped and must not be recorded as a clickable hit target
        assert!(
            !hit.settings_rows
                .iter()
                .any(|(row, _)| matches!(row, SettingsRow::Focus(SFocus::Save)))
        );
        // All recorded hit rects must stay within the terminal height
        for (_, rect) in &hit.settings_rows {
            assert!(rect.y + rect.height <= 12);
        }
    }

    /// The account rows (`[ui] hidden_accounts`) sit below every provider
    /// row. On a terminal too short to reach them none may be recorded as a
    /// click target; scrolled into view by focus, they are, inside the frame.
    #[test]
    fn settings_draw_clamps_account_hit_rects_on_short_terminals() {
        use crate::tui::settings::{AccountSwitch, Focus as SFocus, SettingsRow};
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        let is_account = |row: &SettingsRow| {
            matches!(
                row,
                SettingsRow::Focus(SFocus::Account(_))
                    | SettingsRow::Switch(SFocus::Account(_), _, _)
            )
        };
        let mut app = app_with(vec![TabState::Loading, TabState::Loading]);
        let mut state = settings_state(); // focus: Primary, the first line
        state.accounts = ["Codex · work", "Codex · personal"]
            .iter()
            .map(|label| AccountSwitch {
                id: format!("openai@{label}"),
                label: (*label).to_string(),
                enabled: true,
                dirty: false,
            })
            .collect();
        app.settings = Some(state);
        let mut terminal = Terminal::new(TestBackend::new(160, 12)).unwrap();
        terminal.draw(|frame| draw(frame, &mut app)).unwrap();
        assert!(
            !app.hit
                .borrow()
                .settings_rows
                .iter()
                .any(|(row, _)| is_account(row)),
            "an account row that is not on screen must not be clickable"
        );

        app.settings.as_mut().unwrap().focus = SFocus::Account(1);
        terminal.draw(|frame| draw(frame, &mut app)).unwrap();
        let hit = app.hit.borrow();
        assert!(
            hit.settings_rows
                .iter()
                .any(|(row, _)| matches!(row, SettingsRow::Switch(SFocus::Account(1), _, _))),
            "the focused account row is scrolled into view and clickable"
        );
        for (_, rect) in &hit.settings_rows {
            assert!(rect.y + rect.height <= 12);
        }
    }

    #[test]
    fn settings_hit_targets_do_not_accumulate_across_redraws() {
        use crate::tui::settings::{Focus as SFocus, KeyCode, KeyModifiers, SettingsRow};
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        let mut app = app_with(vec![TabState::Loading, TabState::Loading]);
        app.settings = Some(settings_state()); // focus: Primary
        let mut terminal = Terminal::new(TestBackend::new(160, 70)).unwrap();
        terminal.draw(|frame| draw(frame, &mut app)).unwrap();
        let one_frame = app.hit.borrow().settings_rows.len();
        assert!(one_frame > 0);

        // A redraw with the same state replaces the frame's targets instead
        // of appending another full set.
        terminal.draw(|frame| draw(frame, &mut app)).unwrap();
        assert_eq!(
            app.hit.borrow().settings_rows.len(),
            one_frame,
            "redraw must not accumulate hit targets"
        );

        // Moving focus swaps the hint links wholesale: Primary's "change
        // vendor" link (Right) must not survive into the Vendor frame's
        // rects, where a first-match hit-test would fire it instead of the
        // rendered "toggle" link.
        app.settings.as_mut().unwrap().focus = SFocus::Vendor(0);
        terminal.draw(|frame| draw(frame, &mut app)).unwrap();
        let hit = app.hit.borrow();
        assert!(
            !hit.settings_rows
                .iter()
                .any(|(row, _)| matches!(row, SettingsRow::HintKey(KeyCode::Right, _))),
            "stale Primary hint link survived the redraw"
        );
        let toggles = hit
            .settings_rows
            .iter()
            .filter(|(row, _)| {
                matches!(
                    row,
                    SettingsRow::HintKey(KeyCode::Char(' '), KeyModifiers::NONE)
                )
            })
            .count();
        assert_eq!(toggles, 1, "exactly one frame's toggle link recorded");
    }

    #[test]
    fn incident_indicator_colors_provider_name_and_renders_accessible_badge() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        let mut app = app_with(vec![TabState::Loading, TabState::Loading]);
        let tab = app.tabs_meta[0].clone();
        app.set_incident(
            0,
            &tab,
            Some(crate::incident::IncidentBanner {
                severity: "major_outage".into(),
                title: "Claude API outage".into(),
                url: "https://status.claude.com/".into(),
            }),
        );

        // Detail view shows ▲ in title and the Incident banner line.
        app.overview = false;
        app.active = 0;
        let detail_text = body_text(&mut app);
        assert!(detail_text.contains("Claude ▲"), "{detail_text}");
        assert!(
            detail_text.contains("▲ Incident: Claude API outage"),
            "{detail_text}"
        );

        // Overview shows ▲ next to the provider name and colors it with error palette.
        app.overview = true;
        let mut terminal = Terminal::new(TestBackend::new(160, 24)).unwrap();
        terminal.draw(|frame| draw(frame, &mut app)).unwrap();
        let buffer = terminal.backend().buffer();
        let btheme = bubble_theme(&app.theme);
        let mut found_colored_claude = false;
        for y in 0..24 {
            let row_str: String = (0..160).map(|x| buffer[(x, y)].symbol()).collect();
            if row_str.contains("Claude ▲") {
                for x in 0..160 {
                    if buffer[(x, y)].symbol() == "▲" && buffer[(x, y)].fg == btheme.palette.error
                    {
                        found_colored_claude = true;
                    }
                }
            }
        }
        assert!(
            found_colored_claude,
            "incident badge and provider name must be colored with incident fg"
        );
    }
}

#[cfg(test)]
mod default_label_tests {
    use super::*;

    #[test]
    fn default_label_names_only_the_unnamed_claude_tab() {
        let default = TabId::vendor(VendorId::Anthropic);
        assert_eq!(tab_label(&default, Some("home")), "Claude · home");
        assert_eq!(compact_tab_label(&default, Some("home")), "Claude · home");
        assert_eq!(tab_label(&default, None), "Claude");
        assert_eq!(tab_label(&default, Some("   ")), "Claude");
        // A named account keeps its own label, whatever the default is set to.
        let named = TabId::account("work");
        assert_eq!(tab_label(&named, Some("home")), "Claude · work");
    }

    #[test]
    fn default_label_parses_from_the_anthropic_section() {
        let config: crate::config::Config =
            toml::from_str("[anthropic]\ndefault_label = \"home\"\n").unwrap();
        assert_eq!(config.anthropic.default_label.as_deref(), Some("home"));
        let unset: crate::config::Config = toml::from_str("[anthropic]\n").unwrap();
        assert_eq!(unset.anthropic.default_label, None);
    }

    #[test]
    fn default_label_leaves_other_vendors_unnamed_tabs_alone() {
        for vendor in [VendorId::Cursor, VendorId::Openai, VendorId::Openrouter] {
            let tab = TabId::vendor(vendor);
            assert_eq!(
                tab_label(&tab, Some("home")),
                tab_label(&tab, None),
                "{vendor:?}"
            );
        }
    }

    #[test]
    fn default_label_is_one_line_in_the_tab() {
        let default = TabId::vendor(VendorId::Anthropic);
        let config: crate::config::Config =
            toml::from_str("[anthropic]\ndefault_label = \" home \"\n").unwrap();
        let label = config.anthropic.resolved_default_label();
        assert_eq!(tab_label(&default, label.as_deref()), "Claude · home");
        let built = crate::config::AnthropicConfig {
            default_label: Some("ho\nme".into()),
            ..Default::default()
        };
        let label = built.resolved_default_label().unwrap();
        assert!(!label.contains('\n'), "{label:?}");
    }
}
