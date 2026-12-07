// Pure helpers for the desktop widget.

// Report entries to draw, in the order `list` names them. An empty list means
// every entry, in report order. Matching is by entry id, so a named account
// ("openai@work") is listed by that full id.
export function selectEntries(entries, list) {
    const wanted = [...new Set(String(list || '').split(',').map(id => id.trim()).filter(Boolean))];
    if (wanted.length === 0)
        return entries;
    return wanted.map(id => entries.find(entry => entry.id === id)).filter(Boolean);
}

// Shell monitor index for the `widget-monitor` setting: 0 means the primary
// monitor, n the n-th monitor (index n - 1). A monitor that is not connected
// falls back to the primary one.
export function widgetMonitorIndex(setting, primaryIndex, monitorCount) {
    const index = Number(setting) - 1;
    return Number.isInteger(index) && index >= 0 && index < monitorCount ? index : primaryIndex;
}

// Height for the list layout's scroll area: its natural `content` height while
// the card fits the monitor's work area (`areaHeight` less `marginY` above and
// below), otherwise what is left after the card's fixed `chrome`. Give the
// list priority over the margins up to `minimum`, but never exceed the
// actual room on the monitor. -1 is Clutter's natural-height sentinel.
export function listScrollHeight(content, chrome, areaHeight, marginY, minimum = 120) {
    const available = Math.max(0, Math.floor(areaHeight - chrome));
    const room = Math.min(available, Math.max(minimum, available - 2 * Math.max(0, marginY)));
    return content <= room ? -1 : room;
}

// Top-left coordinate that puts a box of `size` in `corner` of `area`. A box
// larger than the area stays anchored at the area's top or left edge.
export function cornerPosition(area, size, corner, marginX, marginY) {
    const [vertical, horizontal] = String(corner).split('-');
    const availableX = Math.max(0, area.width - size.width);
    const availableY = Math.max(0, area.height - size.height);
    const dx = Math.min(availableX, Math.max(0, marginX));
    const dy = Math.min(availableY, Math.max(0, marginY));
    return [
        area.x + (horizontal === 'left' ? dx : availableX - dx),
        area.y + (vertical === 'bottom' ? availableY - dy : dy),
    ];
}
