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
