import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {runInNewContext} from 'node:vm';
import {cornerPosition, listScrollHeight, selectEntries, widgetMonitorIndex} from './widget-model.js';

const entries = [{id: 'anthropic'}, {id: 'openai@work'}, {id: 'zai'}];
const ids = list => selectEntries(entries, list).map(e => e.id);
assert.deepEqual(ids(''), ['anthropic', 'openai@work', 'zai']);
assert.deepEqual(ids(' , '), ['anthropic', 'openai@work', 'zai']);
assert.deepEqual(ids('openai@work, anthropic,openai@work'), ['openai@work', 'anthropic']);
assert.deepEqual(ids('missing'), []);

const area = {x: 100, y: 30, width: 1000, height: 800};
const size = {width: 400, height: 300};
assert.deepEqual(cornerPosition(area, size, 'top-left', 10, 20), [110, 50]);
assert.deepEqual(cornerPosition(area, size, 'top-right', 10, 20), [690, 50]);
assert.deepEqual(cornerPosition(area, size, 'bottom-left', 10, 20), [110, 510]);
assert.deepEqual(cornerPosition(area, size, 'bottom-right', 10, 20), [690, 510]);
assert.deepEqual(cornerPosition(area, size, 'top-left', 2000, 2000), [700, 530]);
assert.deepEqual(cornerPosition(area, size, 'bottom-left', 2000, 2000), [700, 30]);
assert.deepEqual(cornerPosition(area, size, 'top-right', -10, -20), [700, 30]);
assert.deepEqual(cornerPosition(area, {width: 1200, height: 900}, 'bottom-right', 10, 20), [100, 30]);

// The widget is opt-in, and every timer, process and signal it starts is
// released when it is destroyed.
const read = name => readFileSync(new URL(`./${name}`, import.meta.url), 'utf8');
const schema = read('schemas/org.gnome.shell.extensions.ai-usagebar.gschema.xml');
assert.match(schema, /name="show-desktop-widget" type="b">\s*<default>false<\/default>/);
const widget = read('desktop-widget.js');

// Exercise the actual restacking method against window-group ordering. Clutter
// rejects a sibling owned by another actor; a null sibling in the "above"
// call moves the card to the top, not behind normal windows.
class Background {}
const background = new Background();
const card = {};
const desktop = {meta_window: {get_window_type: () => 'DESKTOP'}};
const normal = {meta_window: {get_window_type: () => 'NORMAL'}};
const outside = {meta_window: {get_window_type: () => 'DESKTOP'}};
const cases = [
    [[background, desktop, normal, card], 'above', desktop],
    [[background, normal, card], 'above', background],
    [[normal, card], 'below', null],
    [[card, normal], null, null],
    [[background, card, normal], null, null],
];
for (const [children, direction, sibling] of cases) {
    const group = {
        get_children: () => [...children],
        set_child_above_sibling: (child, below) => calls.push(['above', child, below]),
        set_child_below_sibling: (child, above) => calls.push(['below', child, above]),
    };
    for (const actor of [...children, outside])
        actor.get_parent = () => actor === outside ? null : group;
    card.get_previous_sibling = () => children[children.indexOf(card) - 1] ?? null;
    const calls = [];
    const FakeWidget = runInNewContext(
        widget.slice(widget.indexOf('export class DesktopWidget')).replace('export class', 'class') +
        '\nDesktopWidget;',
        {
            global: {window_group: group, get_window_actors: () => [desktop, normal, outside]},
            Main: {layoutManager: {_backgroundGroup: new Background()}},
            Meta: {WindowType: {DESKTOP: 'DESKTOP'}, BackgroundGroup: Background},
        });
    FakeWidget.prototype._restack.call({_card: card});
    assert.deepEqual(calls, direction ? [[direction, card, sibling]] : []);
}

for (const release of [/stopJob\(this\._job\)/, /GLib\.source_remove\(this\._timer\)/,
    /GLib\.source_remove\(this\._idle\)/, /this\._settings\.disconnectObject\(this\)/,
    /Main\.layoutManager\.disconnectObject\(this\)/, /global\.display\.disconnectObject\(this\)/, /this\._card\.destroy\(\)/])
    assert.match(widget, release);
assert.match(read('extension.js'), /disable\(\) \{[\s\S]*?this\._widget\?\.destroy\(\)/);

assert.equal(widgetMonitorIndex(0, 1, 2), 1);
assert.equal(widgetMonitorIndex(1, 1, 2), 0);
assert.equal(widgetMonitorIndex(2, 0, 2), 1);
assert.equal(widgetMonitorIndex(3, 0, 2), 0);
assert.equal(widgetMonitorIndex(2, 0, 1), 0);

assert.equal(listScrollHeight(300, 100, 1000, 32), -1);
assert.equal(listScrollHeight(900, 100, 1000, 32), 836);
assert.equal(listScrollHeight(900, 100, 400, 200), 120);
assert.equal(listScrollHeight(900, 100, 150, 200), 50, 'the scroll floor must fit the work area');
assert.equal(listScrollHeight(900, 100, 80, 20), 0, 'fixed card chrome has no scroll room');
assert.equal(listScrollHeight(836, 100, 1000, 32), -1);

console.log('GNOME desktop widget tests passed');
