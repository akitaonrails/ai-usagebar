import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {runInNewContext} from 'node:vm';
import {compactRows} from './metric-context.js';
import {parseReport} from './report-model.js';
import {listScrollHeight, selectEntries} from './widget-model.js';

const read = name => readFileSync(new URL(`./${name}`, import.meta.url), 'utf8');
const source = read('extension.js');
const viewSource = read('entry-view.js');
const helper = viewSource.match(/\r?\nexport function verticalBox\([^)]*\) \{\r?\n[\s\S]*?\r?\n\}\r?\n/);
assert.ok(helper, 'vertical layouts must handle both Shell property names');
for (const other of [source, viewSource.replace(helper[0], ''), read('desktop-widget.js')])
    assert.doesNotMatch(other, /\b(?:orientation|vertical)\s*:/);

// Execute the actual helper against each API shape. Unsupported properties
// throw, as GJS does, and the caller's layout properties must survive.
for (const modern of [false, true]) {
    const result = runInNewContext(`${helper[0].replace('export ', '')}\nverticalBox({x_expand: true});`, {
        HAS_ORIENTATION: modern,
        Clutter: {Orientation: {VERTICAL: 1}},
        St: {BoxLayout: class {
            constructor(props) {
                assert.ok(!((modern ? 'vertical' : 'orientation') in props));
                Object.assign(this, props);
            }
        }},
    });
    assert.equal(result.x_expand, true);
    assert.equal(modern ? result.orientation : result.vertical, modern ? 1 : true);
}

