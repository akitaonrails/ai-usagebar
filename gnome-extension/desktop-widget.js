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
import {cornerPosition, selectEntries} from './widget-model.js';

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
        else if (key.startsWith('widget-margin') || key === 'widget-corner')
            this._queuePosition();
        else if (key.startsWith('menu-') || key.startsWith('color-') ||
            key === 'widget-providers' || key === 'widget-show-details')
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
            this._paint();
        };
        runJob(this._job, [resolveBinary(this._settings), 'usage', '--json'], {
            again: () => this._refresh(),
            failed: (short, detail) =>
                show({ok: false, error: errorLine(short, detail), entries: []}),
            done: (out, err, ok) =>
                show(!out.trim() && !ok ? commandFailure(err) : parseReport(out)),
        }, () => this._destroyed);
    }

    _paint() {
        const card = this._card;
        const compact = this._settings.get_boolean('menu-compact');
        card.set_style_class_name(`aiub-panel aiub-desktop${compact ? ' aiub-compact' : ''}`);
        card.destroy_all_children();

        const report = this._report;
        const entries = report?.ok
            ? selectEntries(report.entries, this._settings.get_string('widget-providers'))
            : [];
        if (entries.length === 0) {
            const message = !report ? 'Loading…' : report.ok ? 'No providers to show' : report.error;
            card.add_child(wrappedLabel(message, 'aiub-detail'));
        }

        if (entries.length) {
            const entry = entries.find(e => e.id === this._tab) || entries[0];
            this._tab = entry.id;
            card.add_child(this._header(entry));
            if (entries.length > 1) {
                card.add_child(entryTabs(entries, entry.id, id => {
                    this._tab = id;
                    this._paint();
                }, {scrollbar: false}));
            }
            card.add_child(entryBody(entry, readColors(this._settings), {
                showBars: this._settings.get_string('menu-summary-style') === 'bars',
                barWidth: BAR_WIDTH,
                details: this._settings.get_boolean('widget-show-details'),
            }));
        }
        this._queuePosition();
    }

    _header(entry) {
        const mark = this._settings.get_boolean('menu-show-icons')
            ? this._markIcon(entry.brand)
            : null;
        const header = entryHeader(entry, mark);
        header.add_child(iconButton('view-refresh-symbolic', 'Refresh now', () => this._refresh()));
        header.add_child(iconButton('emblem-system-symbolic', 'Settings', () => this._openPrefs()));
        return header;
    }

    // Keep the card just above the highest desktop window (desktop-icon
    // extensions cover the screen with one), or above the wallpaper.
    _restack() {
        const desktop = global.get_window_actors().filter(actor =>
            actor.get_parent() === global.window_group &&
            actor.meta_window?.get_window_type() === Meta.WindowType.DESKTOP);
        const children = global.window_group.get_children();
        let below = Main.layoutManager._backgroundGroup;
        for (const actor of desktop) {
            if (children.indexOf(actor) > children.indexOf(below))
                below = actor;
        }
        if (this._card.get_previous_sibling() !== below)
            global.window_group.set_child_above_sibling(this._card, below);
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
        const monitor = Main.layoutManager.primaryIndex;
        if (monitor < 0)
            return;
        const scale = St.ThemeContext.get_for_stage(global.stage).scale_factor;
        const [, , width, height] = this._card.get_preferred_size();
        const [x, y] = cornerPosition(
            Main.layoutManager.getWorkAreaForMonitor(monitor),
            {width, height},
            this._settings.get_string('widget-corner'),
            this._settings.get_int('widget-margin-x') * scale,
            this._settings.get_int('widget-margin-y') * scale);
        this._card.set_position(x, y);
    }
}
