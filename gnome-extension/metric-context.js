// Keep the supplied heading when displaying metrics without their context
// rows. One pool can have separate session and weekly rows.
export function contextualMetrics(rows) {
    const metrics = [];
    let heading = '';
    for (const row of rows) {
        if (row.type === 'group') {
            // Explicit groups travel on their metrics, not on subsequent
            // ungrouped rows.
            heading = '';
        } else if (row.type === 'text' && !row.value) {
            heading = row.label;
        } else if (row.type === 'metric') {
            const context = row.group || heading;
            metrics.push({...row, label: context && context !== row.label
                ? `${context} · ${row.label}` : row.label});
        } else {
            heading = '';
        }
    }
    return metrics;
}

export function compactRows(rows) {
    const metrics = contextualMetrics(rows);
    return metrics.length ? metrics : rows;
}