// The top bar swaps its label for an icon when there is nothing to draw. That
// only holds if every panel write goes through the helper that makes the swap.
const panelWrites = source.match(/\b_label\.clutter_text\.set_markup\(/g) ?? [];
assert.equal(panelWrites.length, 1, 'top-bar markup must go through _setPanelMarkup');
assert.match(source, /\n {4}_setPanelMarkup\(markup\) \{\n[\s\S]*?this\._label\.clutter_text\.set_markup\(markup\);/);

// Every vendor switch off in prefs stores vendor='', and the panel must agree:
// no indicators at all, not a silent Anthropic fallback. The gschema default
// stays 'anthropic', so only an explicit choice produces the empty list.
const vendorsSrc = source.match(/\n {4}_vendors\(\) \{\n[\s\S]*?\n {4}\}/);
assert.ok(vendorsSrc, 'extension.js must keep a _vendors()');
assert.doesNotMatch(vendorsSrc[0], /'anthropic'/, 'an empty vendor list must not fall back to anthropic');
const Extension = runInNewContext(`(class { ${vendorsSrc[0]} })`, {});
const ext = new Extension();
// Cross-realm arrays fail deepStrictEqual prototype checks; re-home them.
const vendorsOf = s => {
    ext._settings = {get_string: () => s};
    return [...ext._vendors()];
};
assert.deepEqual(vendorsOf(''), []);
assert.deepEqual(vendorsOf('anthropic, openai ,anthropic'), ['anthropic', 'openai']);

// The brand mark is prepended in _init, so the empty-markup state must not
// assign the same gicon to _icon too — that drew two identical marks side by
// side. The icon slot is the generic stand-in for vendors with no mark file.
assert.doesNotMatch(source, /this\._icon\.gicon\s*=/,
    'the empty-bar state must not re-assign the prepended brand mark to _icon');
assert.match(source, /this\._icon\.icon_name = 'application-x-executable-symbolic'/,
    'the no-mark fallback icon stays');

// The tabbed menu supersedes provider submenus, but the three existing menu
// appearance settings remain live upgrade-compatible controls.
for (const key of ['menu-summary-style', 'menu-show-icons', 'menu-compact']) {
    assert.match(source, new RegExp(`get_(?:string|boolean)\\('${key}'\\)`),
        `${key} must still affect the tabbed menu`);
    assert.match(source, new RegExp(`'${key}'`),
        `${key} must trigger an immediate redraw`);
}
assert.match(source, /entries\.find\(e => e\.id === this\._tab\) \|\| entries\[0\]/,
    'the selected provider tab must survive report redraws and fall back safely');

// Run the actual menu and desktop paint paths with inert St actors.
class Widget {
    children = [];
    clutter_text = {};
    constructor(props) { Object.assign(this, props); }
    add_child(child) { this.children.push(child); }
    destroy_all_children() { this.children.length = 0; }
    set_style_class_name(name) { this.style_class = name; }
    connect(signal, handler) { this[signal] = handler; }
}
class ScrollView extends Widget {
    vadjustment = {
        value: 0, upper: 0, page_size: 0, handler: null,
        connect(signal, fn) { assert.equal(signal, 'changed'); this.handler = fn; return 1; },
        disconnect(id) { assert.equal(id, 1); this.handler = null; },
    };
    get_preferred_height() { return [0, this.natural_height ?? 900]; }
    set_height(value) { this.natural_height = value; this.natural_height_set = value !== -1; }
}
const noImports = source => source.replace(/^import [\s\S]*?;\n/gm, '').replace(/^export (?:default )?/gm, '');
const runtime = {
    GObject: {Object: {find_property: () => ({})}, registerClass: value => value},
    St: {BoxLayout: Widget, Label: Widget, Button: Widget, Icon: Widget, ScrollView, Widget,
        PolicyType: {}},
    Clutter: {ActorAlign: {}, Orientation: {}},
    Pango: {WrapMode: {}, EllipsizeMode: {}},
    PanelMenu: {Button: class {}},
    Extension: class {},
    compactRows,
    selectEntries,
    listScrollHeight,
    Date: {now: () => 120000},
};
const [Menu, Desktop] = runInNewContext(
    [viewSource, source, read('desktop-widget.js')].map(noImports).join('\n') +
        '\n[Indicator, DesktopWidget];', runtime);
const report = parseReport(JSON.stringify({entries: [
    {id: 'custom:example@work', display_name: 'Work', plan: 'Pro', stale: true,
        sections: [{type: 'metric', label: 'Quota', percent: 42},
            {type: 'block', label: 'Breakdown', body: ['Example details']}]},
    {id: 'custom:example@home', display_name: 'Home', stale: 'true', sections: []},
    {id: 'custom:example@lab', display_name: 'Lab', error: 'No API key', sections: []},
]}));
const texts = actor => [actor.text, ...actor.children.flatMap(texts)].filter(Boolean);
for (const [View, paint, panelKey] of [
    [Menu, (view, value) => view._paintReport(value), '_panel'],
    [Desktop, (view, value) => { view._report = value; view._paint(); }, '_card'],
]) {
    const view = Object.assign(Object.create(View.prototype), {
        [panelKey]: new Widget(),
        _settings: {get_boolean: key => key === 'menu-compact', get_string: () => ''},
        _queuePosition: () => {},
        _tab: 'custom:example@work',
        _reportAt: 120000,
    });
    const panel = view[panelKey];
    const header = () => panel.children.find(child => child.style_class === 'aiub-header');
    const select = id => { view._tab = id; paint(view, report); };
    paint(view, report);
    assert.match(panel.style_class, /\baiub-compact\b/);
    assert.deepEqual(texts(header()), ['Work', 'PRO', 'Cached', '42%']);
    if (View === Menu) {
        view._panelError = 'Could not refresh';
        paint(view, report);
        assert.ok(texts(panel).includes('Top bar: Could not refresh'));
        assert.ok(texts(header()).includes('Cached'));
        view._panelError = '';
        assert.ok(texts(panel).includes('Checked just now'));
        view._reportAt = 60000;
        paint(view, report);
        assert.ok(texts(panel).includes('Checked 1m ago'));
        view._reportAt = 0;
        paint(view, report);
        assert.equal(panel.children.some(child => child.style_class === 'aiub-footer'), false);
    } else {
        assert.equal(texts(panel).includes('Example details'), false, 'desktop details stay hidden');
    }
    select('custom:example@home');
    assert.deepEqual(texts(header()), ['Home']);
    select('custom:example@lab');
    assert.deepEqual(texts(header()), ['Lab']);
    assert.ok(texts(panel).includes('No API key'));
    paint(view, {ok: false, error: 'Report failed', entries: []});
    assert.deepEqual(texts(panel), ['Report failed']);
}

const listView = Object.assign(Object.create(Desktop.prototype), {
    _card: new Widget(),
    _report: report,
    _settings: {
        get_boolean: () => false,
        get_string: key => key === 'widget-layout' ? 'list' : '',
    },
    _queuePosition: () => {},
});
listView._paint();
const firstScroll = listView._scroll;
assert.ok(firstScroll instanceof ScrollView);
assert.equal(listView._card.children.length, 2, 'the first header stays above the list');
assert.deepEqual(texts(firstScroll.child).filter(text => text === 'Home' || text === 'Lab'),
    ['Home', 'Lab'], 'later headlines follow the configured order');
assert.equal(firstScroll.child.children.filter(actor => actor.style_class === 'aiub-desktop-separator').length, 2);

firstScroll.vadjustment.value = 250;
listView._paint(true);
const repainted = listView._scroll;
assert.notEqual(repainted, firstScroll);
repainted.child.get_preferred_height = () => [0, 900];
listView._card.get_preferred_height = () => [0, repainted.get_preferred_height()[1] + 100];
listView._fitList(500, 30, 1);
assert.equal(repainted.natural_height, 340);
const scroll = repainted.vadjustment;
scroll.page_size = scroll.upper = 900;
scroll.handler?.();
assert.equal(scroll.value, 0, 'do not restore into an unbounded temporary allocation');
scroll.page_size = 340;
scroll.handler?.();
assert.equal(scroll.value, 250, 'restore the old offset once the viewport can scroll');
assert.equal(scroll.handler, null, 'future layout changes must not reset manual scrolling');

const prefsSource = readFileSync(new URL('./prefs.js', import.meta.url), 'utf8');
assert.match(prefsSource, /vendorList = \[[^\]]*'supergrok'/s,
    'SuperGrok must be available in the top-bar provider switches');

console.log('GNOME layout compatibility tests passed');
