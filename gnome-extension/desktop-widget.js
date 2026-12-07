// Optional usage widget on the desktop: provider tabs, header and metric rows
// shared with the top-bar menu. It sits above the wallpaper and desktop-icon
// windows, so it can be clicked, and below every other window.

import St from 'gi://St';
import Meta from 'gi://Meta';
import GLib from 'gi://GLib';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import {newJob, resolveBinary, runJob, stopJob} from './command.js';
import {entryBody, entryHeader, entryTabs, iconButton, markLoader, readColors, verticalBox, wrappedLabel}
    from './entry-view.js';
import {commandFailure, errorLine, parseReport} from './report-model.js';
import {cornerPosition, listScrollHeight, selectEntries, widgetMonitorIndex} from './widget-model.js';

// Matches the content width of .aiub-desktop in the stylesheet.
const BAR_WIDTH = 280;

export class DesktopWidget {
    constructor(settings, openPrefs, iconDir) {
        this._settings = settings;
        this._openPrefs = openPrefs;
        this._tab = null;           // selected provider tab (entry id)
        this._markIcon = markLoader(iconDir);
        this._job = newJob();
        this._report = null;
        this._destroyed = false;
        this._timer = 0;
        this._idle = 0;

        // Reactive, so a click on the card does not reach the window below.
        this._card = verticalBox({style_class: 'aiub-panel aiub-desktop', reactive: true});
        global.window_group.add_child(this._card);
        this._restack();

        this._card.connectObject('notify::size', () => this._queuePosition(), this);
        this._settings.connectObject('changed', (_s, key) => this._onSetting(key), this);
        Main.layoutManager.connectObject('monitors-changed', () => this._queuePosition(), this);
        global.display.connectObject(
            'workareas-changed', () => this._queuePosition(),
            'restacked', () => this._restack(), this);

        this._paint();
        this._refresh();
        this._restartTimer();
    }

    destroy() {
        this._destroyed = true;
        stopJob(this._job);
        if (this._timer)
            GLib.source_remove(this._timer);
        if (this._idle)
            GLib.source_remove(this._idle);
        this._timer = this._idle = 0;
        this._settings.disconnectObject(this);
        Main.layoutManager.disconnectObject(this);
        global.display.disconnectObject(this);
        this._card.destroy();
        this._card = null;
    }

    _onSetting(key) {
        if (key === 'refresh-interval')
            this._restartTimer();
        else if (key === 'binary-path')
            this._refresh();
        else if (key.startsWith('widget-margin') || key === 'widget-corner' || key === 'widget-monitor')
            this._queuePosition();
        else if (key.startsWith('menu-') || key.startsWith('color-') ||
            key === 'widget-providers' || key === 'widget-show-details' || key === 'widget-layout')
            this._paint();
    }

