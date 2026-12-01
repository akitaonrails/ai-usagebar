import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {cornerPosition, selectEntries} from './widget-model.js';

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
assert.deepEqual(cornerPosition(area, {width: 1200, height: 900}, 'bottom-right', 10, 20), [100, 30]);

// The widget is opt-in, and every timer, process and signal it starts is
// released when it is destroyed.
const read = name => readFileSync(new URL(`./${name}`, import.meta.url), 'utf8');
const schema = read('schemas/org.gnome.shell.extensions.ai-usagebar.gschema.xml');
assert.match(schema, /name="show-desktop-widget" type="b">\s*<default>false<\/default>/);
const widget = read('desktop-widget.js');
for (const release of [/stopJob\(this\._job\)/, /GLib\.source_remove\(this\._timer\)/,
    /GLib\.source_remove\(this\._idle\)/, /this\._settings\.disconnectObject\(this\)/,
    /Main\.layoutManager\.disconnectObject\(this\)/, /global\.display\.disconnectObject\(this\)/, /this\._card\.destroy\(\)/])
    assert.match(widget, release);
assert.match(read('extension.js'), /disable\(\) \{[\s\S]*?this\._widget\?\.destroy\(\)/);

console.log('GNOME desktop widget tests passed');
