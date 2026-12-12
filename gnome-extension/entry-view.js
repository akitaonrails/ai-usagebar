// Provider widgets shared by the top-bar menu and the desktop widget, so both
// draw a report entry the same way.

import GObject from 'gi://GObject';
import St from 'gi://St';
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import Pango from 'gi://Pango';

import {MARKER} from './marker-logic.js';
import {compactRows} from './metric-context.js';

// Newer shells gave St.BoxLayout an `orientation` property and deprecated
// `vertical`. Shell 46 has only `vertical`, and GJS throws on a property the
// class does not have, so a hardcoded `orientation` kept the extension from
// loading there. Every vertical box goes through here; a contract test keeps
// it that way.
const HAS_ORIENTATION = !!GObject.Object.find_property.call(St.BoxLayout, 'orientation');

export function verticalBox(props) {
    return new St.BoxLayout(HAS_ORIENTATION
        ? {orientation: Clutter.Orientation.VERTICAL, ...props}
        : {vertical: true, ...props});
}

function drawSpark(area, values) {
    const cr = area.get_context();
    const [width, height] = area.get_surface_size();
    if (width <= 0 || height <= 0) {
        cr.$dispose();
        return;
    }
    const min = Math.min(...values);
    const max = Math.max(...values);
    const span = max - min;
    const x = index => 1 + (index / (values.length - 1)) * Math.max(0, width - 2);
    const y = value => span === 0
        ? height / 2
        : height - 1 - ((value - min) / span) * (height - 2);
    cr.setLineWidth(1.5);
    cr.setSourceRGBA(0.545, 0.576, 0.631, 1);
    cr.moveTo(x(0), y(values[0]));
    for (let i = 1; i < values.length; i++)
        cr.lineTo(x(i), y(values[i]));
    cr.stroke();
    cr.$dispose();
}

// Keep long errors, block lines and details inside the bounded menu width.
export function wrappedLabel(text, styleClass) {
    const label = new St.Label({text, x_expand: true, style_class: styleClass});
    label.clutter_text.line_wrap = true;
    label.clutter_text.line_wrap_mode = Pango.WrapMode.WORD_CHAR;
    label.clutter_text.ellipsize = Pango.EllipsizeMode.NONE;
    return label;
}

// The detail bar fits inside the menu's bounded content width.
const PANEL_BAR_W = 320;

// A bar built from St widgets rather than █ cells: a track, a fill in the
// severity color, and an optional pace marker at the elapsed share of the
// window.
function barWidget(percent, width, height, color, elapsed) {
    const track = new St.Widget({
        style_class: 'aiub-track',
        width,
        height,
        y_align: Clutter.ActorAlign.CENTER,
    });
    if (percent > 0) {
        track.add_child(new St.Widget({
            width: Math.max(height, Math.round(width * percent / 100)),
            height,
            style: `background-color: ${color}; border-radius: ${height / 2}px;`,
        }));
    }
    if (Number.isFinite(elapsed)) {
        track.add_child(new St.Widget({
            x: Math.min(width - 2, Math.max(0, Math.round(width * elapsed / 100) - 1)),
            y: -3,
            width: 2,
            height: height + 6,
            style: `background-color: ${MARKER}; border-radius: 1px;`,
        }));
    }
    return track;
}

// Symbolic brand marks, looked up once per brand. Null when there is no asset.
export function markLoader(iconDir) {
    const marks = new Map();
    return brand => {
        if (!brand)
            return null;
        if (!marks.has(brand)) {
            const file = iconDir.get_child(`${brand}-symbolic.svg`);
            marks.set(brand, file.query_exists(null) ? new Gio.FileIcon({file}) : null);
        }
        return marks.get(brand);
    };
}

export function readColors(settings) {
    const g = k => settings.get_string(k);
    return {
        low: g('color-low'),
        mid: g('color-mid'),
        high: g('color-high'),
        critical: g('color-critical'),
        empty: g('color-empty'),
    };
}

export function iconButton(iconName, label, onClick) {
    const button = new St.Button({
        style_class: 'aiub-icon-button',
        can_focus: true,
        accessible_name: label,
        child: new St.Icon({icon_name: iconName, icon_size: 16}),
    });
    button.connect('clicked', onClick);
    return button;
}

// One button per provider, scrolling sideways when they do not fit. `scrollbar`
// false keeps the wheel scrolling without drawing a bar.
export function entryTabs(entries, selectedId, onSelect, {scrollbar = true} = {}) {
    const tabs = new St.BoxLayout({x_expand: true, style_class: 'aiub-tabs'});
    for (const e of entries) {
        const tab = new St.Button({
            label: e.title,
            can_focus: true,
            style_class: 'aiub-tab' + (e.id === selectedId ? ' aiub-tab-active' : ''),
        });
        tab.connect('clicked', () => onSelect(e.id));
        tabs.add_child(tab);
    }
    return new St.ScrollView({
        hscrollbar_policy: scrollbar ? St.PolicyType.AUTOMATIC : St.PolicyType.EXTERNAL,
        vscrollbar_policy: St.PolicyType.NEVER,
        overlay_scrollbars: true,
        child: tabs,
    });
}