    _restartTimer() {
        if (this._timer)
            GLib.source_remove(this._timer);
        const secs = Math.max(5, this._settings.get_int('refresh-interval'));
        this._timer = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, secs, () => {
            this._refresh();
            return GLib.SOURCE_CONTINUE;
        });
    }

    _refresh() {
        const show = report => {
            this._report = report;
            this._paint(true);
        };
        runJob(this._job, [resolveBinary(this._settings), 'usage', '--json'], {
            again: () => this._refresh(),
            failed: (short, detail) =>
                show({ok: false, error: errorLine(short, detail), entries: []}),
            done: (out, err, ok) =>
                show(!out.trim() && !ok ? commandFailure(err) : parseReport(out)),
        }, () => this._destroyed);
    }

    _paint(keepScroll = false) {
        const card = this._card;
        const compact = this._settings.get_boolean('menu-compact');
        card.set_style_class_name(`aiub-panel aiub-desktop${compact ? ' aiub-compact' : ''}`);
        this._scrollToRestore = keepScroll ? this._scroll?.vadjustment.value ?? 0 : 0;
        card.destroy_all_children();
        this._scroll = null;

        const report = this._report;
        const entries = report?.ok
            ? selectEntries(report.entries, this._settings.get_string('widget-providers'))
            : [];
        if (entries.length === 0) {
            const message = !report ? 'Loading…' : report.ok ? 'No providers to show' : report.error;
            card.add_child(wrappedLabel(message, 'aiub-detail'));
        }

        if (entries.length && this._settings.get_string('widget-layout') === 'list') {
            // The first header (with refresh and settings) stays put; the rest
            // scrolls once the card would outgrow the monitor (see _fitList).
            card.add_child(this._header(entries[0]));
            const list = verticalBox({x_expand: true, style_class: 'aiub-desktop-list'});
            entries.forEach((entry, i) => {
                if (i > 0) {
                    list.add_child(new St.Widget({style_class: 'aiub-desktop-separator', x_expand: true}));
                    list.add_child(this._header(entry, false));
                }
                list.add_child(this._body(entry));
            });
            this._scroll = new St.ScrollView({
                x_expand: true,
                reactive: true,
                hscrollbar_policy: St.PolicyType.NEVER,
                vscrollbar_policy: St.PolicyType.AUTOMATIC,
                overlay_scrollbars: true,
                child: list,
            });
            card.add_child(this._scroll);
        } else if (entries.length) {
            const entry = entries.find(e => e.id === this._tab) || entries[0];
            this._tab = entry.id;
            card.add_child(this._header(entry));
            if (entries.length > 1) {
                card.add_child(entryTabs(entries, entry.id, id => {
                    this._tab = id;
                    this._paint();
                }, {scrollbar: false}));
            }
            card.add_child(this._body(entry));
        }
        this._queuePosition();
    }

    _body(entry) {
        return entryBody(entry, readColors(this._settings), {
            showBars: this._settings.get_string('menu-summary-style') === 'bars',
            barWidth: BAR_WIDTH,
            details: this._settings.get_boolean('widget-show-details'),
        });
    }

    // `buttons` is false for the second and later headers of the list layout:
    // refresh and settings act on the whole card, so they appear once.
    _header(entry, buttons = true) {
        const mark = this._settings.get_boolean('menu-show-icons')
            ? this._markIcon(entry.brand)
            : null;
        const header = entryHeader(entry, mark);
        if (!buttons)
            return header;
        header.add_child(iconButton('view-refresh-symbolic', 'Refresh now', () => this._refresh()));
        header.add_child(iconButton('emblem-system-symbolic', 'Settings', () => this._openPrefs()));
        return header;
    }

    // Keep the card just above the highest desktop window (desktop-icon
    // extensions cover the screen with one), or above the wallpaper.
    _restack() {
        const group = global.window_group;
        const below = group.get_children().reverse().find(actor =>
            actor instanceof Meta.BackgroundGroup ||
            actor.meta_window?.get_window_type() === Meta.WindowType.DESKTOP) ?? null;
        if (this._card.get_previous_sibling() === below)
            return;
        if (below)
            group.set_child_above_sibling(this._card, below);
        else
            group.set_child_below_sibling(this._card, null);
    }

    // An actor must not be moved during allocation, so move it from idle.
    _queuePosition() {
        if (this._idle || this._destroyed)
            return;
        this._idle = GLib.idle_add(GLib.PRIORITY_DEFAULT_IDLE, () => {
            this._idle = 0;
            this._position();
            return GLib.SOURCE_REMOVE;
        });
    }

    _position() {
        const layout = Main.layoutManager;
        if (layout.primaryIndex < 0 || !layout.primaryMonitor)
            return;
        const monitor = widgetMonitorIndex(
            this._settings.get_int('widget-monitor'), layout.primaryIndex, layout.monitors.length);
        const scale = St.ThemeContext.get_for_stage(global.stage).scale_factor;
        const area = layout.getWorkAreaForMonitor(monitor);
        this._fitList(area.height, this._settings.get_int('widget-margin-y') * scale, scale);
        const [, , width, height] = this._card.get_preferred_size();
        const [x, y] = cornerPosition(
            area,
            {width, height},
            this._settings.get_string('widget-corner'),
            this._settings.get_int('widget-margin-x') * scale,
            this._settings.get_int('widget-margin-y') * scale);
        this._card.set_position(x, y);
    }

    // List layout: cap the card at the monitor's work area and let the
    // provider list scroll inside it. A height is set only when it changes,
    // because each change re-queues _position through notify::size.
    _fitList(areaHeight, marginY, scale) {
        const scroll = this._scroll;
        if (!scroll)
            return;
        const [, content] = scroll.child.get_preferred_height(-1);
        const [, card] = this._card.get_preferred_height(-1);
        const [, current] = scroll.get_preferred_height(-1);
        const wanted = listScrollHeight(content, card - current, areaHeight, marginY, 120 * scale);
        const set = scroll.natural_height_set ? scroll.natural_height : -1;
        const previousScroll = this._scrollToRestore;
        this._scrollToRestore = 0;
        if (wanted > 0 && previousScroll > 0) {
            // The new list might first have an unbounded allocation. Wait for
            // the capped viewport to scroll before restoring its old offset.
            const adjustment = scroll.vadjustment;
            const restore = adjustment.connect('changed', () => {
                if (adjustment.page_size <= 0 || adjustment.upper <= adjustment.page_size)
                    return;
                adjustment.disconnect(restore);
                adjustment.value = previousScroll;
            });
        }
        if (wanted !== set)
            scroll.set_height(wanted);
    }
}