// Brand mark, title, plan, cache state and highest usage. Callers append buttons.
export function entryHeader(entry, mark) {
    const header = new St.BoxLayout({x_expand: true, style_class: 'aiub-header'});
    if (mark)
        header.add_child(new St.Icon({gicon: mark, icon_size: 28, style_class: 'aiub-header-icon',
            y_align: Clutter.ActorAlign.CENTER}));
    const titles = verticalBox({x_expand: true, y_align: Clutter.ActorAlign.CENTER});
    titles.add_child(new St.Label({text: entry.title, style_class: 'aiub-title'}));
    if (entry.plan)
        titles.add_child(new St.Label({text: entry.plan.toUpperCase(), style_class: 'aiub-plan'}));
    if (entry.stale)
        titles.add_child(new St.Label({text: 'Cached', style_class: 'aiub-detail'}));
    header.add_child(titles);
    const pcts = entry.rows.filter(r => r.type === 'metric' && Number.isFinite(r.percent)).map(r => r.percent);
    if (pcts.length) {
        header.add_child(new St.Label({text: `${Math.round(Math.max(...pcts))}%`, style_class: 'aiub-pill',
            y_align: Clutter.ActorAlign.CENTER}));
    }
    return header;
}

// `details` adds the section title and the rows that are not quota metrics
// (credits and other text blocks).
export function entryBody(entry, colors, {showBars, barWidth = PANEL_BAR_W, details = true}) {
    const body = verticalBox({x_expand: true, style_class: 'aiub-body'});
    if (details)
        body.add_child(new St.Label({text: 'USAGE & BALANCE', style_class: 'aiub-section'}));
    if (entry.error)
        body.add_child(wrappedLabel(entry.error, 'aiub-detail'));
    const rows = details ? entry.rows : compactRows(entry.rows);
    for (const row of rows) {
        if (row.type === 'metric') {
            const box = verticalBox({x_expand: true, style_class: 'aiub-metric'});
            const top = new St.BoxLayout({x_expand: true});
            top.add_child(new St.Label({text: row.label, x_expand: true, style_class: 'aiub-heading'}));
            top.add_child(new St.Label({text: row.valueText, style_class: 'aiub-value'}));
            box.add_child(top);
            if (showBars) {
                box.add_child(barWidget(row.percent, barWidth, 5,
                    colors[row.severity] || colors.low, row.elapsed));
            }
            const reset = row.reset === 'now'
                ? 'Resets now'
                : row.reset
                    ? (row.regen ? `Regenerates ${row.regen} in ${row.reset}` : `Resets in ${row.reset}`)
                    : '';
            const projected = row.projected == null ? '' : `on pace for ${row.projected}%`;
            const detail = [reset, row.detail].filter(Boolean).join(' · ');
            if (detail)
                box.add_child(wrappedLabel(detail, 'aiub-detail'));
            if (row.sparkPoints.length >= 3 || projected) {
                const trend = new St.BoxLayout({style_class: 'aiub-trend'});
                if (row.sparkPoints.length >= 3) {
                    trend.add_child(new St.Label({text: 'trend', style_class: 'aiub-trend-label'}));
                    const area = new St.DrawingArea({
                        style_class: 'aiub-spark',
                        x_expand: true,
                        y_expand: true,
                    });
                    area.connect('repaint', () => drawSpark(area, row.sparkPoints));
                    trend.add_child(area);
                }
                if (projected)
                    trend.add_child(new St.Label({
                        text: projected,
                        style_class: 'aiub-projected',
                        style: `color: ${row.projected >= 100 ? colors.critical : '#8b93a1'};`,
                    }));
                box.add_child(trend);
            }
            body.add_child(box);
        } else if (row.type === 'block') {
            if (row.label)
                body.add_child(wrappedLabel(row.label, 'aiub-heading'));
            for (const line of row.body)
                body.add_child(wrappedLabel(line, 'aiub-detail'));
        } else {
            const text = row.value ? `${row.label ? row.label + ': ' : ''}${row.value}` : row.label;
            body.add_child(wrappedLabel(text, row.value ? 'aiub-detail' : 'aiub-heading'));
        }
    }
    if (!entry.error && entry.rows.length === 0)
        body.add_child(wrappedLabel('No usage data reported', 'aiub-detail'));
    return body;
}
