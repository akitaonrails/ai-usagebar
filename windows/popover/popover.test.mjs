import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import {
  accountSwitchFor,
  desktopPreparation,
  formatDuration,
  hexColor,
  groupDisplayName,
  incidentTone,
  nextUpdateLabel,
  parseHostPayload,
  providerState,
  projectCards,
  resetLabel,
  friendlyError,
  keyCheckError,
  keyDialogPhase,
  KEY_CHECK_NO_ANSWER_MS,
  signInPhase,
  SIGN_IN_NO_ANSWER_MS,
  countdownText,
  explainError,
  displayPlan,
  leftLabel,
  emptyLayout,
  memoryStorage,
  loadLayout,
  saveLayout,
  syncLayout,
  applyCardLayout,
  orderedCards,
  moveCardBefore,
  nudgeCard,
  visibleRowsFor,
  cardHasExtras,
  rowKey,
  mergeRowPrefs,
  keepAbsentRowPlaces,
  defaultRowPrefs,
  quotaLabel,
  quotaAlternate,
  headlineLabel,
  headlineAlternate,
  providerListRows,
  providerOf,
  reorderProviderRows,
  providerGroups,
  expandGroupOrder,
  activeAccountTab,
  accountLabel,
  metricsCountText,
  multiAccountSubtitle,
  addAccountDecision,
  seedLayout,
  hintPending,
  absorbPayload,
  setRowEnabled,
  hiddenMetricKeys,
  prefsForCard,
  moveRowToList,
  LAYOUT_KEY,
  normalizeLayout,
  meterColor,
  paceNote,
  paceVerdict,
  resetText,
  resetAlternate,
  formatResetExact,
  formatResetCreditDate,
  resetCreditDetails,
  condensedTextRowIndexes,
  providerIconId,
  initialsGlyph,
  metricCount,
  sendCommand,
  resolvedTheme,
  themeCommand,
  emptyPayload,
  pace,
  paceText,
  paceTickPercent,
  paceVisible,
  usageGoal,
  usageGoalPercent,
  prettyMetricLabel,
  shortcutFromKeyEvent,
  displayShortcut,
  popoverShortcut,
  tabShortcutDigit,
  shortcutBlocked,
  escapeAction,
  defaultStars,
  toggleStar,
  metricRowKey,
  paceWarmupMs,
  paceWarmupText,
  paceWarmupHint,
  isStarred,
  seedStars,
  stripCommand,
  MAX_STARS_PER_PROVIDER,
  expirySeverity,
  providerLinks,
  isHttpUrl,
  formatAgo,
  updateStatusLabel,
  updateBannerPending,
  updateModeLabel,
  updateAction,
  updateMessage,
  bannerMessage,
  optionsMenuLabels,
  menuAction,
} from './src/model.js';
import { measurePanelHeight } from './src/panel-size.js';
import {
  buildCardSvg,
  CARD_IMAGE_SCALE,
  createCopyRegistry,
  findCardElement,
  IMAGE_COPIED_TIMEOUT_MS,
  namespacedCardHtml,
  PNG_DATA_URL_PREFIX,
  serializeCardHtml,
  stripPngDataUrlPrefix,
} from './src/lib/cardImage.ts';

const englishMessages = JSON.parse(readFileSync(new URL('./messages/en.json', import.meta.url), 'utf8'));

{
  const fixture = JSON.parse(readFileSync(new URL('../../tests/fixtures/grokbot_paced_report.json', import.meta.url), 'utf8'));
  const now = Date.parse('2026-09-25T12:00:00Z');
  const row = projectCards(parseHostPayload(fixture), now)[0].rows[0];
  const projected = pace(row, now);
  assert.equal(projected.elapsedPercent, 50);
  assert.equal(projected.state, 'behind');
  assert.match(paceText(projected, now), /Limit/);
  assert.equal(pace({...row, window: undefined}, now), null);
}

{
  const fixture = JSON.parse(readFileSync(new URL('../../tests/fixtures/cursor_paced_report.json', import.meta.url), 'utf8'));
  const now = Date.parse('2026-09-25T12:00:00Z');
  const [ahead, behind] = projectCards(parseHostPayload(fixture), now)[0].rows;
  assert.equal(pace(ahead, now).elapsedPercent, 50);
  assert.equal(pace(ahead, now).state, 'behind');
  assert.equal(pace(behind, now).elapsedPercent, 50);
  assert.notEqual(pace(behind, now).state, 'behind');
  assert.equal(pace({...ahead, window: undefined}, now), null);
}

// The page declares an empty icon, so the WebView never asks the tray for /favicon.ico: the
// custom protocol serves only the page, its script and its stylesheet, and the request logged
// a 404 in the popover's console on every open.
{
  const page = readFileSync(new URL('./index.html', import.meta.url), 'utf8');
  assert.match(page, /<link rel="icon" href="data:," \/>/);
}

const portugueseMessages = JSON.parse(readFileSync(new URL('./messages/pt-BR.json', import.meta.url), 'utf8'));
assert.deepEqual(Object.keys(portugueseMessages).sort(), Object.keys(englishMessages).sort());
assert.ok(Object.values(englishMessages).every((value) => typeof value === 'string' && value.trim()));
assert.ok(Object.values(portugueseMessages).every((value) => typeof value === 'string' && value.trim()));
assert.equal(englishMessages.menu_bar_shows_hint, "App Icon shows the app's gauge. Chart and Logos show every provider's starred metrics. Quattro shows the selected provider's highest usage.");
assert.equal(portugueseMessages.menu_bar_shows_hint, "Ícone do app mostra o medidor do aplicativo. Gráfico e Logotipos mostram as métricas marcadas de todos os provedores. Quattro mostra o maior uso do provedor selecionado.");
for (const key of ['focused_provider', 'highest_consumption', 'usage_window']) {
  assert.equal(Object.hasOwn(englishMessages, key), false);
  assert.equal(Object.hasOwn(portugueseMessages, key), false);
}

// The native window can retain a tall viewport while WebView2 is hidden. Its
// stretched scroll region must not become the next requested panel height.
const intrinsicContent = { offsetHeight: 420, scrollHeight: 510 };
const stretchedScroller = { dataset: { scroll: '' }, offsetHeight: 900 };
const footerChrome = { dataset: {}, offsetHeight: 44 };
assert.equal(measurePanelHeight({
  children: [stretchedScroller, footerChrome],
  querySelector: () => intrinsicContent,
}), 554);

const report = {
  version: '1.10.0',
  generated_at: 1_000,
  next_refresh_at: 61_000,
  startup_enabled: true,
  host_error: null,
  menu_bar_show_all: false,
  menu_bar_hide_value: true,
  menu_bar_names: 'short',
  menu_bar_look: 'quattro',
  accent: { light: '#123456', dark: '#ABCDEF' },
  primary: 'anthropic',
  entries: [
    {
      id: 'anthropic',
      display_name: 'Claude',
      short_name: 'cld',
      plan: 'Team 5x',
      status: 'ready',
      error: null,
      stale: false,
      sections: [
        {
          type: 'metric',
          label: 'Weekly',
          percent: 19,
          value: '19%',
          detail: 'Resets in 1d 16h',
          severity: 'low',
          reset_at: '2026-09-05T00:00:00Z',
        },
        {
          type: 'text',
          label: 'Balance',
          value: '$12.50',
        },
        { type: 'spacer' },
      ],
    },
  ],
};

const payload = parseHostPayload(report);
assert.equal(payload.version, '1.10.0');
assert.equal(payload.startupEnabled, true);
assert.equal(Object.hasOwn(payload, 'menuBarShowAll'), false);
assert.equal(Object.hasOwn(payload, 'menuBarHideValue'), false);
assert.equal(Object.hasOwn(payload, 'menuBarNames'), false);
assert.equal(payload.menuBarLook, 'quattro');
// ASSERT: an unknown or missing look reads as the default chart, never as a blank one.
assert.equal(parseHostPayload({ menu_bar_look: 'sparkles' }).menuBarLook, 'chart');
assert.equal(parseHostPayload({}).menuBarLook, 'chart');
assert.equal(emptyPayload('').menuBarLook, 'chart');
assert.equal(parseHostPayload({ menu_bar_look: 'logos' }).menuBarLook, 'logos');
// Mutation captured: treating icon as unknown resets the host-selected mode to Chart.
assert.equal(parseHostPayload({ menu_bar_look: 'icon' }).menuBarLook, 'icon');
assert.equal(parseHostPayload({ menu_bar_look: 'quattro' }).menuBarLook, 'quattro');
// The host only reports `quattro`; the 1.32.0 spelling is read on the Rust side, so `name` is unknown here.
assert.equal(parseHostPayload({ menu_bar_look: 'name' }).menuBarLook, 'chart');
// The Quattro look's short name is on unless the host says otherwise.
assert.equal(parseHostPayload({}).menuBarShortName, true);
assert.equal(emptyPayload('').menuBarShortName, true);
assert.equal(parseHostPayload({ menu_bar_short_name: false }).menuBarShortName, false);
assert.equal(parseHostPayload({ menu_bar_short_name: 'no' }).menuBarShortName, true);
assert.deepEqual(payload.accent, { light: '#123456', dark: '#abcdef' });
// ASSERT: malformed, partial, and non-object accent data cannot set either CSS color.
assert.equal(parseHostPayload({ accent: { light: '#112233', dark: 'bad' } }).accent, null);
assert.equal(parseHostPayload({ accent: { light: '#112233' } }).accent, null);
assert.equal(parseHostPayload({ accent: ['#112233', '#445566'] }).accent, null);
assert.equal(emptyPayload('').accent, null);
{
  const appearance = {
    mode: 'light',
    rounding: 6,
    colors: { background: '#AABBCC', dark_foreground: '#112233', unsupported: '#abcdef' },
  };
  const parsed = parseHostPayload(JSON.stringify({ os: 'linux', desktop: 'omarchy', omarchy: appearance }));
  assert.equal(parsed.os, 'linux');
  assert.equal(parsed.desktop, 'omarchy');
  assert.deepEqual(parsed.omarchy, {
    mode: 'light', rounding: 6,
    colors: { background: '#aabbcc', dark_foreground: '#112233' },
  });
  assert.deepEqual(
    parseHostPayload({ omarchy: { mode: 'dark', rounding: 0, colors: {} } }).omarchy,
    { mode: 'dark', rounding: 0, colors: {} },
  );
  assert.equal(parseHostPayload({ omarchy: { ...appearance, rounding: 40 } }).omarchy.rounding, 40);
  for (const desktop of ['Omarchy', ' omarchy', 'linux', ['omarchy'], null]) {
    assert.equal(parseHostPayload({ desktop }).desktop, '');
  }
  for (const invalid of [
    null, [], {}, 'omarchy', { ...appearance, mode: 'system' },
    { ...appearance, colors: [] }, { ...appearance, colors: new Date(0) },
    ...['#abc', '123456', '#123456\n', '#11223344', '#12345z', ['#112233']]
      .map((background) => ({ ...appearance, colors: { background } })),
    ...[-1, 41, 2.5, '6'].map((rounding) => ({ ...appearance, rounding })),
  ]) {
    assert.equal(parseHostPayload({ omarchy: invalid }).omarchy, null, JSON.stringify(invalid));
  }
  assert.equal(emptyPayload('').desktop, '');
  assert.equal(emptyPayload('').omarchy, null);
}
assert.equal(Object.hasOwn(emptyPayload(''), 'menuBarShowAll'), false);
assert.equal(Object.hasOwn(emptyPayload(''), 'menuBarHideValue'), false);
assert.equal(Object.hasOwn(emptyPayload(''), 'menuBarNames'), false);
assert.equal(payload.notificationsEnabled, true);
assert.equal(payload.notificationsThreshold, 97);
assert.equal(parseHostPayload({ notifications_enabled: false, notifications_threshold: 85 }).notificationsEnabled, false);
assert.equal(parseHostPayload({ notifications_threshold: 85 }).notificationsThreshold, 85);
assert.equal(parseHostPayload({ notifications_threshold: 101 }).notificationsThreshold, 97);
assert.equal(payload.entries.length, 1);
assert.equal(payload.entries[0].displayName, 'Claude');
assert.equal(payload.entries[0].sections.length, 2); // spacer dropped

assert.equal(formatDuration(0), 'now');
assert.equal(formatDuration(90_000), '1m');
assert.equal(formatDuration(3_600_000 + 120_000), '1h 2m');
assert.equal(formatDuration(2 * 86_400_000 + 3_600_000), '2d 1h');
assert.equal(formatDuration(0, 'pt-BR'), 'agora');
assert.equal(formatDuration(90_000, 'pt-BR'), '1m');

const cards = projectCards(payload, Date.parse('2026-09-04T00:00:00Z'));
assert.equal(cards.length, 1);
assert.equal(cards[0].title, 'Claude');
assert.equal(cards[0].plan, 'Team 5x');
assert.equal(cards[0].rows[0].kind, 'metric');
assert.equal(cards[0].rows[0].leftPercent, 81);
assert.equal(cards[0].rows[0].usedPercent, 19);
assert.equal(cards[0].rows[0].reset, 'Resets in 1d 0h');
assert.equal(cards[0].rows[1].kind, 'text');
assert.equal(cards[0].rows[1].value, '$12.50');

assert.equal(
  resetLabel({ type: 'metric', resetAt: '', detail: 'Resets in 3h' }, 0),
  'Resets in 3h',
);

assert.equal(nextUpdateLabel(payload, 1_000), 'Next update in 1m');
assert.equal(nextUpdateLabel(payload, 61_000), 'Updating…');
assert.equal(nextUpdateLabel(payload, 1_000, 'pt-BR'), 'Próxima atualização em 1m');
assert.equal(nextUpdateLabel(payload, 61_000, 'pt-BR'), 'Atualizando…');
assert.equal(updateMessage({ state: 'checking' }, 'pt-BR'), 'Procurando uma versão mais recente…');
// Without a version each language words "the new version" itself, never an English splice.
assert.equal(updateMessage({ state: 'available', installable: true }, 'pt-BR'), 'A nova versão do AI Usage está pronta para instalar.');
assert.equal(updateMessage({ state: 'downloading' }, 'pt-BR'), 'Baixando a nova versão…');
assert.equal(updateMessage({ state: 'downloading' }), 'Downloading the new version…');
// A diagnosis that is only a path cleans to nothing: the fallback hint is translated too.
assert.equal(explainError('/Users/someone/.config/x', 'zai', 'pt-BR').hint, 'Nenhum detalhe foi informado.');

const bad = parseHostPayload('{');
assert.equal(bad.hostError.includes('valid JSON'), true);
assert.equal(bad.entries.length, 0);

const stripped = parseHostPayload({
  version: '1',
  entries: [{
    id: 'x',
    display_name: 'Hi\u0007 there',
    sections: [{ type: 'metric', label: 'S', percent: 150, severity: 'nope' }],
  }],
});
assert.equal(stripped.entries[0].displayName.includes('\u0007'), false);
assert.equal(stripped.entries[0].sections[0].percent, 100);
assert.equal(stripped.entries[0].sections[0].severity, 'low');

const failed = parseHostPayload({
  host_error: 'no vendors enabled',
  entries: [{ id: 'openai', display_name: 'Codex', status: 'error', error: 'not signed in', sections: [] }],
});
assert.equal(failed.hostError, 'no vendors enabled');
assert.equal(failed.entries[0].status, 'error');
assert.equal(failed.entries[0].error, 'not signed in');

const errored = parseHostPayload({
  entries: [{
    id: 'openai',
    display_name: 'Codex',
    status: 'error',
    error: 'not signed in',
      sign_in: 'Run `codex login` in a terminal, then Refresh.',
    stale: true,
    sections: [],
  }],
});
const errorCards = projectCards(errored, 0);
assert.equal(errorCards[0].errorTitle, 'Sign-in expired');
assert.equal(errorCards[0].errorHint, 'Run `codex login` in a terminal, then Refresh.');
assert.equal(errorCards[0].error, 'Sign-in expired. Run `codex login` in a terminal, then Refresh.');
assert.equal(errorCards[0].errorDetail, 'not signed in');
assert.equal(errorCards[0].stale, true);
assert.equal(errorCards[0].rows.length, 0);

const claudeErrored = parseHostPayload({
  entries: [{
    id: 'anthropic',
    display_name: 'Claude',
    plan: 'Claude Max 5x',
    status: 'error',
    error: 'HTTP 401: authentication rejected — credentials may be missing, expired, or invalid',
    sign_in: 'Run `claude` in a terminal, then Refresh.',
    sections: [],
  }],
});
const claudeCards = projectCards(claudeErrored, 0);
assert.equal(claudeCards[0].title, 'Claude');
assert.equal(claudeCards[0].plan, 'Claude Max 5x');
assert.equal(claudeCards[0].errorTitle, 'Sign-in expired');
assert.equal(claudeCards[0].errorHint, 'Run `claude` in a terminal, then Refresh.');
assert.equal(claudeCards[0].rows.length, 0);

const none = parseHostPayload({ version: '1', entries: [] });
assert.equal(none.entries.length, 0);
assert.equal(projectCards(none, 0).length, 0);
assert.equal(nextUpdateLabel({ nextRefreshAt: 0 }, 1), 'Updating…');

assert.equal(
  friendlyError('Zai: no API key. Either set an API key in a valid environment variable or set `api_key` under [zai] in C:\\Users\\dj4lm\\AppData\\Roaming\\ai-usagebar\\config\\config.toml.'),
  'No API key. Add one to start tracking usage.',
);
assert.equal(
  friendlyError('HTTP 429: Rate limited. Please try again later.'),
  'Too many requests. Try Refresh in a minute.',
);
assert.equal(
  explainError('network transport error: connection refused', 'openai').title,
  "Can't reach the server",
);
assert.equal(
  explainError('HTTP 503: provider unavailable', 'zai').title,
  'Provider is unavailable',
);
assert.ok(!friendlyError('Zai: no API key in C:\\Users\\dj4lm\\AppData\\Roaming\\ai-usagebar\\config\\config.toml.').includes('AppData'));

// A diagnostic keeps its path, with only the home prefix folded to `~`; a
// space inside the path must not cut it (macOS `Application Support`).
{
  const mac = friendlyError('Credentials error. Cursor database not found at /Users/someone/Library/Application Support/Cursor/User/globalStorage/state.vscdb. Open the Cursor IDE and sign in.');
  assert.ok(mac.includes('~/Library/Application Support/Cursor/User/globalStorage/state.vscdb'), mac);
  assert.ok(!mac.includes('someone'), mac);
  const win = friendlyError('Credentials error. Cursor database not found at C:\\Users\\someone\\AppData\\Roaming\\Cursor\\User\\globalStorage\\state.vscdb. Open the Cursor IDE and sign in.');
  assert.ok(win.includes('~\\AppData\\Roaming\\Cursor\\User\\globalStorage\\state.vscdb'), win);
  assert.ok(!win.includes('someone'), win);
  const linux = friendlyError('Credentials error. file missing at /home/someone/.config/cursor/auth.json, sign in.');
  assert.ok(linux.includes('~/.config/cursor/auth.json'), linux);
  assert.ok(!linux.includes('someone'), linux);
  assert.ok(friendlyError('Credentials error. not found at /root/.x/y.json.').includes('~/.x/y.json'));
}

assert.equal(displayPlan('Claude', 'Claude Max 5x'), 'Max 5x');
assert.equal(displayPlan('Claude', 'Team 5x'), 'Team 5x');
assert.equal(displayPlan('Codex', 'Plus'), 'Plus');
assert.equal(leftLabel(81), '81% left');
assert.equal(leftLabel(0), 'Limit reached');
assert.equal(quotaLabel({ kind: 'metric', leftPercent: 81, usedPercent: 19 }, 'left'), '81% left');
assert.equal(quotaLabel({ kind: 'metric', leftPercent: 81, usedPercent: 19 }, 'used'), '19% used');
assert.equal(quotaLabel({ kind: 'metric', leftPercent: 0, usedPercent: 100 }, 'used'), 'Limit reached');

const exhausted = parseHostPayload({
  entries: [{
    id: 'cursor',
    display_name: 'Cursor',
    plan: 'Ultra',
    sections: [
      { type: 'metric', label: 'Total', percent: 27, severity: 'low' },
      { type: 'metric', label: 'Auto', percent: 2, severity: 'low' },
      { type: 'metric', label: 'API', percent: 100, severity: 'critical' },
      { type: 'text', label: 'Extra Usage', value: '$364.04 spent' },
    ],
  }],
});
const cursorCard = projectCards(exhausted, 0)[0];
assert.equal(cursorCard.rows[2].leftPercent, 0);
assert.equal(leftLabel(cursorCard.rows[2].leftPercent), 'Limit reached');
assert.equal(cardHasExtras(cursorCard, false), true);
assert.equal(visibleRowsFor(cursorCard, { collapsed: true }).map((r) => r.kind).join(','), 'metric,metric');
assert.equal(visibleRowsFor(cursorCard, { collapsed: false, hideExtras: true }).length, 3);
assert.equal(visibleRowsFor(cursorCard, { collapsed: false, hideExtras: false }).length, 4);
assert.equal(rowKey(cursorCard.rows[0]), 'metric:Total');

// A "Resets" text section repeats the countdown every meter already shows.
const withResets = parseHostPayload({
  entries: [
    {
      id: 'cursor',
      display_name: 'Cursor',
      sections: [
        { type: 'metric', label: 'Cursor Models', percent: 32, severity: 'low', reset_at: '2026-09-09T00:00:00Z' },
        { type: 'text', label: 'Resets', value: '4d 14h' },
      ],
    },
    {
      id: 'zai',
      display_name: 'Z.AI',
      sections: [
        { type: 'metric', label: 'Balance', percent: 10, severity: 'low' },
        { type: 'text', label: 'Resets', value: '12d 2h' },
      ],
    },
  ],
});
const [resetsFolded, resetsKept] = projectCards(withResets, 0);
assert.equal(resetsFolded.rows.map((r) => r.kind).join(','), 'metric');
assert.equal(resetsKept.rows.map((r) => r.label).join(','), 'Balance,Resets');

// Banked resets stay structured through normalization so the dashboard can
// keep the compact count in the card and put every expiry in its tooltip.
const bankedResets = parseHostPayload({
  entries: [{
    id: 'openai',
    display_name: 'Codex',
    reset_credits: {
      available: 3,
      credits: [
        { title: 'Full reset', expires_at: '2026-10-05T04:18:00Z' },
        { title: 'Full reset', expires_at: '2026-09-20T23:58:00Z' },
      ],
    },
    sections: [{ type: 'block', label: 'Reset credits', body: ['legacy text'] }],
  }],
});
assert.equal(bankedResets.entries[0].resetCredits.available, 3);
assert.equal(bankedResets.entries[0].resetCredits.credits[0].expiresAt, '2026-10-05T04:18:00Z');
const resetRow = projectCards(bankedResets, Date.parse('2026-09-15T10:00:00Z'))[0].rows[0];
assert.equal(resetRow.kind, 'resetCredits');
assert.equal(resetRow.label, 'Rate Limit Resets');
assert.equal(resetRow.available, 3);

const resetDetails = resetCreditDetails(resetRow, Date.parse('2026-09-15T10:00:00Z'), {
  locale: 'en-US',
  timeZone: 'UTC',
  timeFormat: '24',
});
assert.deepEqual(resetDetails.items.map((item) => item.date), [
  'Sep 20 at 23:58',
  'Oct 5 at 04:18',
  'Date unavailable',
]);
assert.deepEqual(resetDetails.items.map((item) => item.remaining), ['5d 13h', '19d 18h', '—']);
// Dots are colored by how soon each credit expires, never by position; an
// unknown date gets the neutral dot.
assert.deepEqual(resetDetails.items.map((item) => item.severity), ['yellow', 'blue', '']);

assert.equal(resetDetails.hidden, 0);
assert.equal(
  formatResetCreditDate('2026-09-20T23:58:00Z', { locale: 'en-US', timeZone: 'UTC', timeFormat: '12' }),
  'Sep 20 at 11:58 PM',
);

// Older hosts do not send `reset_credits`; their existing text block remains visible.
const legacyResetCard = projectCards(parseHostPayload({
  entries: [{
    id: 'openai',
    display_name: 'Codex',
    sections: [{ type: 'block', label: 'Reset credits', body: ['2 resets available'] }],
  }],
}), 0)[0];
assert.equal(legacyResetCard.rows[0].kind, 'block');

const extraOnAlways = moveRowToList(
  defaultRowPrefs(cursorCard.rows),
  'text:Extra Usage',
  'always',
  null,
);
assert.deepEqual(extraOnAlways.always.slice(-1), ['text:Extra Usage']);
assert.equal(visibleRowsFor(cursorCard, { collapsed: true, prefs: extraOnAlways }).length, 3);
const cursorPrefs = defaultRowPrefs(cursorCard.rows);
const disabledApi = setRowEnabled(cursorPrefs, 'metric:API', false);
assert.equal(disabledApi.off['metric:API'], true);
assert.deepEqual(disabledApi.always, cursorPrefs.always);
assert.deepEqual(disabledApi.demand, cursorPrefs.demand);
assert.equal(visibleRowsFor(cursorCard, { collapsed: false, prefs: disabledApi }).length, 3);
const reenabledApi = setRowEnabled(disabledApi, 'metric:API', true);
assert.equal(reenabledApi.off['metric:API'], undefined);
assert.deepEqual(reenabledApi.always, cursorPrefs.always);
assert.deepEqual(reenabledApi.demand, cursorPrefs.demand);
const mergedStored = mergeRowPrefs(cursorCard.rows, {
  always: ['metric:API'],
  demand: ['metric:Total'],
  off: { 'text:Extra Usage': true },
});
assert.ok(mergedStored.always.indexOf('metric:API') >= 0);
assert.ok(mergedStored.demand.indexOf('metric:Total') >= 0);
assert.equal(mergedStored.off['text:Extra Usage'], true);

// A row the stored choice does not place is new to the card. It joins On Demand
// even when the report lists it among the first two metrics, so a collapsed
// card the user arranged keeps the rows they picked.
const reportWithNewFirstMetric = [
  { kind: 'metric', label: 'New' },
  { kind: 'metric', label: 'Session' },
  { kind: 'metric', label: 'Weekly' },
  { kind: 'text', label: 'Plan' },
];
const arrangedBeforeNewMetric = { always: ['metric:Session', 'metric:Weekly'], demand: ['text:Plan'], off: {} };
assert.deepEqual(mergeRowPrefs(reportWithNewFirstMetric, arrangedBeforeNewMetric), {
  always: ['metric:Session', 'metric:Weekly'],
  demand: ['text:Plan', 'metric:New'],
  off: {},
});
assert.deepEqual(
  visibleRowsFor({ rows: reportWithNewFirstMetric }, { collapsed: true, prefs: arrangedBeforeNewMetric }).map(rowKey),
  ['metric:Session', 'metric:Weekly'],
);
// New rows join On Demand in the order the report lists them, also when a new
// metric is among the first two the defaults would keep Always Visible.
assert.deepEqual(
  mergeRowPrefs(
    [{ kind: 'text', label: 'Plan' }, { kind: 'metric', label: 'New' }].concat(reportWithNewFirstMetric.slice(1, 3)),
    { always: ['metric:Session', 'metric:Weekly'], demand: [], off: {} },
  ).demand,
  ['text:Plan', 'metric:New'],
);
// A card whose Always Visible list the user emptied stays empty.
assert.deepEqual(
  mergeRowPrefs(reportWithNewFirstMetric, { always: [], demand: ['metric:Session', 'metric:Weekly', 'text:Plan'], off: {} }).always,
  [],
);
// With every Always Visible row gone from the report, the new rows take their
// default places: all of them on On Demand would leave the collapsed card empty.
assert.deepEqual(
  mergeRowPrefs(reportWithNewFirstMetric, { always: ['metric:Gone', 'metric:Also gone'], demand: ['text:Plan'], off: {} }),
  { always: ['metric:New', 'metric:Session'], demand: ['text:Plan', 'metric:Weekly'], off: {} },
);
// A stored choice that only switches rows off places nothing, so the default
// places hold, as they do today.
assert.deepEqual(
  mergeRowPrefs(reportWithNewFirstMetric, { always: [], demand: [], off: { 'text:Plan': true } }),
  { always: ['metric:New', 'metric:Session'], demand: ['metric:Weekly', 'text:Plan'], off: { 'text:Plan': true } },
);
// A switched-off Always Visible row shows nothing, so it does not count as one
// that survived: with the only one switched off, a new metric takes its default
// place and the collapsed card is not left empty.
const newMetricOverHiddenAlways = [
  { kind: 'metric', label: 'New' },
  { kind: 'metric', label: 'Session' },
];
assert.deepEqual(
  visibleRowsFor(
    { rows: newMetricOverHiddenAlways },
    { collapsed: true, prefs: { always: ['metric:Session'], demand: [], off: { 'metric:Session': true } } },
  ).map(rowKey),
  ['metric:New'],
);
// The default places are worked out over the new rows only. Over the whole
// report the first two metrics would win, and here the user put both on On
// Demand, so a new metric listed third would join them and the card would
// collapse to nothing. Rows the user placed stay where they are.
const newThirdMetricAfterAlwaysLeft = [
  { kind: 'metric', label: 'Session' },
  { kind: 'metric', label: 'Weekly' },
  { kind: 'metric', label: 'New' },
];
assert.deepEqual(
  mergeRowPrefs(newThirdMetricAfterAlwaysLeft, {
    always: ['metric:Old'],
    demand: ['metric:Session', 'metric:Weekly'],
    off: {},
  }),
  { always: ['metric:New'], demand: ['metric:Session', 'metric:Weekly'], off: {} },
);
// The default places skip switched-off rows: the two metrics the user switched
// off would otherwise fill Always Visible and the collapsed card would show
// nothing. They wait on On Demand, still off.
const newMetricAfterSwitchedOff = [
  { kind: 'metric', label: 'A' },
  { kind: 'metric', label: 'B' },
  { kind: 'metric', label: 'New' },
];
const onlySwitchedOff = { always: [], demand: [], off: { 'metric:A': true, 'metric:B': true } };
assert.deepEqual(mergeRowPrefs(newMetricAfterSwitchedOff, onlySwitchedOff), {
  always: ['metric:New'],
  demand: ['metric:A', 'metric:B'],
  off: { 'metric:A': true, 'metric:B': true },
});
assert.deepEqual(
  visibleRowsFor({ rows: newMetricAfterSwitchedOff }, { collapsed: true, prefs: onlySwitchedOff }).map(rowKey),
  ['metric:New'],
);
// On a card with no metric, the defaults keep Always Visible empty, and hiding
// a row stores that empty list. It was not the user's choice, so a metric the
// card gains later still takes its default place.
const newMetricOnTextOnlyCard = [
  { kind: 'metric', label: 'New' },
  { kind: 'text', label: 'Plan' },
  { kind: 'text', label: 'Extra' },
];
assert.deepEqual(
  visibleRowsFor(
    { rows: newMetricOnTextOnlyCard },
    { collapsed: true, prefs: { always: [], demand: ['text:Plan', 'text:Extra'], off: { 'text:Extra': true } } },
  ).map(rowKey),
  ['metric:New'],
);
// No stored choice: the default is unchanged.
assert.deepEqual(mergeRowPrefs(reportWithNewFirstMetric, undefined).always, ['metric:New', 'metric:Session']);
// An empty Always Visible list is the user's choice only while a metric it put
// on On Demand is still in the report. With that metric gone too, a new metric
// takes its default place, as it does with no stored choice.
assert.deepEqual(
  visibleRowsFor(
    { rows: [{ kind: 'metric', label: 'New' }] },
    { collapsed: true, prefs: { always: [], demand: ['metric:Old'], off: {} } },
  ).map(rowKey),
  ['metric:New'],
);

// A change to a card's rows starts from `prefsForCard`, which lists only the
// rows the report has now. The rows it lacks keep their stored places, after the
// present ones, so a save made while they are away does not forget them.
{
  const awayRows = [{ kind: 'metric', label: 'Opus' }, { kind: 'text', label: 'Plan' }];
  const stored = { always: ['metric:Session', 'metric:Weekly'], demand: ['metric:Opus', 'text:Plan', 'metric:Gone'], off: {} };
  assert.deepEqual(keepAbsentRowPlaces(awayRows, stored, setRowEnabled(mergeRowPrefs(awayRows, stored), 'text:Plan', false)), {
    always: ['metric:Session', 'metric:Weekly'],
    demand: ['metric:Opus', 'text:Plan', 'metric:Gone'],
    off: { 'text:Plan': true },
  });
  // No stored choice: nothing is away, the change is stored as it is.
  const fresh = setRowEnabled(mergeRowPrefs(awayRows, undefined), 'text:Plan', false);
  assert.deepEqual(keepAbsentRowPlaces(awayRows, undefined, fresh), fresh);
}

// The same through storage, for each way the popover saves a card's rows (Hide,
// Show on demand, and a drag in Customize): the report drops the two Always
// Visible rows, the user changes the card, and the two rows come back to the
// collapsed card. Saving only the present rows stored an empty Always Visible
// list, which then read as one the user emptied, and the card showed nothing.
{
  const awayCard = { id: 'anthropic', rows: [{ kind: 'metric', label: 'Opus' }, { kind: 'text', label: 'Plan' }] };
  const backCard = {
    id: 'anthropic',
    rows: [{ kind: 'metric', label: 'Session' }, { kind: 'metric', label: 'Weekly' }].concat(awayCard.rows),
  };
  const changes = {
    hide: (prefs) => setRowEnabled(prefs, 'text:Plan', false),
    onDemand: (prefs) => moveRowToList(prefs, 'metric:Opus', 'demand'),
    drag: (prefs) => ({ always: prefs.always, demand: ['text:Plan', 'metric:Opus'], off: prefs.off }),
  };
  for (const name of Object.keys(changes)) {
    const storage = memoryStorage();
    const arranged = { always: ['metric:Session', 'metric:Weekly'], demand: ['metric:Opus', 'text:Plan'], off: {} };
    saveLayout(storage, { ...emptyLayout(), rows: { anthropic: arranged } });
    const before = loadLayout(storage);
    const next = changes[name](prefsForCard(awayCard, before));
    const stored = keepAbsentRowPlaces(awayCard.rows, before.rows.anthropic, next);
    saveLayout(storage, { ...before, rows: { ...before.rows, anthropic: stored } });
    assert.deepEqual(
      visibleRowsFor(backCard, { collapsed: true, prefs: prefsForCard(backCard, loadLayout(storage)) }).map(rowKey),
      ['metric:Session', 'metric:Weekly'],
      name,
    );
  }
}

// When the change itself empties Always Visible, the user emptied it: its rows
// that are away wait on On Demand, so the list stays empty when they return.
{
  const partlyAway = [{ kind: 'metric', label: 'Weekly' }, { kind: 'metric', label: 'Opus' }];
  const stored = { always: ['metric:Session', 'metric:Weekly'], demand: ['metric:Opus'], off: {} };
  const emptied = keepAbsentRowPlaces(
    partlyAway,
    stored,
    moveRowToList(mergeRowPrefs(partlyAway, stored), 'metric:Weekly', 'demand'),
  );
  assert.deepEqual(emptied, { always: [], demand: ['metric:Opus', 'metric:Weekly', 'metric:Session'], off: {} });
  const returned = [{ kind: 'metric', label: 'Session' }, { kind: 'metric', label: 'New' }].concat(partlyAway);
  assert.deepEqual(visibleRowsFor({ rows: returned }, { collapsed: true, prefs: emptied }).map(rowKey), []);
}
// Moving a row the merge promoted is not emptying the list the user picked: with
// both picks away, a new metric fills Always Visible, the user moves it to On
// Demand, and the picks still come back to the collapsed card.
{
  const picksAway = [{ kind: 'metric', label: 'New' }, { kind: 'metric', label: 'Opus' }, { kind: 'text', label: 'Plan' }];
  const stored = { always: ['metric:Session', 'metric:Weekly'], demand: ['metric:Opus', 'text:Plan'], off: {} };
  const merged = mergeRowPrefs(picksAway, stored);
  assert.deepEqual(merged.always, ['metric:New']);
  const next = keepAbsentRowPlaces(picksAway, stored, moveRowToList(merged, 'metric:New', 'demand'));
  const back = [{ kind: 'metric', label: 'Session' }, { kind: 'metric', label: 'Weekly' }].concat(picksAway);
  assert.deepEqual(
    visibleRowsFor({ rows: back }, { collapsed: true, prefs: next }).map(rowKey),
    ['metric:Session', 'metric:Weekly'],
  );
}

// A row the merge promoted is not stored as one the user picked. Each save below
// goes the way `commitRowPrefs` in App.tsx does. With both picks away, a new
// metric fills Always Visible. Had a Hide stored it there, moving it to On Demand
// afterwards would count as emptying the list the user picked: the picks would go
// to On Demand, and the collapsed card would be empty when they came back.
const saveCardRowChange = (layout, card, change) => ({
  ...layout,
  rows: {
    ...layout.rows,
    [card.id]: keepAbsentRowPlaces(card.rows, layout.rows[card.id], change(prefsForCard(card, layout))),
  },
});
const collapsedRowKeys = (card, layout) =>
  visibleRowsFor(card, { collapsed: true, prefs: prefsForCard(card, layout) }).map(rowKey);
const picksSessionWeekly = [{ kind: 'metric', label: 'Session' }, { kind: 'metric', label: 'Weekly' }];
{
  const arranged = { always: ['metric:Session', 'metric:Weekly'], demand: ['metric:Opus', 'text:Plan'], off: {} };
  const awayCard = {
    id: 'anthropic',
    rows: [{ kind: 'metric', label: 'New' }, { kind: 'metric', label: 'Opus' }, { kind: 'text', label: 'Plan' }],
  };
  const backCard = { id: 'anthropic', rows: picksSessionWeekly.concat(awayCard.rows) };
  const hidePlan = (prefs) => setRowEnabled(prefs, 'text:Plan', false);
  const newToOnDemand = (prefs) => moveRowToList(prefs, 'metric:New', 'demand');
  let layout = saveCardRowChange({ ...emptyLayout(), rows: { anthropic: arranged } }, awayCard, hidePlan);
  assert.deepEqual(layout.rows.anthropic.always, ['metric:Session', 'metric:Weekly']);
  assert.deepEqual(collapsedRowKeys(awayCard, layout), ['metric:New']);
  layout = saveCardRowChange(layout, awayCard, newToOnDemand);
  assert.deepEqual(collapsedRowKeys(backCard, layout), ['metric:Session', 'metric:Weekly']);
  // The same through storage.
  const storage = memoryStorage();
  saveLayout(storage, { ...emptyLayout(), rows: { anthropic: arranged } });
  for (const change of [hidePlan, newToOnDemand]) {
    saveLayout(storage, saveCardRowChange(loadLayout(storage), awayCard, change));
  }
  assert.deepEqual(collapsedRowKeys(backCard, loadLayout(storage)), ['metric:Session', 'metric:Weekly']);
}
// Two promoted metrics moved to On Demand one at a time: the second move does not
// count as emptying the list either, and the picks come back.
{
  const awayCard = {
    id: 'anthropic',
    rows: [{ kind: 'metric', label: 'New session' }, { kind: 'metric', label: 'New weekly' }, { kind: 'metric', label: 'Opus' }],
  };
  const arranged = { always: ['metric:Session', 'metric:Weekly'], demand: ['metric:Opus'], off: {} };
  let layout = { ...emptyLayout(), rows: { anthropic: arranged } };
  layout = saveCardRowChange(layout, awayCard, (prefs) => moveRowToList(prefs, 'metric:New session', 'demand'));
  assert.deepEqual(collapsedRowKeys(awayCard, layout), ['metric:New weekly']);
  layout = saveCardRowChange(layout, awayCard, (prefs) => moveRowToList(prefs, 'metric:New weekly', 'demand'));
  assert.deepEqual(
    collapsedRowKeys({ id: 'anthropic', rows: picksSessionWeekly.concat(awayCard.rows) }, layout),
    ['metric:Session', 'metric:Weekly'],
  );
}
// After a Hide while the picks are away, the two new metrics stay on Always
// Visible only while the picks are away: when the picks return, the new metrics
// join On Demand and the collapsed card shows the picks alone.
{
  const awayCard = {
    id: 'anthropic',
    rows: [{ kind: 'metric', label: 'New 1' }, { kind: 'metric', label: 'New 2' }, { kind: 'text', label: 'Plan' }],
  };
  const arranged = { always: ['metric:Session', 'metric:Weekly'], demand: ['text:Plan'], off: {} };
  const layout = saveCardRowChange({ ...emptyLayout(), rows: { anthropic: arranged } }, awayCard, (prefs) =>
    setRowEnabled(prefs, 'text:Plan', false),
  );
  assert.deepEqual(collapsedRowKeys(awayCard, layout), ['metric:New 1', 'metric:New 2']);
  const backCard = { id: 'anthropic', rows: awayCard.rows.slice(0, 2).concat(picksSessionWeekly, awayCard.rows.slice(2)) };
  assert.deepEqual(collapsedRowKeys(backCard, layout), ['metric:Session', 'metric:Weekly']);
}
// A row the user puts on Always Visible shows there, so the collapsed card no
// longer needs the promoted metric: Always show on Opus while the picks are
// away sends the new metric to On Demand.
{
  const awayCard = {
    id: 'anthropic',
    rows: [{ kind: 'metric', label: 'New' }, { kind: 'metric', label: 'Opus' }, { kind: 'text', label: 'Plan' }],
  };
  const arranged = { always: ['metric:Session', 'metric:Weekly'], demand: ['metric:Opus', 'text:Plan'], off: {} };
  const layout = saveCardRowChange({ ...emptyLayout(), rows: { anthropic: arranged } }, awayCard, (prefs) =>
    moveRowToList(prefs, 'metric:Opus', 'always'),
  );
  assert.deepEqual(collapsedRowKeys(awayCard, layout), ['metric:Opus']);
}
// The exception: with no Always Visible row of its own and a metric of the report
// on On Demand, a choice that left the promoted metrics out would read as a list
// the user emptied, and the collapsed card would lose them on the next read. The
// save stores them on Always Visible then.
{
  const textOnly = { always: [], demand: ['text:Plan', 'text:Extra'], off: {} };
  const texts = [{ kind: 'text', label: 'Plan' }, { kind: 'text', label: 'Extra' }];
  // A card of text rows gains two metrics, and the user moves the first to On Demand.
  const twoNew = { id: 'anthropic', rows: [{ kind: 'metric', label: 'M1' }, { kind: 'metric', label: 'M2' }].concat(texts) };
  const movedFirst = saveCardRowChange({ ...emptyLayout(), rows: { anthropic: textOnly } }, twoNew, (prefs) =>
    moveRowToList(prefs, 'metric:M1', 'demand'),
  );
  assert.deepEqual(collapsedRowKeys(twoNew, movedFirst), ['metric:M2']);
  // It gains three, so the third waits on On Demand, and a Hide stores it there.
  const threeNew = { id: 'anthropic', rows: twoNew.rows.slice(0, 2).concat({ kind: 'metric', label: 'M3' }, texts) };
  const hidExtra = saveCardRowChange({ ...emptyLayout(), rows: { anthropic: textOnly } }, threeNew, (prefs) =>
    setRowEnabled(prefs, 'text:Extra', false),
  );
  assert.deepEqual(collapsedRowKeys(threeNew, hidExtra), ['metric:M1', 'metric:M2']);
  // The only Always Visible row is switched off, and the user moves it to On Demand.
  const offPick = { always: ['metric:Session'], demand: ['metric:Opus'], off: { 'metric:Session': true } };
  const offPickCard = {
    id: 'anthropic',
    rows: [{ kind: 'metric', label: 'Session' }, { kind: 'metric', label: 'New' }, { kind: 'metric', label: 'Opus' }],
  };
  const movedOffPick = saveCardRowChange({ ...emptyLayout(), rows: { anthropic: offPick } }, offPickCard, (prefs) =>
    moveRowToList(prefs, 'metric:Session', 'demand'),
  );
  assert.deepEqual(collapsedRowKeys(offPickCard, movedOffPick), ['metric:New']);
}
// Without a metric of the report on On Demand, the promoted metrics stay out of
// the stored choice. Here the user emptied Always Visible and the metrics they
// put on On Demand are away: a Hide keeps the list empty, so the collapsed card
// is empty again when they return.
{
  const awayCard = { id: 'anthropic', rows: [{ kind: 'metric', label: 'New' }, { kind: 'text', label: 'Plan' }] };
  const emptiedByUser = { always: [], demand: ['metric:Session', 'metric:Weekly'], off: {} };
  const layout = saveCardRowChange({ ...emptyLayout(), rows: { anthropic: emptiedByUser } }, awayCard, (prefs) =>
    setRowEnabled(prefs, 'text:Plan', false),
  );
  assert.deepEqual(collapsedRowKeys(awayCard, layout), ['metric:New']);
  assert.deepEqual(collapsedRowKeys({ id: 'anthropic', rows: picksSessionWeekly.concat(awayCard.rows) }, layout), []);
}
// A promoted metric the user switches off waits on On Demand, still off, and is
// not stored there: switched back on, it returns to Always Visible while the card
// needs it, also after another change made while it was off.
{
  const hide = (key) => (prefs) => setRowEnabled(prefs, key, false);
  const show = (key) => (prefs) => setRowEnabled(prefs, key, true);
  const arranged = { always: ['metric:Session', 'metric:Weekly'], demand: ['metric:Opus', 'text:Plan'], off: {} };
  const awayCard = {
    id: 'anthropic',
    rows: [{ kind: 'metric', label: 'New' }, { kind: 'metric', label: 'Opus' }, { kind: 'text', label: 'Plan' }],
  };
  let layout = { ...emptyLayout(), rows: { anthropic: arranged } };
  for (const change of [hide('metric:New'), hide('text:Plan'), show('metric:New')]) {
    layout = saveCardRowChange(layout, awayCard, change);
  }
  assert.deepEqual(collapsedRowKeys(awayCard, layout), ['metric:New']);
  assert.deepEqual(
    collapsedRowKeys({ id: 'anthropic', rows: picksSessionWeekly.concat(awayCard.rows) }, layout),
    ['metric:Session', 'metric:Weekly'],
  );
  // Through storage: the switch of a row on neither stored list survives the
  // reload, and switched back on the metric returns to Always Visible.
  const storage = memoryStorage();
  saveLayout(storage, { ...emptyLayout(), rows: { anthropic: arranged } });
  saveLayout(storage, saveCardRowChange(loadLayout(storage), awayCard, hide('metric:New')));
  assert.deepEqual(prefsForCard(awayCard, loadLayout(storage)).off, { 'metric:New': true });
  saveLayout(storage, saveCardRowChange(loadLayout(storage), awayCard, show('metric:New')));
  assert.deepEqual(collapsedRowKeys(awayCard, loadLayout(storage)), ['metric:New']);
  // Two promoted metrics: the first one switched off and on again.
  const twoNew = {
    id: 'anthropic',
    rows: [{ kind: 'metric', label: 'New 1' }, { kind: 'metric', label: 'New 2' }, { kind: 'metric', label: 'Opus' }],
  };
  let twoLayout = { ...emptyLayout(), rows: { anthropic: arranged } };
  for (const change of [hide('metric:New 1'), show('metric:New 1')]) twoLayout = saveCardRowChange(twoLayout, twoNew, change);
  assert.deepEqual(collapsedRowKeys(twoNew, twoLayout), ['metric:New 1', 'metric:New 2']);
  // A card of text rows that gains one metric: switched off and on, it is not
  // stored on On Demand, where it would read as a list the user emptied.
  const oneNew = { id: 'anthropic', rows: [{ kind: 'metric', label: 'M1' }, { kind: 'text', label: 'Plan' }] };
  let oneLayout = { ...emptyLayout(), rows: { anthropic: { always: [], demand: ['text:Plan'], off: {} } } };
  for (const change of [hide('metric:M1'), show('metric:M1')]) oneLayout = saveCardRowChange(oneLayout, oneNew, change);
  assert.deepEqual(collapsedRowKeys(oneNew, oneLayout), ['metric:M1']);
}

// --- Row prefs save wiring guard ---------------------------------------------------
// There is no DOM runner here, so pin that every save of a card's rows in App.tsx
// goes through `keepAbsentRowPlaces`: a direct write of the merged prefs would
// drop the rows the report lacks at that moment, as above.
{
  const source = readFileSync(new URL('./src/App.tsx', import.meta.url), 'utf8');
  assert.equal(
    (source.match(/rows: \{ \.\.\.layout\.rows, \[/g) || []).length,
    1,
    'App.tsx must store a card row choice in one place only',
  );
  assert.ok(
    source.includes('[card.id]: keepAbsentRowPlaces(card.rows, layout.rows[card.id], next)'),
    'App.tsx must store a card row choice through keepAbsentRowPlaces',
  );
}

const three = [
  { id: 'anthropic', title: 'Claude' },
  { id: 'openai', title: 'Codex' },
  { id: 'cursor', title: 'Cursor' },
];
assert.deepEqual(orderedCards(three, { cardOrder: ['cursor'] }).map((c) => c.id), ['cursor', 'anthropic', 'openai']);

// A layout saved with the removed `hidden` key still loads: the key is ignored
// and a once-hidden card shows again.
assert.deepEqual(
  applyCardLayout(three, { cardOrder: ['cursor', 'anthropic'], hidden: { openai: true }, collapsed: {}, hideExtras: false }).map((c) => c.id),
  ['cursor', 'anthropic', 'openai'],
);
assert.deepEqual(moveCardBefore(['a', 'b', 'c'], 'c', 'a'), ['c', 'a', 'b']);
assert.deepEqual(moveCardBefore(['a', 'b', 'c'], 'a', null), ['b', 'c', 'a']);
assert.deepEqual(nudgeCard(['a', 'b', 'c'], 'b', -1), ['b', 'a', 'c']);

const store = memoryStorage();
saveLayout(store, { cardOrder: ['cursor', 'openai'], hidden: { openai: true }, collapsed: { cursor: true }, hideExtras: true });
const loaded = loadLayout(store);
assert.equal(loaded.hideExtras, true);
assert.equal(loaded.hidden, undefined, 'hidden is no longer a layout field');
assert.equal(loaded.collapsed.cursor, true);
assert.deepEqual(loaded.cardOrder, ['cursor', 'openai']);
assert.ok(!store.getItem(LAYOUT_KEY).includes('"hidden"'), 'the old key drops on the next save');
const synced = syncLayout(loaded, ['anthropic', 'openai', 'cursor']);
assert.deepEqual(synced.cardOrder, ['cursor', 'openai', 'anthropic']);
assert.ok(store.getItem(LAYOUT_KEY).includes('cursor'));
assert.deepEqual(emptyLayout().cardOrder, []);
assert.equal(emptyLayout().popoverStyle, 'classic');
assert.equal(normalizeLayout({ popoverStyle: 'glass' }).popoverStyle, 'native');
assert.equal(normalizeLayout({ popoverStyle: 'native' }).popoverStyle, 'native');
assert.equal(normalizeLayout({ popoverStyle: 'other' }).popoverStyle, 'classic');
assert.equal(normalizeLayout({}).popoverStyle, 'classic');
const nativeStyleStore = memoryStorage();
saveLayout(nativeStyleStore, { ...emptyLayout(), popoverStyle: 'native' });
assert.equal(JSON.parse(nativeStyleStore.getItem(LAYOUT_KEY)).popoverStyle, 'native');
assert.equal(loadLayout(nativeStyleStore).popoverStyle, 'native');
const legacyStyleStore = memoryStorage({ [LAYOUT_KEY]: JSON.stringify({ popoverStyle: 'glass' }) });
assert.equal(loadLayout(legacyStyleStore).popoverStyle, 'native');
saveLayout(legacyStyleStore, loadLayout(legacyStyleStore));
assert.equal(JSON.parse(legacyStyleStore.getItem(LAYOUT_KEY)).popoverStyle, 'native');

// Language must survive storage normalization and every host payload refresh.
const languageStore = memoryStorage();
saveLayout(languageStore, { ...emptyLayout(), language: 'pt-BR' });
assert.equal(loadLayout(languageStore).language, 'pt-BR');
assert.equal(syncLayout(loadLayout(languageStore), ['anthropic']).language, 'pt-BR');
assert.equal(normalizeLayout({ language: 'invalid' }).language, 'en');
assert.equal(nextUpdateLabel({ nextRefreshAt: 120_000 }, 60_000, 'pt-BR'), 'Próxima atualização em 1m');
assert.equal(resetText({ resetAt: '2026-09-24T12:00:00Z' }, 'countdown', Date.parse('2026-09-24T11:00:00Z'), { locale: 'pt-BR' }), 'Redefine em 1h 0m');
assert.match(formatResetExact(Date.parse('2026-09-24T12:00:00Z'), Date.parse('2026-09-24T11:00:00Z'), { locale: 'pt-BR', timeZone: 'UTC', timeFormat: '24' }), /^hoje às 12:00$/);
assert.equal(updateStatusLabel({ update: null, updateCheckedAt: 0 }, 0, 'pt-BR'), 'Ainda não verificado');
saveLayout(languageStore, { ...emptyLayout(), language: 'ko' });
assert.equal(loadLayout(languageStore).language, 'ko');
assert.equal(nextUpdateLabel({ nextRefreshAt: 120_000 }, 60_000, 'ko'), '1m 후 업데이트');
assert.equal(resetText({ resetAt: '2026-09-24T12:00:00Z' }, 'countdown', Date.parse('2026-09-24T11:00:00Z'), { locale: 'ko' }), '1h 0m 후 초기화');
assert.match(formatResetExact(Date.parse('2026-09-24T12:00:00Z'), Date.parse('2026-09-24T11:00:00Z'), { locale: 'ko', timeZone: 'UTC', timeFormat: '24' }), /^오늘 12:00$/);
assert.equal(updateStatusLabel({ update: null, updateCheckedAt: 0 }, 0, 'ko'), '아직 확인 안 함');
saveLayout(languageStore, { ...emptyLayout(), language: 'es' });
assert.equal(loadLayout(languageStore).language, 'es');
assert.equal(nextUpdateLabel({ nextRefreshAt: 120_000 }, 60_000, 'es'), 'Próxima actualización en 1m');
assert.equal(resetText({ resetAt: '2026-09-24T12:00:00Z' }, 'countdown', Date.parse('2026-09-24T11:00:00Z'), { locale: 'es' }), 'Se reinicia en 1h 0m');
assert.match(formatResetExact(Date.parse('2026-09-24T12:00:00Z'), Date.parse('2026-09-24T11:00:00Z'), { locale: 'es', timeZone: 'UTC', timeFormat: '24' }), /^hoy a las 12:00$/);
assert.equal(updateStatusLabel({ update: null, updateCheckedAt: 0 }, 0, 'es'), 'Aún sin comprobar');

// --- resetTimes layout field ------------------------------------

{
  const empty = emptyLayout();
  assert.equal(empty.resetTimes, 'countdown');
}

{
  const exact = normalizeLayout({ resetTimes: 'exact' });
  const junk = normalizeLayout({ resetTimes: 'never' });
  const missing = normalizeLayout({});
  assert.equal(exact.resetTimes, 'exact');
  assert.equal(junk.resetTimes, 'countdown');
  assert.equal(missing.resetTimes, 'countdown');
}

{
  const store = memoryStorage();
  saveLayout(store, { cardOrder: ['cursor'], resetTimes: 'exact' });
  const reloaded = loadLayout(store);
  const resynced = syncLayout(reloaded, ['anthropic', 'cursor']);
  assert.equal(reloaded.resetTimes, 'exact');
  assert.equal(resynced.resetTimes, 'exact');
  assert.deepEqual(resynced.cardOrder, ['cursor', 'anthropic']);
}

{
  const cleaned = syncLayout({ cardOrder: [], resetTimes: 'maybe' }, ['anthropic']);
  assert.equal(cleaned.resetTimes, 'countdown');
}

// --- meterColor --------------------------------------------------------------

// Without a projection the bar reads what is left: green with room, yellow as
// it runs down, orange near the end, red at the limit.
assert.equal(meterColor(100), 'green');
assert.equal(meterColor(50), 'green');
assert.equal(meterColor(49), 'yellow');
assert.equal(meterColor(20), 'yellow');
assert.equal(meterColor(19), 'orange');
assert.equal(meterColor(10), 'orange');
assert.equal(meterColor(9), 'red');
assert.equal(meterColor(0), 'red');
assert.equal(meterColor(80, null, true), 'red');
assert.equal(meterColor(undefined), 'green');
assert.equal(meterColor(NaN), 'green');
// With one, the verdict against the pace line decides: the ratio and the gap
// between the bar and the tick must both pass their threshold.
{
  // A row `used`% spent with `elapsed`% of its window gone.
  const row = (used, elapsed) => {
    const projectedPercent = used * 100 / elapsed;
    return {
      left: 100 - used,
      pace: {
        state: projectedPercent > 100 ? 'behind' : projectedPercent <= 90 ? 'ahead' : 'onTrack',
        projectedPercent,
        sparePercent: Math.round(100 - projectedPercent),
        runsOutMs: null,
        elapsedPercent: elapsed,
      },
    };
  };
  const verdict = (used, elapsed) => { const r = row(used, elapsed); return paceVerdict(r.pace, r.left); };
  const color = (used, elapsed) => { const r = row(used, elapsed); return meterColor(r.left, r.pace); };
  // Mid-window the ratio decides: 110% and 130% are the boundaries.
  assert.equal(verdict(55, 50), 'calm'); // 110%, 5 pp
  assert.equal(verdict(56, 50), 'over'); // 112%, 6 pp
  assert.equal(color(60, 50), 'yellow'); // 120%
  assert.equal(verdict(65, 50), 'over'); // 130%
  assert.equal(verdict(66, 50), 'critical'); // 132%, 16 pp
  assert.equal(color(62, 44.6), 'red'); // Codex, ~139%
  assert.equal(color(84, 57.6), 'red'); // Cursor, ~146%
  assert.equal(color(54, 67.9), 'green'); // ~80%
  // Early in a week one whole percent swings the ratio: the gap keeps it calm.
  const early = 100 * 8 / 168; // eight hours into a week, ~4.8%
  assert.equal(verdict(5, early), 'calm'); // ~105%
  assert.equal(verdict(6, early), 'calm'); // ~126%, 1.2 pp
  assert.equal(verdict(7, early), 'calm'); // ~147%, 2.2 pp
  assert.equal(verdict(9, early), 'over'); // ~189%, 4.2 pp
  assert.equal(verdict(10, early), 'over'); // ~210%, 5.2 pp: early in week with 90% left is over pace, not critical
  assert.equal(color(10, early), 'yellow');
  assert.equal(verdict(55, early), 'critical'); // heavy burn (>50% spent in 8h) is critical
  assert.equal(color(55, early), 'red');
  assert.equal(color(7, early), 'green');
  // Past 130% but only 3-5 points over the tick is a look, not a run-out.
  assert.equal(verdict(8, early), 'over'); // ~168%, 3.2 pp
  // Nearly spent and over the line is critical whatever the margins...
  assert.equal(verdict(92, 90), 'critical');
  // ...but nearly spent on pace is not a run-out warning.
  assert.equal(verdict(92, 97), 'calm');
  // On pace or not, under 20% left shows the end coming: orange, never red
  // while the pace says it lasts, and over pace near the end is orange too.
  assert.equal(color(92, 97), 'orange');
  assert.equal(color(81, 85), 'orange'); // calm, 19% left
  assert.equal(color(80, 85), 'green'); // calm, 20% left
  assert.equal(verdict(85, 70), 'over');
  assert.equal(color(85, 70), 'orange'); // over, 15% left
  assert.equal(color(91, 70), 'red'); // over the line with under 10% left is critical
  assert.equal(paceVerdict(null, 50), null);
  // Notes: only critical warns of a run-out; over says by how much; calm over 100% has no spare.
  const over = row(60, 50);
  assert.equal(paceNote(over.pace, over.left, 0), '~20% over pace');
  assert.equal(paceNote(over.pace, over.left, 0, { locale: 'pt-BR' }), '~20% acima do ritmo');
  const hair = row(7, early);
  assert.equal(paceNote(hair.pace, hair.left, 0), '~0% spare');
  const ahead = row(40, 50);
  assert.equal(paceNote(ahead.pace, ahead.left, 0), '~20% left at reset');
  const critical = row(70, 50);
  assert.equal(paceNote({ ...critical.pace, runsOutMs: 30 * 60_000 }, critical.left, 0), 'Limit in 30m');
  assert.equal(paceNote(null, 50, 0), '');
}

// --- resetText / resetAlternate / formatResetExact ---------------------------

const resetNow = Date.parse('2026-09-04T12:00:00Z');
const utc = { timeZone: 'UTC' };
const sameDayRow = { kind: 'metric', resetAt: '2026-09-04T18:38:00Z', reset: 'Resets in 6h 38m' };
const nextDayRow = { kind: 'metric', resetAt: '2026-09-05T18:38:00Z', reset: 'Resets in 1d 6h' };
const laterRow = { kind: 'metric', resetAt: '2026-09-12T18:38:00Z', reset: 'Resets in 8d 6h' };
const noStampRow = { kind: 'metric', resetAt: '', reset: 'Resets in 1d 16h' };
const badStampRow = { kind: 'metric', resetAt: 'not-a-date', reset: 'Resets in 2h' };

// countdown mode uses the live clock, not the row's cached text
assert.equal(resetText(sameDayRow, 'countdown', resetNow, utc), 'Resets in 6h 38m');
assert.equal(resetText(nextDayRow, 'countdown', resetNow, utc), 'Resets in 1d 6h');

// exact mode: today / tomorrow / other day
assert.equal(resetText(sameDayRow, 'exact', resetNow, utc), 'Resets today at 6:38 PM');
assert.equal(resetText(nextDayRow, 'exact', resetNow, utc), 'Resets tomorrow at 6:38 PM');
assert.equal(resetText(laterRow, 'exact', resetNow, utc), 'Resets Sep 12 at 6:38 PM');

// no usable timestamp falls back to the row text in either mode
assert.equal(resetText(noStampRow, 'countdown', resetNow, utc), 'Resets in 1d 16h');
assert.equal(resetText(noStampRow, 'exact', resetNow, utc), 'Resets in 1d 16h');
assert.equal(resetText(badStampRow, 'exact', resetNow, utc), 'Resets in 2h');
assert.equal(resetText({ kind: 'metric', resetAt: '', reset: '' }, 'exact', resetNow, utc), '');
assert.equal(resetText(null, 'exact', resetNow, utc), '');

// formatResetExact on its own, and the calendar-day comparison honors the zone
assert.equal(formatResetExact(Date.parse('2026-09-04T18:38:00Z'), resetNow, utc), 'today at 6:38 PM');
assert.equal(formatResetExact(Date.parse('2026-09-05T00:05:00Z'), resetNow, utc), 'tomorrow at 12:05 AM');
assert.equal(
  formatResetExact(Date.parse('2026-09-05T00:05:00Z'), resetNow, { timeZone: 'America/Sao_Paulo' }),
  'today at 9:05 PM',
);

// resetAlternate flips the mode; nothing to flip without a timestamp
assert.equal(resetAlternate(sameDayRow, 'countdown', resetNow, utc), 'Resets today at 6:38 PM');
assert.equal(resetAlternate(sameDayRow, 'exact', resetNow, utc), 'Resets in 6h 38m');
assert.equal(resetAlternate(noStampRow, 'countdown', resetNow, utc), '');
assert.equal(resetAlternate(badStampRow, 'exact', resetNow, utc), '');

// A refilling window (Synthetic's weekly credits) gets `regen` back at its
// instant instead of resetting: the countdown, the exact time and the hover say so.
{
  const refillRow = { ...sameDayRow, regen: '2%' };
  assert.equal(resetText(refillRow, 'countdown', resetNow, utc), 'Regenerates 2% in 6h 38m');
  assert.equal(resetText(refillRow, 'exact', resetNow, utc), 'Regenerates 2% today at 6:38 PM');
  assert.equal(resetAlternate(refillRow, 'countdown', resetNow, utc), 'Regenerates 2% today at 6:38 PM');
  assert.equal(resetAlternate(refillRow, 'exact', resetNow, utc), 'Regenerates 2% in 6h 38m');
  assert.equal(resetText(refillRow, 'countdown', resetNow, { ...utc, locale: 'pt-BR' }), 'Regenera 2% em 6h 38m');
  assert.equal(resetText(refillRow, 'countdown', resetNow, { ...utc, locale: 'ko' }), '6h 38m 후 2% 재생성');
  assert.equal(resetText(refillRow, 'countdown', resetNow, { ...utc, locale: 'es' }), 'Regenera 2% en 6h 38m');

  // The report's `regen` survives the projection onto the row.
  const synthetic = parseHostPayload({
    entries: [{
      id: 'synthetic',
      display_name: 'Synthetic',
      sections: [{
        type: 'metric',
        label: 'Weekly credits',
        percent: 30,
        value: '30%',
        detail: 'Regenerates 2% in 6h 38m',
        severity: 'low',
        reset_at: '2026-09-04T18:38:00Z',
        regen: '2%',
      }],
    }],
  });
  const [row] = projectCards(synthetic, resetNow)[0].rows;
  assert.equal(row.regen, '2%');
  assert.equal(row.reset, 'Regenerates 2% in 6h 38m');
  assert.equal(resetText(row, 'countdown', resetNow, utc), 'Regenerates 2% in 6h 38m');
}

// --- timeFormat: 12h / 24h override rides through resetText and resetAlternate --

{
  // ARRANGE: en-US would pick a 12-hour clock on its own
  const h24 = { locale: 'en-US', timeZone: 'UTC', timeFormat: '24' };
  const h12 = { locale: 'en-US', timeZone: 'UTC', timeFormat: '12' };
  const auto = { locale: 'en-US', timeZone: 'UTC', timeFormat: 'auto' };
  const at = Date.parse('2026-09-04T18:38:00Z');
  // ACT / ASSERT: the override wins in both directions, "auto" defers to the locale
  assert.equal(formatResetExact(at, resetNow, h24), 'today at 18:38');
  assert.equal(formatResetExact(at, resetNow, h12), 'today at 6:38 PM');
  assert.equal(formatResetExact(at, resetNow, auto), 'today at 6:38 PM');
  assert.equal(formatResetExact(Date.parse('2026-09-05T00:05:00Z'), resetNow, h24), 'tomorrow at 00:05');
  assert.equal(resetText(sameDayRow, 'exact', resetNow, h24), 'Resets today at 18:38');
  assert.equal(resetText(sameDayRow, 'exact', resetNow, h12), 'Resets today at 6:38 PM');
  assert.equal(resetAlternate(sameDayRow, 'countdown', resetNow, h24), 'Resets today at 18:38');
  assert.equal(resetAlternate(sameDayRow, 'exact', resetNow, h24), 'Resets in 6h 38m');
}

// --- layout: timeFormat / alwaysShowPace / usageGoal --------------------------

{
  // ARRANGE / ACT
  const empty = emptyLayout();
  const set = normalizeLayout({ timeFormat: '24', alwaysShowPace: true, usageGoal: true });
  const junk = normalizeLayout({ timeFormat: 'military', alwaysShowPace: 'yes', usageGoal: 'yes' });
  // ASSERT: defaults, valid values, and junk
  assert.equal(empty.timeFormat, 'auto');
  assert.equal(empty.alwaysShowPace, false);
  assert.equal(empty.usageGoal, false);
  assert.equal(set.timeFormat, '24');
  assert.equal(set.alwaysShowPace, true);
  assert.equal(set.usageGoal, true);
  assert.equal(junk.timeFormat, 'auto');
  assert.equal(junk.alwaysShowPace, false);
  assert.equal(junk.usageGoal, false);
  assert.equal(normalizeLayout({ timeFormat: '12' }).timeFormat, '12');

  // ASSERT: both survive storage and syncLayout
  const store = memoryStorage();
  saveLayout(store, { cardOrder: ['cursor'], timeFormat: '12', alwaysShowPace: true, usageGoal: true });
  const reloaded = loadLayout(store);
  assert.equal(reloaded.timeFormat, '12');
  assert.equal(reloaded.alwaysShowPace, true);
  assert.equal(reloaded.usageGoal, true);
  const synced = syncLayout(reloaded, ['cursor']);
  assert.equal(synced.timeFormat, '12');
  assert.equal(synced.alwaysShowPace, true);
  assert.equal(synced.usageGoal, true);
  const cleaned = syncLayout({ cardOrder: [], timeFormat: 'nope', alwaysShowPace: 1, usageGoal: 1 }, ['cursor']);
  assert.equal(cleaned.timeFormat, 'auto');
  assert.equal(cleaned.alwaysShowPace, false);
  assert.equal(cleaned.usageGoal, false);
}

// The goal follows wall-clock progress even when no usage has been reported.
{
  const end = Date.parse('2026-09-24T15:00:00Z');
  for (const seconds of [18_000, 604_800, 2_592_000]) {
    const row = { label: 'Session', resetAt: new Date(end).toISOString(), window: seconds, usedPercent: 0 };
    assert.deepEqual(usageGoal(row, end - seconds * 1000), { percent: 0, estimated: false });
    assert.deepEqual(usageGoal(row, end - seconds * 500), { percent: 50, estimated: false });
    assert.deepEqual(usageGoal(row, end), { percent: 100, estimated: false });
    assert.equal(usageGoal(row, end + 60_000), null);
  }
  const monthly = { label: 'Monthly', resetAt: '2026-03-31T12:00:00Z', window: 0 };
  assert.deepEqual(usageGoal(monthly, Date.parse('2026-02-28T12:00:00Z')), { percent: 0, estimated: true });
  assert.deepEqual(usageGoal(monthly, Date.parse('2026-03-31T12:00:00Z')), { percent: 100, estimated: true });
  assert.equal(usageGoal({ ...monthly, label: 'Weekly' }, end), null);
  assert.equal(usageGoal({ ...monthly, resetAt: 'bad' }, end), null);
  // The goal reads like the meter: what should be spent in Used mode, what should remain in Left.
  assert.equal(usageGoalPercent({ percent: 97, estimated: false }, 'used'), 97);
  assert.equal(usageGoalPercent({ percent: 97, estimated: false }, 'left'), 3);
  assert.equal(usageGoalPercent({ percent: 33, estimated: true }, 'left'), 67);
  assert.equal(usageGoalPercent(null, 'left'), null);
}

// --- host payload: shortcut / updates / update / window_secs ------------------

{
  // ARRANGE: every new host key populated, with a GitHub release URL
  const full = parseHostPayload({
    version: '1.11.0',
    shortcut: 'Ctrl+Shift+U',
    shortcut_error: 'already taken',
    updates: 'auto',
    update: { state: 'downloading', version: 'v1.12.0', url: 'https://github.com/akitaonrails/ai-usagebar/releases/tag/v1.12.0', error: '' },
    update_checked_at: 1_700_000_000_000,
    entries: [{
      id: 'anthropic',
      display_name: 'Claude',
      sections: [
        { type: 'metric', label: 'Session', percent: 40, severity: 'low', reset_at: '2026-09-04T14:30:00Z', window_secs: 18000 },
        { type: 'metric', label: 'Weekly', percent: 10, severity: 'low', window_secs: -5 },
        { type: 'metric', label: 'Extra', percent: 5, severity: 'low', window_secs: 'lots' },
      ],
    }],
  });
  // ASSERT: the camelCase fields
  assert.equal(full.shortcut, 'Ctrl+Shift+U');
  assert.equal(full.shortcutError, 'already taken');
  assert.equal(full.updates, 'auto');
  assert.deepEqual(full.update, {
    error: '',
    homebrew: false,
    installable: false,
    state: 'downloading',
    url: 'https://github.com/akitaonrails/ai-usagebar/releases/tag/v1.12.0',
    version: 'v1.12.0',
  });
  assert.equal(full.updateCheckedAt, 1_700_000_000_000);
  assert.equal(full.entries[0].sections[0].window, 18000);
  assert.equal(full.entries[0].sections[1].window, 0);
  assert.equal(full.entries[0].sections[2].window, 0);
  // the window rides onto the projected row
  const rows = projectCards(full, 0)[0].rows;
  assert.equal(rows[0].window, 18000);
  assert.equal(rows[1].window, 0);

  // ASSERT: defensive fallbacks
  const loose = parseHostPayload({
    updates: 'sometimes',
    update: { state: 'exploding', version: 'x'.repeat(50), url: 'https://evil.example/x', error: 'e'.repeat(400) },
    update_checked_at: 'yesterday',
  });
  assert.equal(loose.updates, 'notify');
  assert.equal(loose.update.state, 'available');
  assert.equal(loose.update.url, '');
  assert.equal(loose.update.version.length, 32);
  assert.equal(loose.update.error.length, 300);
  assert.equal(loose.updateCheckedAt, 0);
  assert.equal(parseHostPayload({ update: 'soon' }).update, null);
  assert.equal(parseHostPayload({ update: ['x'] }).update, null);
  assert.equal(parseHostPayload({ update_checked_at: Infinity }).updateCheckedAt, 0);
  assert.equal(parseHostPayload({ shortcut: 's'.repeat(80) }).shortcut.length, 64);

  // ASSERT: emptyPayload carries the defaults
  const empty = emptyPayload();
  assert.equal(empty.shortcut, '');
  assert.equal(empty.shortcutError, '');
  assert.equal(empty.updates, 'notify');
  assert.equal(empty.update, null);
  assert.equal(empty.updateCheckedAt, 0);
  assert.equal(payload.updates, 'notify');
  assert.equal(payload.update, null);

  // ASSERT: refresh_minutes keeps only the offered intervals, else the 5-minute default
  assert.equal(parseHostPayload({ refresh_minutes: 10 }).refreshMinutes, 10);
  assert.equal(parseHostPayload({ refresh_minutes: 1 }).refreshMinutes, 1);
  assert.equal(parseHostPayload({ refresh_minutes: 7 }).refreshMinutes, 5);
  assert.equal(parseHostPayload({ refresh_minutes: 60 }).refreshMinutes, 60);
  assert.equal(parseHostPayload({ refresh_minutes: '10' }).refreshMinutes, 10);
  assert.equal(parseHostPayload({ refresh_minutes: 'often' }).refreshMinutes, 5);
  assert.equal(parseHostPayload({}).refreshMinutes, 5);
  assert.equal(empty.refreshMinutes, 5);
}

// --- pace / paceText / paceVisible --------------------------------------------

{
  // ARRANGE: a 5-hour window; `now` is the reference clock
  const window = 5 * 3600;
  const now = Date.parse('2026-09-04T12:00:00Z');
  const resetAfter = (ms) => new Date(now + ms).toISOString();
  const row = (usedPercent, elapsedMs, extra) => ({
    kind: 'metric',
    usedPercent,
    leftPercent: 100 - usedPercent,
    window,
    resetAt: resetAfter(window * 1000 - elapsedMs),
    ...extra,
  });

  // ACT / ASSERT: 40% spent at half the window projects 80% → ahead, 20% spare
  const ahead = pace(row(40, 2.5 * 3600_000), now);
  assert.equal(ahead.state, 'ahead');
  assert.equal(Math.round(ahead.projectedPercent), 80);
  assert.equal(ahead.sparePercent, 20);
  assert.equal(ahead.elapsedPercent, 50);
  assert.equal(ahead.runsOutMs, null);
  assert.equal(paceText(ahead, now), '~20% left at reset');
  assert.equal(paceVisible(ahead, { alwaysShowPace: false }), false);
  assert.equal(paceVisible(ahead, { alwaysShowPace: true }), true);
  assert.equal(paceVisible(ahead, emptyLayout()), false);

  // 45% at half the window is exactly the 90% boundary → still ahead
  assert.equal(pace(row(45, 2.5 * 3600_000), now).state, 'ahead');

  // 50% spent at half the window projects 100% → onTrack, nothing spare
  const close = pace(row(50, 2.5 * 3600_000), now);
  assert.equal(close.state, 'onTrack');
  assert.equal(close.sparePercent, 0);
  assert.equal(close.runsOutMs, null);
  assert.equal(paceText(close, now), '~0% spare');
  assert.equal(paceVisible(close, { alwaysShowPace: false }), true);

  // 48.5% at half the window projects 97% → onTrack with 3% spare
  const nearly = pace(row(48.5, 2.5 * 3600_000), now);
  assert.equal(nearly.state, 'onTrack');
  assert.equal(paceText(nearly, now), '~3% spare');
  // a negative spare never shows as "-N% spare"
  assert.equal(paceText({ state: 'onTrack', sparePercent: -1, projectedPercent: 101, runsOutMs: null, elapsedPercent: 50 }, now), '~0% spare');
  assert.equal(paceText({ state: 'ahead', sparePercent: 12, projectedPercent: 88, runsOutMs: null, elapsedPercent: 50 }, now), '~12% left at reset');

  // 80% spent after 2h projects 200% → behind, runs out at 2h30 (30m from now), before the reset
  const behind = pace(row(80, 2 * 3600_000), now);
  assert.equal(behind.state, 'behind');
  assert.equal(Math.round(behind.projectedPercent), 200);
  assert.equal(behind.sparePercent, -100);
  assert.equal(behind.elapsedPercent, 40);
  assert.ok(behind.runsOutMs > now);
  assert.ok(behind.runsOutMs < Date.parse(row(80, 2 * 3600_000).resetAt));
  assert.equal(Math.round((behind.runsOutMs - now) / 60_000), 30);
  assert.equal(paceText(behind, now), 'Limit in 30m');
  assert.equal(paceText(behind, now, { resetTimes: 'countdown' }), 'Limit in 30m');
  assert.equal(paceVisible(behind, { alwaysShowPace: false }), true);

  // exact reset times turn the countdown into a clock time (formatResetExact's wording)
  const exact = paceText(behind, now, { resetTimes: 'exact', timeZone: 'UTC' });
  assert.ok(exact.startsWith('Limit today at ') || exact.startsWith('Limit tomorrow at '), exact);
  assert.equal(exact, 'Limit ' + formatResetExact(behind.runsOutMs, now, { timeZone: 'UTC' }));
  // timeFormat flows through
  assert.equal(
    paceText(behind, now, { resetTimes: 'exact', timeZone: 'UTC', timeFormat: '24' }),
    'Limit today at 12:30',
  );
  assert.equal(
    paceText(behind, now, { resetTimes: 'exact', timeZone: 'UTC', timeFormat: '12' }),
    'Limit today at 12:30 PM',
  );

  // a spent meter (100%, "Limit reached") has no pace at all: no tick, no text, not visible
  const spent = pace(row(100, 2 * 3600_000), now);
  assert.equal(spent, null);
  assert.equal(paceTickPercent(spent), null);
  assert.equal(paceText(spent, now), '');
  assert.equal(paceVisible(spent, { alwaysShowPace: true }), false);
  assert.equal(pace(row(100.5, 2 * 3600_000), now), null); // past the limit is still spent
  // one percent short of the limit is still a live row: behind, with the tick on the bar
  const almostSpent = pace(row(99, 2 * 3600_000), now);
  assert.equal(almostSpent.state, 'behind');
  assert.equal(almostSpent.elapsedPercent, 40);
  assert.equal(paceTickPercent(almostSpent), 40);
  // behind without a run-out instant has no text: the flame alone
  const noRunOut = { state: 'behind', sparePercent: -100, projectedPercent: 200, runsOutMs: null, elapsedPercent: 40 };
  assert.equal(paceText(noRunOut, now), '');
  assert.equal(paceText(noRunOut, now, { resetTimes: 'exact', timeZone: 'UTC' }), '');

  // ASSERT: the tick sits in the meter's space, which always fills with the
  // consumed share — the Used/Left toggle reads the headline, never the ink
  assert.equal(paceTickPercent(behind), 40);
  assert.equal(paceTickPercent(ahead), 50);
  assert.equal(paceTickPercent({ ...ahead, elapsedPercent: 250 }), 100);
  assert.equal(paceTickPercent({ ...ahead, elapsedPercent: -5 }), 0);
  assert.equal(paceTickPercent({ ...ahead, elapsedPercent: NaN }), 0);
  assert.equal(paceTickPercent(null), null);

  // ASSERT: no signal → null
  assert.equal(pace(row(50, 30_000), now), null); // 30s in: under the 1% / 60s floor
  assert.equal(pace(row(50, 179_000), now), null); // 1% of 5h is 3m
  assert.notEqual(pace(row(50, 180_000), now), null);
  assert.equal(pace(row(50, 2 * 3600_000, { window: 0 }), now), null);
  assert.equal(pace({ kind: 'metric', usedPercent: 50, leftPercent: 50, resetAt: resetAfter(3600_000) }, now), null);
  assert.equal(pace(row(50, 2 * 3600_000, { resetAt: 'not-a-date' }), now), null);
  assert.equal(pace(row(50, 2 * 3600_000, { resetAt: '' }), now), null);
  assert.equal(pace({ ...row(50, 2 * 3600_000), resetAt: resetAfter(-1) }, now), null); // already reset
  assert.equal(pace(row(0, 2 * 3600_000), now), null); // nothing spent: no rate to project
  assert.equal(pace(null, now), null);
  assert.equal(pace({ kind: 'text', label: 'Balance', value: '$1' }, now), null);
  assert.equal(paceText(null, now), '');
  assert.equal(paceVisible(null, { alwaysShowPace: true }), false);

  // ASSERT: a projected card row carries enough for pace() straight from the host payload
  const hosted = parseHostPayload({
    entries: [{ id: 'anthropic', display_name: 'Claude', sections: [
      { type: 'metric', label: 'Session', percent: 40, severity: 'low', reset_at: resetAfter(2.5 * 3600_000), window_secs: window },
    ] }],
  });
  assert.equal(pace(projectCards(hosted, now)[0].rows[0], now).state, 'ahead');
}

// --- shortcutFromKeyEvent ----------------------------------------------------

{
  const press = (code, mods, key) => ({
    key: key || '',
    code,
    ctrlKey: !!(mods && mods.ctrl),
    altKey: !!(mods && mods.alt),
    shiftKey: !!(mods && mods.shift),
    metaKey: !!(mods && mods.meta),
  });
  assert.equal(shortcutFromKeyEvent(press('KeyU', { ctrl: true, shift: true }, 'U')), 'Ctrl+Shift+U');
  assert.equal(shortcutFromKeyEvent(press('F5', { alt: true }, 'F5')), 'Alt+F5');
  assert.equal(shortcutFromKeyEvent(press('Space', { meta: true }, ' ')), 'Win+Space');
  assert.equal(shortcutFromKeyEvent(press('Digit1', { ctrl: true, alt: true }, '1')), 'Ctrl+Alt+1');
  assert.equal(shortcutFromKeyEvent(press('F24', { ctrl: true }, 'F24')), 'Ctrl+F24');
  assert.equal(shortcutFromKeyEvent(press('ArrowUp', { ctrl: true }, 'ArrowUp')), 'Ctrl+Up');
  assert.equal(shortcutFromKeyEvent(press('ArrowLeft', { ctrl: true, meta: true }, 'ArrowLeft')), 'Ctrl+Win+Left');
  assert.equal(shortcutFromKeyEvent(press('Backslash', { ctrl: true }, '\\')), 'Ctrl+\\');
  assert.equal(shortcutFromKeyEvent(press('Backquote', { alt: true }, '`')), 'Alt+`');
  assert.equal(shortcutFromKeyEvent(press('BracketLeft', { ctrl: true }, '[')), 'Ctrl+[');
  assert.equal(shortcutFromKeyEvent(press('Quote', { ctrl: true }, "'")), "Ctrl+'");
  assert.equal(shortcutFromKeyEvent(press('PageDown', { ctrl: true }, 'PageDown')), 'Ctrl+PageDown');
  // full modifier order: Ctrl, Alt, Shift, Win
  assert.equal(
    shortcutFromKeyEvent(press('KeyA', { ctrl: true, alt: true, shift: true, meta: true }, 'A')),
    'Ctrl+Alt+Shift+Win+A',
  );
  // no Ctrl/Alt/Win → null, even with Shift
  assert.equal(shortcutFromKeyEvent(press('KeyU', { shift: true }, 'U')), null);
  assert.equal(shortcutFromKeyEvent(press('KeyU', {}, 'u')), null);
  // modifier-only presses and Escape → null
  assert.equal(shortcutFromKeyEvent(press('ShiftLeft', { shift: true }, 'Shift')), null);
  assert.equal(shortcutFromKeyEvent(press('ControlLeft', { ctrl: true }, 'Control')), null);
  assert.equal(shortcutFromKeyEvent(press('AltRight', { alt: true }, 'Alt')), null);
  assert.equal(shortcutFromKeyEvent(press('MetaLeft', { meta: true }, 'Meta')), null);
  assert.equal(shortcutFromKeyEvent(press('Escape', { ctrl: true }, 'Escape')), null);
  // unknown codes → null
  assert.equal(shortcutFromKeyEvent(press('F25', { ctrl: true }, 'F25')), null);
  assert.equal(shortcutFromKeyEvent(press('NumpadAdd', { ctrl: true }, '+')), null);
  assert.equal(shortcutFromKeyEvent(press('CapsLock', { ctrl: true }, 'CapsLock')), null);
  assert.equal(shortcutFromKeyEvent(press('', { ctrl: true }, '')), null);
  assert.equal(shortcutFromKeyEvent(press('toString', { ctrl: true }, '')), null);
  assert.equal(shortcutFromKeyEvent(null), null);
}

// --- displayShortcut -------------------------------------------------------------

{
  // macOS shows the canonical "Win"/"Alt" modifiers as "Cmd"/"Option"; the stored value is untouched.
  assert.equal(displayShortcut('Win+U', 'macos'), 'Cmd+U');
  assert.equal(displayShortcut('Alt+U', 'macos'), 'Option+U');
  assert.equal(displayShortcut('Ctrl+Alt+Shift+Win+K', 'macos'), 'Ctrl+Option+Shift+Cmd+K');
  assert.equal(displayShortcut('Win+U', 'windows'), 'Win+U');
  assert.equal(displayShortcut('Win+U', ''), 'Win+U');
  assert.equal(displayShortcut('', 'macos'), '');
  assert.equal(displayShortcut(undefined, 'macos'), '');
}

// --- popoverShortcut --------------------------------------------------------------

{
  const chord = (key, code, mods = {}) => ({
    key, code, metaKey: true, ctrlKey: false, altKey: false, shiftKey: false, ...mods,
  });
  assert.equal(popoverShortcut(chord(',', 'Comma'), 'macos'), 'settings');
  assert.equal(popoverShortcut(chord('1', 'Digit1'), 'macos'), 0);
  assert.equal(popoverShortcut(chord('9', 'Digit9'), 'macos'), 8);
  assert.equal(popoverShortcut(chord('&', 'Digit1'), 'macos'), 0, 'AZERTY');
  assert.equal(popoverShortcut(chord(',', 'KeyM'), 'macos'), 'settings', 'comma by character');
  assert.equal(popoverShortcut(chord('0', 'Digit0'), 'macos'), null);
  assert.equal(popoverShortcut(chord(',', 'Comma', { isComposing: true }), 'macos'), null);
  assert.equal(popoverShortcut(chord('1', 'Digit1', { repeat: true }), 'macos'), null);
  assert.equal(popoverShortcut(chord('1', 'Digit1', {
    target: { isContentEditable: true, closest: () => null },
  }), 'macos'), null);
  const control = (tag) => ({
    closest: (selector) => selector.split(', ').includes(tag) ? {} : null,
  });
  for (const tag of ['input', 'textarea', 'select', '[role="textbox"]', '[role="combobox"]']) {
    assert.equal(popoverShortcut(chord(',', 'Comma', { target: control(tag) }), 'macos'), null, tag);
  }
  assert.equal(popoverShortcut(chord('1', 'Digit1', { target: control('button') }), 'macos'), 0);
  for (const mods of [{ metaKey: false }, { ctrlKey: true }, { altKey: true }, { shiftKey: true }]) {
    assert.equal(popoverShortcut(chord(',', 'Comma', mods), 'macos'), null);
    assert.equal(popoverShortcut(chord('1', 'Digit1', mods), 'macos'), null);
  }
  for (const os of ['windows', 'linux', '']) {
    assert.equal(popoverShortcut(chord(',', 'Comma'), os), null);
    assert.equal(popoverShortcut(chord('1', 'Digit1'), os), null);
  }
  assert.equal(popoverShortcut(null, 'macos'), null);

  assert.equal(tabShortcutDigit(0, 'macos'), '1');
  assert.equal(tabShortcutDigit(8, 'macos'), '9');
  assert.equal(tabShortcutDigit(9, 'macos'), '');
  assert.equal(tabShortcutDigit(0, 'windows'), '');

  // Every Radix surface in components/ui that can be open, plus the recorder.
  let asked = '';
  assert.equal(shortcutBlocked({ querySelector: (selector) => { asked = selector; return {}; } }), true);
  assert.equal(shortcutBlocked({ querySelector: () => null }), false);
  for (const slot of ['popover-content', 'dropdown-menu-content', 'dropdown-menu-sub-content', 'select-content', 'dialog-content']) {
    assert.ok(asked.includes(`[data-slot="${slot}"][data-state="open"]`), slot);
  }
  assert.ok(asked.includes('[data-recording]'));
  assert.ok(!asked.includes('tooltip-content'), 'a hover hint never blocks a shortcut');

  // No DOM runner here: pin the capture phase and the hint's platform gate.
  const hook = readFileSync(new URL('./src/lib/popoverShortcut.ts', import.meta.url), 'utf8');
  assert.match(hook, /document\.addEventListener\("keydown", onKeyDown, true\)/);
  const chrome = readFileSync(new URL('./src/components/Chrome.tsx', import.meta.url), 'utf8');
  assert.match(chrome, /shortcut=\{payload\.os === "macos" \? "⌘," : undefined\}/);
}

// --- escapeAction -----------------------------------------------------------------

{
  const press = (key = 'Escape') => ({
    key, defaultPrevented: false, preventDefault() { this.defaultPrevented = true; },
  });
  let event = press();
  assert.equal(escapeAction(event, { screen: 'dashboard', inMenu: false }), 'close');
  assert.equal(event.defaultPrevented, true, 'a close consumes Escape');
  event = press();
  assert.equal(escapeAction(event, { screen: 'customize', inMenu: false }), 'back');
  assert.equal(event.defaultPrevented, true, 'a back consumes Escape');
  event = press();
  assert.equal(escapeAction(event, { screen: 'dashboard', inMenu: true }), 'close', 'the dashboard closes even from a menu');
  assert.equal(event.defaultPrevented, true);
  event = press();
  assert.equal(escapeAction(event, { screen: 'settings', inMenu: true }), null, 'a menu outside the dashboard owns Escape');
  assert.equal(event.defaultPrevented, false);
  for (const screen of ['dashboard', 'customize', 'provider']) {
    event = press();
    assert.equal(escapeAction(event, { screen, inMenu: false, inDrag: true }), null, 'Escape leaves the current screen during a drag');
    assert.equal(event.defaultPrevented, true, 'the host does not handle a drag cancellation');
  }
  event = press('Enter');
  assert.equal(escapeAction(event, { screen: 'dashboard', inMenu: false }), null);
  assert.equal(event.defaultPrevented, false);
  assert.equal(escapeAction(null, { screen: 'dashboard', inMenu: false }), null);
  assert.equal(escapeAction(undefined, { screen: 'dashboard', inMenu: false }), null);

  // No DOM runner here: pin the wiring in App.tsx and the header buttons.
  const app = readFileSync(new URL('./src/App.tsx', import.meta.url), 'utf8');
  assert.match(app, /querySelector\("\[data-tray-drag-active\]"\)/);
  assert.match(app, /escapeAction\(event, \{ screen, inMenu, inDrag \}\)/);
  const dnd = readFileSync(new URL('./src/components/dnd.tsx', import.meta.url), 'utf8');
  assert.match(dnd, /data-tray-drag-active=\{isDragging \|\| undefined\}/);
  const section = readFileSync(
    new URL('./src/components/ProviderSection.tsx', import.meta.url),
    'utf8',
  );
  assert.ok(
    !section.includes('onKeyDown={(event) => event.stopPropagation()}'),
    'header buttons must not swallow Escape',
  );
  assert.equal(
    section.split('if (event.key !== "Escape") event.stopPropagation();').length - 1,
    3,
    'three header handlers let Escape bubble',
  );
}

// --- ShortcutRecorder wiring guard -----------------------------------------------
// The macOS tray is a WKWebView, and WebKit does not focus a <button> when it is
// clicked (WebKit bug 22261), so the recorder must capture the chord on `document`
// while recording rather than on the button. There is no DOM runner here to catch a
// regression to a button-local handler, so pin the wiring.
{
  const source = readFileSync(
    new URL('./src/components/ShortcutRecorder.tsx', import.meta.url),
    'utf8',
  );
  assert.ok(
    source.includes('document.addEventListener("keydown"'),
    'ShortcutRecorder must listen for keydown on document',
  );
  assert.ok(
    !source.includes('onKeyDown={'),
    'ShortcutRecorder must not put the recording handler on the button',
  );
}

// --- update status helpers -------------------------------------------------------

{
  const now = 1_700_000_000_000;
  assert.equal(formatAgo(0), 'just now');
  assert.equal(formatAgo(59_000), 'just now');
  assert.equal(formatAgo(5 * 60_000), '5m ago');
  assert.equal(formatAgo(2 * 3600_000 + 5 * 60_000), '2h ago');
  assert.equal(formatAgo(3 * 86_400_000 + 3600_000), '3d ago');
  assert.equal(formatAgo(-5), 'just now');

  const noUpdate = (checkedAt) => ({ ...emptyPayload(), updateCheckedAt: checkedAt });
  assert.equal(updateStatusLabel(noUpdate(0), now), 'Not checked yet');
  assert.equal(updateStatusLabel(noUpdate(now - 5 * 60_000), now), 'Up to date · checked 5m ago');
  assert.equal(updateStatusLabel(noUpdate(now - 10_000), now), 'Up to date · checked just now');

  const withUpdate = (state, extra) => ({
    ...emptyPayload(),
    updateCheckedAt: now,
    update: { error: '', state, url: '', version: '1.11.0', ...extra },
  });
  assert.equal(updateStatusLabel(withUpdate('available'), now), 'v1.11.0 available');
  assert.equal(updateStatusLabel(withUpdate('available', { version: 'v1.11.0' }), now), 'v1.11.0 available');
  assert.equal(updateStatusLabel(withUpdate('downloading'), now), 'Downloading v1.11.0…');
  assert.equal(updateStatusLabel(withUpdate('installing'), now), 'Installing…');
  assert.equal(updateStatusLabel(withUpdate('failed', { error: 'checksum mismatch' }), now), "Couldn't update: checksum mismatch");
  assert.equal(updateStatusLabel(withUpdate('failed'), now), "Couldn't update");
  assert.equal(updateStatusLabel(withUpdate('checking'), now), 'Checking…');
  assert.equal(parseHostPayload({ update: { state: 'checking', version: '' } }).update.state, 'checking');

  assert.equal(updateBannerPending(emptyPayload()), false);
  assert.equal(updateBannerPending(withUpdate('available')), true);
  assert.equal(updateBannerPending(withUpdate('failed')), true);
  assert.equal(updateBannerPending(withUpdate('checking')), false);
  assert.equal(updateBannerPending(withUpdate('failed', { version: '' })), false, 'a failed check is not an update');
  assert.equal(updateBannerPending(null), false);

  // One action table for the banner and the dialog.
  const repo = 'https://github.com/akitaonrails/ai-usagebar';
  const release = 'https://github.com/akitaonrails/ai-usagebar/releases/tag/v1.11.0';
  assert.equal(updateAction(null, repo).cmd, 'check-update');
  assert.equal(updateAction(withUpdate('checking').update, repo).busy, true);
  assert.equal(updateAction(withUpdate('downloading').update, repo).label, 'Downloading…');
  assert.deepEqual(updateAction(withUpdate('available', { installable: true }).update, repo), {
    busy: false,
    cmd: 'install-update',
    label: 'Install Update',
    url: '',
  });
  // Not installable here: never a dead Install, always the release page.
  assert.deepEqual(updateAction(withUpdate('available', { url: release }).update, repo), {
    busy: false,
    cmd: 'open-url',
    label: 'View Release',
    url: release,
  });
  assert.equal(updateAction(withUpdate('available').update, repo).url, repo + '/releases/latest');
  assert.equal(updateAction(withUpdate('failed').update, repo).cmd, 'install-update');
  assert.equal(updateMessage(withUpdate('available', { installable: true }).update), 'AI Usage v1.11.0 is ready to install.');
  assert.match(updateMessage(withUpdate('available').update), /release page/);
  const caskUpdate = withUpdate('available', { homebrew: true }).update;
  assert.equal(updateAction(caskUpdate, repo).cmd, 'open-url');
  assert.equal(updateMessage(caskUpdate), 'brew upgrade --cask ai-usagebar');
  assert.equal(updateMessage(withUpdate('failed', { error: 'offline' }).update), "Couldn't update: offline");
  assert.equal(updateMessage(withUpdate('failed', { error: 'HTTP 503', version: '' }).update), "Couldn't check: HTTP 503");
  assert.equal(updateMessage(null), '');
  // The banner leaves progress to its button: the sentence keeps naming the release.
  for (const state of ['checking', 'downloading', 'installing']) {
    const msg = bannerMessage(withUpdate(state, { installable: true }).update);
    assert.equal(msg, 'AI Usage v1.11.0 is ready to install.', state);
    assert.doesNotMatch(msg, /Updating|Downloading|Installing|Looking/, state);
  }
  assert.equal(bannerMessage(withUpdate('failed', { error: 'offline' }).update), "Couldn't update: offline");
  assert.equal(bannerMessage(null), '');
  assert.equal(parseHostPayload({ update: { state: 'available', installable: 'yes' } }).update.installable, false);
  assert.equal(parseHostPayload({ update: { state: 'available', installable: true } }).update.installable, true);

  assert.equal(updateModeLabel('auto'), 'Automatic');
  assert.equal(updateModeLabel('notify'), 'Notify me');
  assert.equal(updateModeLabel('off'), 'Off');
  assert.equal(updateModeLabel('whenever'), 'Notify me');
  assert.equal(updateModeLabel(undefined), 'Notify me');
}

// --- SuperGrok labels / displayPlan equality ----------------------------------

{
  // ARRANGE: SuperGrok names the overall meter "<Window> usage" (older
  // reports used "<Window> Build credits"); Grok proper does not.
  const grok = parseHostPayload({
    entries: [
      { id: 'supergrok', display_name: 'SuperGrok', plan: 'SuperGrok', sections: [
        { type: 'metric', label: 'Weekly Build credits', percent: 12, severity: 'low' },
        { type: 'metric', label: 'Monthly Build credits', percent: 3, severity: 'low' },
        { type: 'metric', label: 'Build credits', percent: 3, severity: 'low' },
      ] },
      { id: 'supergrok@work', display_name: 'SuperGrok', plan: 'SuperGrok Heavy', sections: [
        { type: 'metric', label: 'Weekly Build credits', percent: 1, severity: 'low' },
      ] },
      { id: 'grok', display_name: 'Grok', sections: [
        { type: 'metric', label: 'Weekly Build credits', percent: 1, severity: 'low' },
      ] },
    ],
  });
  // ACT
  const [personal, work, plain] = projectCards(grok, 0);
  // ASSERT: only the trailing " Build credits" goes, only for supergrok
  assert.deepEqual(personal.rows.map((r) => r.label), ['Weekly', 'Monthly', 'Build credits']);
  assert.deepEqual(personal.rows.map(rowKey), ['metric:Weekly', 'metric:Monthly', 'metric:Build credits']);
  assert.deepEqual(work.rows.map((r) => r.label), ['Weekly']);
  assert.deepEqual(plain.rows.map((r) => r.label), ['Weekly Build credits']);

  const usageNamed = parseHostPayload({
    entries: [
      { id: 'supergrok', display_name: 'SuperGrok', plan: 'SuperGrok', sections: [
        { type: 'metric', label: 'Weekly usage', percent: 90, severity: 'critical' },
        { type: 'metric', label: 'Grok Build', percent: 87, severity: 'high' },
        { type: 'metric', label: 'Grok Chat', percent: 3, severity: 'low' },
      ] },
    ],
  });
  const [usageCard] = projectCards(usageNamed, 0);
  assert.deepEqual(usageCard.rows.map((r) => r.label), ['Weekly', 'Grok Build', 'Grok Chat']);
  // Ungrouped rows are quota windows the Native tab may headline.
  assert.deepEqual(usageCard.rows.map((r) => r.grouped), [false, false, false]);

  // ASSERT: a plan equal to the title vanishes; a prefixed plan keeps its tail
  assert.equal(displayPlan(personal.title, personal.plan), '');
  assert.equal(displayPlan(work.title, work.plan), 'Heavy');
  assert.equal(displayPlan('SuperGrok', 'supergrok'), '');
  assert.equal(displayPlan('Claude', 'Claude'), '');
  assert.equal(displayPlan('Claude', 'Claude Max 5x'), 'Max 5x');
  assert.equal(displayPlan('', 'Plus'), 'Plus');
}

// --- quotaAlternate ----------------------------------------------------------

assert.equal(quotaAlternate({ kind: 'metric', leftPercent: 81, usedPercent: 19 }, 'left'), '19% used');
assert.equal(quotaAlternate({ kind: 'metric', leftPercent: 81, usedPercent: 19 }, 'used'), '81% left');
assert.equal(quotaAlternate({ kind: 'metric', leftPercent: 0, usedPercent: 100 }, 'left'), '');
assert.equal(quotaAlternate({ kind: 'metric', leftPercent: 0, usedPercent: 100 }, 'used'), '');
assert.equal(quotaAlternate({ kind: 'text', label: 'Balance', value: '$1' }, 'left'), '');
assert.equal(quotaAlternate(null, 'left'), '');

// --- first launch: seedLayout / hintPending ---------------------------------

{
  // ARRANGE: providers with and without credentials on this machine
  const entries = [
    { id: 'anthropic', error: '' },
    { id: 'openai', error: 'HTTP 401: authentication rejected' },
    { id: 'zai', error: 'no API key configured for zai' },
    { id: 'openrouter', error: 'No API key' },
  ];

  // ACT
  const seeded = seedLayout(emptyLayout(), entries);

  // ASSERT: first launch only marks the layout seeded — nothing is hidden any
  // more, since the list's switch is the provider's `enabled` in config.toml
  assert.equal(seeded.seeded, true);
  assert.equal(seeded.hidden, undefined);
  assert.equal(hintPending(seeded), true);

  // ACT: a second payload is not a first launch
  assert.strictEqual(seedLayout(seeded, entries), seeded);

  // ASSERT: no entries (host error) is not a first launch
  assert.equal(seedLayout(emptyLayout(), []).seeded, false);
  assert.equal(seedLayout(emptyLayout(), null).seeded, false);
  assert.equal(hintPending(emptyLayout()), false);

  // ASSERT: the flags survive storage and syncLayout; the hint can be dismissed
  const store = memoryStorage();
  saveLayout(store, { ...seeded, hintDismissed: true });
  const loaded = loadLayout(store);
  assert.equal(loaded.seeded, true);
  assert.equal(loaded.hintDismissed, true);
  assert.equal(hintPending(loaded), false);
  const synced = syncLayout(loaded, ['anthropic', 'openai', 'zai', 'openrouter']);
  assert.equal(synced.seeded, true);
  assert.equal(synced.hintDismissed, true);
  assert.equal(emptyLayout().seeded, false);
  assert.equal(emptyLayout().hintDismissed, false);
  assert.equal(normalizeLayout({ seeded: 'yes', hintDismissed: 1 }).seeded, false);
}

// --- absorbPayload ------------------------------------------------------------

{
  // ARRANGE: a remembered layout with a custom order
  const remembered = {
    ...emptyLayout(),
    cardOrder: ['openai', 'anthropic'],
    seeded: true,
    hintDismissed: true,
  };

  // ACT + ASSERT: the host's empty placeholder payload leaves it untouched
  assert.strictEqual(absorbPayload(remembered, []), remembered);
  assert.strictEqual(absorbPayload(remembered, null), remembered);

  // ACT + ASSERT: a real payload syncs (appends new ids after the remembered order)
  const entries = [{ id: 'anthropic', error: '' }, { id: 'openai', error: '' }, { id: 'zai', error: 'no API key' }, { id: 'cursor', error: '' }];
  const synced = absorbPayload(remembered, entries);
  assert.deepEqual(synced.cardOrder, ['openai', 'anthropic', 'zai', 'cursor']);
  assert.equal(synced.seeded, true);

  // ACT + ASSERT: a fresh layout gets seeded by its first real payload, hiding nothing
  const fresh = absorbPayload(emptyLayout(), entries);
  assert.equal(fresh.seeded, true);
  assert.equal(fresh.hidden, undefined);
  assert.equal(hintPending(fresh), true);
}

// --- the single provider list: providerListRows / reorderProviderRows --------

{
  // ARRANGE: a catalog with three on (one without a card on screen) and two
  // off (one with a card still on screen), plus a custom provider only the
  // report knows
  const providers = [
    { id: 'anthropic', name: 'Claude', enabled: true, configured: true, env: '', signIn: '', action: '', addAccounts: ['code', 'desktop'] },
    { id: 'openai', name: 'Codex', enabled: true, configured: false, env: '', signIn: 'Run `codex login`', action: 'terminal', addAccounts: ['codex'] },
    { id: 'supergrok', name: 'SuperGrok', enabled: true, configured: false, env: '', signIn: '', action: 'terminal', addAccounts: [] },
    { id: 'zai', name: 'Z.AI', enabled: false, configured: false, env: '', signIn: '', action: 'settings', addAccounts: [] },
    { id: 'moonshot', name: 'Moonshot', enabled: false, configured: true, env: '', signIn: '', action: 'settings', addAccounts: [] },
  ];
  const cards = [
    { id: 'zai', title: 'Z.AI', icon: 'zai', rows: [{ kind: 'metric' }] },
    { id: 'anthropic', title: 'Claude', icon: 'anthropic', rows: [{ kind: 'metric' }, { kind: 'text' }] },
    { id: 'openai@work', title: 'Work', icon: 'openai', rows: [{ kind: 'metric' }, { kind: 'metric' }] },
    { id: 'openai@home', title: 'Home', icon: 'openai', rows: [{ kind: 'metric' }] },
    { id: 'my-llm', title: 'My LLM', icon: 'ollama', rows: [{ kind: 'metric' }] },
  ];
  const layout = { ...emptyLayout(), cardOrder: ['zai', 'anthropic', 'openai@work', 'openai@home', 'my-llm'] };

  // ACT
  const { enabled, disabled } = providerListRows(providers, cards, layout);

  // ASSERT: the enabled block follows the dashboard's first-card order — the
  // switched-off provider's card takes no row — and an enabled provider with no
  // card on screen trails the block, in the catalog's order
  assert.deepEqual(enabled.map((row) => row.id), ['anthropic', 'openai', 'my-llm', 'supergrok']);
  assert.deepEqual(disabled.map((row) => row.id), ['zai', 'moonshot']);

  // ASSERT: accounts group under their provider, keeping the dashboard's order
  const codex = enabled.find((row) => row.id === 'openai');
  assert.deepEqual(codex.cards.map((card) => card.id), ['openai@work', 'openai@home']);
  assert.deepEqual(codex.cards.map((card) => card.metrics), [2, 1]);
  assert.equal(codex.state, 'needs');
  assert.equal(codex.signIn, 'Run `codex login`');
  assert.deepEqual(codex.addAccounts, ['codex']);

  // ASSERT: a catalog-less card is a custom row: on, no switch, its own place
  const custom = enabled.find((row) => row.id === 'my-llm');
  assert.equal(custom.switchable, false);
  assert.equal(custom.enabled, true);
  assert.equal(custom.state, '');
  assert.equal(custom.name, 'My LLM');
  assert.equal(custom.icon, 'ollama');
  assert.deepEqual(custom.cards, [{ id: 'my-llm', title: 'My LLM', metrics: 1 }]);

  // ASSERT: the disabled block reads the catalog's status and keeps its card
  const offZai = disabled.find((row) => row.id === 'zai');
  assert.equal(offZai.state, 'off');
  assert.equal(offZai.switchable, true);
  assert.deepEqual(offZai.cards.map((card) => card.id), ['zai']);
  const offMoonshot = disabled.find((row) => row.id === 'moonshot');
  assert.equal(offMoonshot.state, 'off-ready');
  assert.deepEqual(offMoonshot.cards, []);

  // ACT: drag My LLM to the top; its provider's cards move together
  const moved = reorderProviderRows(layout.cardOrder, enabled, ['my-llm', 'anthropic', 'openai', 'supergrok']);

  // ASSERT: Codex's two accounts stay in their own order, and the switched-off
  // card waits after them
  assert.deepEqual(moved, ['my-llm', 'anthropic', 'openai@work', 'openai@home', 'zai']);

  // ASSERT: providerOf links an account card to its provider
  assert.equal(providerOf('anthropic@work'), 'anthropic');
  assert.equal(providerOf('anthropic'), 'anthropic');
}

// --- provider accounts: grouping, tabs, labels, and the "+" decision -------

{
  // ARRANGE: dashboard order with one provider's two accounts, a plain card, and a
  // custom provider's card the catalog doesn't know
  const cards = [
    { id: 'zai', title: 'Z.AI', icon: 'zai', rows: [{ kind: 'metric' }] },
    { id: 'anthropic', title: 'Claude', icon: 'anthropic', rows: [{ kind: 'metric' }, { kind: 'metric' }] },
    { id: 'anthropic@work', title: 'Claude · work', icon: 'anthropic', rows: [{ kind: 'metric' }, { kind: 'metric' }, { kind: 'metric' }] },
    { id: 'my-llm', title: 'My LLM', icon: 'ollama', rows: [{ kind: 'metric' }] },
  ];
  const layout = emptyLayout();

  // ACT: group the dashboard's cards by provider
  const groups = providerGroups(cards);

  // ASSERT: groups follow the first-card order; several accounts land in one
  // group; a catalog-less card is a group of one
  assert.deepEqual(groups.map((group) => group.id), ['zai', 'anthropic', 'my-llm']);
  assert.deepEqual(groups[1].cards.map((card) => card.id), ['anthropic', 'anthropic@work']);
  assert.deepEqual(groups[2].cards.map((card) => card.id), ['my-llm']);

  // ACT: the remembered account tab, then the fallbacks
  // ASSERT: a remembered tab that is one of the provider's cards wins, over primary
  assert.equal(activeAccountTab(groups[1].cards, { ...layout, accountTab: { anthropic: 'anthropic@work' } }, 'anthropic', 'anthropic'), 'anthropic@work');
  // ASSERT: with no value, the payload's primary is worth when it is one of the group's cards
  assert.equal(activeAccountTab(groups[1].cards, layout, 'anthropic', 'anthropic@work'), 'anthropic@work');
  // ASSERT: a remembered tab no card holds yields to a valid primary
  assert.equal(activeAccountTab(groups[1].cards, { ...layout, accountTab: { anthropic: 'anthropic@gone' } }, 'anthropic', 'anthropic@work'), 'anthropic@work');
  // ASSERT: a primary of another provider (or none) doesn't count; the first card is worth
  assert.equal(activeAccountTab(groups[1].cards, layout, 'anthropic', 'zai'), 'anthropic');
  assert.equal(activeAccountTab(groups[1].cards, layout, 'anthropic'), 'anthropic');
  assert.equal(activeAccountTab(groups[1].cards, { ...layout, accountTab: { anthropic: 'anthropic@gone' } }, 'anthropic', 'zai'), 'anthropic');
  // ASSERT: a group of one always lands on its card, primary or not
  assert.equal(activeAccountTab(groups[0].cards, layout, 'zai', 'anthropic'), 'zai');

  // ACT: the tab labels — "Claude · work" loses its prefix, "anthropic@home" uses its
  // suffix, and the plain account reads the catalog's word
  // ASSERT
  assert.equal(accountLabel({ id: 'anthropic@work', title: 'Claude · work' }, 'Claude'), 'work');
  assert.equal(accountLabel({ id: 'anthropic@home', title: 'Claude' }, 'Claude'), 'home');
  assert.equal(accountLabel({ id: 'anthropic', title: 'Claude' }, 'Claude'), 'Default');
  assert.equal(accountLabel({ id: 'anthropic', title: 'Claude' }, 'Claude', 'pt-BR'), 'Padrão');

  // ACT: the multi-account subtitle joins the labels and the provider's total count
  // ASSERT
  const rowCards = [
    { id: 'anthropic', title: 'Claude', metrics: 2 },
    { id: 'anthropic@work', title: 'Claude · work', metrics: 3 },
  ];
  assert.equal(multiAccountSubtitle(rowCards, 5, 'Claude', 'en'), 'Default, work · 5 metrics');
  assert.equal(metricsCountText(1, 'en'), '1 metric');
  assert.equal(metricsCountText(5, 'en'), '5 metrics');
  assert.equal(metricsCountText(5, 'pt-BR'), '5 métricas');

  // ACT: the "+" decision — nothing when off or kindless, the kind's action when there
  // is one, a menu when there are several
  // ASSERT
  assert.equal(addAccountDecision({ enabled: false, addAccounts: ['code'] }), null);
  assert.equal(addAccountDecision({ enabled: true, addAccounts: [] }), null);
  assert.deepEqual(addAccountDecision({ enabled: true, addAccounts: ['codex'] }), { kind: 'direct', value: 'codex' });
  assert.deepEqual(addAccountDecision({ enabled: true, addAccounts: ['code', 'desktop'] }), { kind: 'menu', value: ['code', 'desktop'] });

  // ACT: dragging the Claude group to the top expands it to its accounts in their own
  // order; groups the drag order left out still keep their cards
  // ASSERT
  assert.deepEqual(expandGroupOrder(groups, ['anthropic', 'zai', 'my-llm']), ['anthropic', 'anthropic@work', 'zai', 'my-llm']);
  assert.deepEqual(expandGroupOrder(groups, ['zai']), ['zai', 'anthropic', 'anthropic@work', 'my-llm']);

  // ACT: the layout round-trip remembers the tab per provider
  const storage = memoryStorage();
  saveLayout(storage, { ...layout, accountTab: { anthropic: 'anthropic@work' } });
  const loaded = loadLayout(storage);
  assert.deepEqual(loaded.accountTab, { anthropic: 'anthropic@work' });
  // ASSERT: syncLayout keeps it, and a fresh layout starts without tabs
  assert.deepEqual(syncLayout(loaded, cards.map((card) => card.id)).accountTab, { anthropic: 'anthropic@work' });
  assert.deepEqual(normalizeLayout({}).accountTab, {});
}

// --- grouped metrics (Antigravity Session / Weekly) and duplicate labels -----

{
  // ARRANGE: two groups repeating the same metric names, plus a trailing text row
  const grouped = parseHostPayload({
    entries: [{
      id: 'antigravity',
      display_name: 'Antigravity',
      sections: [
        { type: 'spacer' },
        { type: 'text', label: 'Session', value: '' },
        { type: 'metric', label: 'Gemini', percent: 1, severity: 'low' },
        { type: 'metric', label: 'Third-party models', percent: 0, severity: 'low' },
        { type: 'text', label: 'Weekly', value: '' },
        { type: 'metric', label: 'Gemini', percent: 4, severity: 'low' },
        { type: 'metric', label: 'Third-party models', percent: 0, severity: 'low' },
        { type: 'text', label: 'Warning', value: 'credentials error: no local server found.' },
      ],
    }],
  });

  // ACT
  const card = projectCards(grouped, 0)[0];

  // ASSERT: headings vanish, metrics carry their group, keys stay unique
  assert.deepEqual(card.rows.map((r) => r.label), [
    'Gemini (Session)', 'Third-party models (Session)', 'Gemini (Weekly)', 'Third-party models (Weekly)',
  ]);
  // the Warning section is the card's warning, not a row
  assert.equal(card.rows.filter((r) => r.kind === 'text').length, 0);
  assert.equal(card.warning.title, "Antigravity isn't running");
  assert.equal(new Set(card.rows.map(rowKey)).size, card.rows.length);
  assert.equal(visibleRowsFor(card, { collapsed: false }).length, 4);
  assert.equal(metricCount(card), 4);
  assert.ok(card.rows.every((r) => r.modelPool === false), 'no row claims to be a model pool');

  // Saved layouts used the old pool name in stars and row visibility.
  const session = 'metric:Claude & GPT OSS (Session)';
  const weekly = 'metric:Claude & GPT OSS (Weekly)';
  const layout = normalizeLayout({
    stars: { antigravity: [session], 'antigravity@work': [weekly], other: [session] },
    rows: { antigravity: { always: [session], demand: [weekly], off: { [weekly]: true } } },
  });
  const strip = stripCommand(layout, [card]);
  assert.deepEqual(strip.stars.antigravity, [rowKey(card.rows[1])]);
  assert.deepEqual(strip.hidden_rows.antigravity, [rowKey(card.rows[3])]);
  assert.deepEqual(layout.rows.antigravity.always, [rowKey(card.rows[1])]);
  assert.deepEqual(layout.rows.antigravity.demand, [rowKey(card.rows[3])]);
  assert.deepEqual(layout.stars['antigravity@work'], [rowKey(card.rows[3])]);
  assert.deepEqual(layout.stars.other, [session]);

  // The updated frontend can still be paired with an older report producer.
  const legacyEntry = {
    ...grouped.entries[0],
    sections: grouped.entries[0].sections.map((section) => section.label === 'Third-party models'
      ? { ...section, label: 'Claude & GPT OSS' } : section),
  };
  const legacyCard = projectCards({ ...grouped, entries: [legacyEntry] }, 0)[0];
  assert.equal(legacyCard.rows[1].label, 'Claude & GPT OSS (Session)');
  assert.deepEqual(legacyCard.rows.map(rowKey), card.rows.map(rowKey));
  assert.ok(isStarred(layout.stars, legacyCard.id, rowKey(legacyCard.rows[1])));
  assert.deepEqual(stripCommand(layout, [legacyCard]).hidden_rows, strip.hidden_rows);

  // ASSERT: the report's `model_pool` reaches the row it marks, and only that one (#453)
  const pooled = parseHostPayload({
    entries: [{
      id: 'antigravity',
      display_name: 'Antigravity',
      sections: [
        { type: 'text', label: 'Weekly', value: '' },
        { type: 'metric', label: 'Gemini', percent: 39, severity: 'low' },
        { type: 'metric', label: 'Gemini 4 Argon', percent: 100, severity: 'critical', model_pool: true },
      ],
    }],
  });
  assert.deepEqual(
    projectCards(pooled, 0)[0].rows.map((r) => [r.label, r.modelPool]),
    [['Gemini (Weekly)', false], ['Gemini 4 Argon (Weekly)', true]],
  );

  // ASSERT: a vendor repeating a label outright still yields distinct rows
  const repeated = parseHostPayload({
    entries: [{ id: 'x', display_name: 'X', sections: [
      { type: 'metric', label: 'Quota', percent: 10, severity: 'low' },
      { type: 'metric', label: 'Quota', percent: 20, severity: 'low' },
    ] }],
  });
  const keys = projectCards(repeated, 0)[0].rows.map(rowKey);
  assert.deepEqual(keys, ['metric:Quota', 'metric:Quota #2']);
  assert.equal(visibleRowsFor(projectCards(repeated, 0)[0], { collapsed: false }).length, 2);
}

// --- metric-level groups (#213's report field): SuperGrok slices, Claude CLI sessions -----

{
  // ARRANGE: a Claude entry carrying the #255 session rows — grouped by the
  // report's own field, not a positional heading — plus one duplicate title.
  const claude = parseHostPayload({
    entries: [{ id: 'anthropic', display_name: 'Claude', sections: [
      { type: 'metric', label: 'Session (5h)', percent: 29, severity: 'low', value: '29%' },
      { type: 'spacer' },
      { type: 'metric', label: 'ship the release', percent: 90, severity: 'critical',
        value: '90%', group: 'Sessions' },
      { type: 'metric', label: 'ship the release', percent: 0, severity: 'low',
        value: 'compacted', group: 'Sessions' },
      { type: 'text', label: '', value: '… and 4 more sessions' },
    ] }],
  });

  // ASSERT: normalization keeps the field, and the rows group exactly as a
  // positional heading would have — "(Sessions)" label suffix, group-aware
  // keys, severity passthrough — with no heading row of its own. A repeated
  // session title dedupes on the key (#2), the label untouched.
  const normalized = claude.entries[0].sections.find((s) => s.group === 'Sessions');
  assert.ok(normalized, 'metric group survives normalization');
  const card = projectCards(claude, 0)[0];
  assert.deepEqual(card.rows.map((r) => [r.label, r.key]), [
    ['Session', 'metric:Session (5h)'],
    ['ship the release (Sessions)', 'metric:ship the release (Sessions)'],
    ['ship the release (Sessions)', 'metric:ship the release (Sessions) #2'],
    ['', 'text:'],
  ]);
  assert.equal(card.rows[3].value, '… and 4 more sessions');
  assert.equal(card.rows[1].severity, 'critical');
  assert.equal(card.rows[1].usedPercent, 90);
  assert.equal(card.rows[2].value, 'compacted');
  assert.equal(new Set(card.rows.map(rowKey)).size, card.rows.length);
  assert.equal(metricCount(card), 3);

  // ASSERT: the field wins over a positional heading still in effect, so a
  // producer cannot accidentally file a session under the previous group.
  const superimposed = parseHostPayload({
    entries: [{ id: 'supergrok', display_name: 'SuperGrok', sections: [
      { type: 'text', label: 'Breakdown', value: '' },
      { type: 'metric', label: 'Grok Build', percent: 94, severity: 'low', group: 'Breakdown' },
    ] }],
  });
  const grok = projectCards(superimposed, 0)[0];
  assert.deepEqual(grok.rows.map((r) => [r.label, r.key]), [
    ['Grok Build (Breakdown)', 'metric:Grok Build (Breakdown)'],
  ]);
  // A grouped row is marked, so the Native tab never headlines it over a quota window.
  assert.equal(grok.rows[0].grouped, true);
}

// --- vendor warnings become card.warning, and errors carry an action ------------

{
  // ARRANGE: cached data plus the Rust "Warning" row, and a Kimi-style warning label
  const warned = parseHostPayload({
    entries: [
      { id: 'antigravity', display_name: 'Antigravity', sections: [
        { type: 'metric', label: 'Gemini', percent: 4, severity: 'low' },
        { type: 'text', label: 'Warning', value: 'credentials error: Antigravity: no local server found. Quota is only served while Antigravity is running.' },
      ] },
      { id: 'kimi', display_name: 'Kimi', sections: [
        { type: 'metric', label: 'Weekly', percent: 10, severity: 'low' },
        { type: 'text', label: 'Kimi API schema drift', value: '' },
      ] },
    ],
  });

  // ACT
  const [agy, kimi] = projectCards(warned, 0);

  // ASSERT: no Warning row; the card carries a translated warning with the cleaned raw text
  assert.deepEqual(agy.rows.map((r) => r.label), ['Gemini']);
  assert.equal(agy.warning.title, "Antigravity isn't running");
  assert.equal(agy.warning.hint, 'Open the Antigravity app or an agy session, then Refresh.');
  assert.ok(!agy.warning.raw.startsWith('credentials error'));
  assert.ok(agy.warning.raw.includes('no local server found'));
  assert.deepEqual(kimi.rows.map((r) => r.label), ['Weekly']);
  assert.equal(kimi.warning.title, "Couldn't update");
  assert.equal(cards[0].warning, null);

  // ASSERT: actions by error class
  // A missing key opens the key dialog for that provider, and no provider on
  // opens Customize: both are fixed inside the popover, never in the TUI.
  assert.deepEqual(explainError('no API key', 'zai').action, { cmd: 'add-key', id: 'zai', label: 'Add key' });
  assert.deepEqual(explainError('no API key', 'zai@work').action, { cmd: 'add-key', id: 'zai', label: 'Add key' });
  assert.deepEqual(explainError('no API key', { id: 'openrouter' }).action, { cmd: 'add-key', id: 'openrouter', label: 'Add key' });
  assert.deepEqual(explainError('no API key').action, { cmd: 'customize', label: 'Customize' });
  assert.deepEqual(explainError('no vendors enabled').action, { cmd: 'customize', label: 'Customize' });
  assert.equal(explainError('no vendors enabled').hint, 'Turn one on in Customize.');
  // A local read failure shows its own diagnosis and offers Refresh.
  const ioFailure = explainError('io error: permission denied reading ~/.codex/sessions', 'openai');
  assert.deepEqual(ioFailure.action, { cmd: 'refresh', label: 'Refresh' });
  assert.match(ioFailure.hint, /permission denied/);
  assert.doesNotMatch(JSON.stringify([explainError('no API key', 'zai'), explainError('no vendors enabled'), ioFailure]), /TUI/);
  assert.deepEqual(explainError('HTTP 503: down', 'zai').action, { cmd: 'refresh', label: 'Refresh' });
  assert.deepEqual(explainError('network transport error: connection refused', 'openai').action, { cmd: 'refresh', label: 'Refresh' });
  assert.equal(explainError('HTTP 401: authentication rejected', 'openai').action, undefined);
  assert.equal(explainError('HTTP 429: rate limited; next attempt in 4m', 'zai').action, undefined);
  assert.equal(explainError('Antigravity must be running', 'antigravity').title, "Antigravity isn't running");
}

// --- 429 backoff hint --------------------------------------------------------

assert.equal(
  explainError('HTTP 429: rate limited; next attempt in 4m', 'zai').hint,
  'Retrying automatically in 4m.',
);
assert.equal(
  explainError('HTTP 429: rate limited; next attempt in 1h 2m', 'zai').hint,
  'Retrying automatically in 1h 2m.',
);
assert.equal(explainError('HTTP 429: Rate limited. Please try again later.', 'zai').hint, 'Try Refresh in a minute.');

// --- headlineLabel / headlineAlternate ----------------------------------------

assert.equal(headlineLabel({ kind: 'metric', leftPercent: 81, usedPercent: 19 }, 'left'), '81% left');
assert.equal(headlineLabel({ kind: 'metric', leftPercent: 81, usedPercent: 19 }, 'used'), '19% used');
assert.equal(headlineLabel({ kind: 'metric', leftPercent: 0, usedPercent: 100 }, 'left'), '0% left');
assert.equal(headlineLabel({ kind: 'metric', leftPercent: 0, usedPercent: 100 }, 'used'), '100% used');
assert.equal(headlineLabel({ kind: 'text', label: 'Balance', value: '$1' }, 'left'), '');
assert.equal(headlineAlternate({ kind: 'metric', leftPercent: 0, usedPercent: 100 }, 'left'), '100% used');
assert.equal(headlineAlternate({ kind: 'metric', leftPercent: 81, usedPercent: 19 }, 'used'), '81% left');
assert.equal(headlineAlternate(null, 'left'), '');

// A metric that names `value` as its headline draws the money figure, like the
// Omarchy bar; the percentage and the report's detail move to the hover text.
// `percent` keeps the used/left toggle, and an older report without the field
// is a percentage.
const tank = (headline) => projectCards(parseHostPayload({
  version: '1.21.0',
  entries: [{
    id: 'deepseek',
    display_name: 'DeepSeek',
    sections: [{
      type: 'metric',
      label: 'Balance',
      percent: 40,
      value: headline === 'value' ? '$12.00' : '40%',
      detail: headline === 'value' ? '40% of $20.00 used ($12.00 left)' : '$12.00 of $20.00 left (40% used)',
      severity: 'low',
      ...(headline ? { headline } : {}),
    }],
  }],
}), 0)[0].rows[0];
const amountRow = tank('value');
assert.equal(amountRow.headline, 'value');
assert.equal(headlineLabel(amountRow, 'left'), '$12.00');
assert.equal(headlineLabel(amountRow, 'used'), '$12.00');
assert.equal(headlineAlternate(amountRow, 'used'), '40% used · 40% of $20.00 used ($12.00 left)');
assert.equal(headlineAlternate(amountRow, 'left'), '60% left · 40% of $20.00 used ($12.00 left)');
const percentRow = tank('percent');
assert.equal(percentRow.headline, 'percent');
assert.equal(headlineLabel(percentRow, 'used'), '40% used');
assert.equal(headlineAlternate(percentRow, 'used'), '60% left');
assert.equal(tank(undefined).headline, 'percent');
assert.equal(headlineLabel(tank(undefined), 'left'), '60% left');
// A `value` headline with no value to draw falls back to the percentage
// rather than an empty button.
assert.equal(projectCards(parseHostPayload({
  version: '1.21.0',
  entries: [{ id: 'deepseek', sections: [{ type: 'metric', label: 'Balance', percent: 40, value: '', headline: 'value' }] }],
}), 0)[0].rows[0].headline, 'percent');

// --- condensedTextRowIndexes -------------------------------------------------

assert.deepEqual(
  condensedTextRowIndexes([{ kind: 'metric' }, { kind: 'text' }, { kind: 'text' }]),
  [2],
);
assert.deepEqual(
  condensedTextRowIndexes([{ kind: 'text' }, { kind: 'block' }, { kind: 'metric' }, { kind: 'text' }]),
  [1],
);
assert.deepEqual(condensedTextRowIndexes([{ kind: 'text' }]), []);
assert.deepEqual(condensedTextRowIndexes([{ kind: 'metric' }, { kind: 'metric' }]), []);
assert.deepEqual(condensedTextRowIndexes([]), []);
assert.deepEqual(condensedTextRowIndexes(null), []);
assert.deepEqual(condensedTextRowIndexes('nope'), []);

// --- providerIconId / initialsGlyph ------------------------------------------

assert.equal(providerIconId('anthropic@work'), 'anthropic');
assert.equal(providerIconId('supergrok'), 'grok');
assert.equal(providerIconId('SuperGrok@personal'), 'grok');
assert.equal(providerIconId('grokbot'), 'grokbot');
assert.equal(providerIconId(' OpenAI '), 'openai');
assert.equal(providerIconId(''), '');
assert.equal(providerIconId(undefined), '');

assert.equal(initialsGlyph('Claude'), 'CL');
assert.equal(initialsGlyph('  codex'), 'CO');
assert.equal(initialsGlyph('x'), 'X');
assert.equal(initialsGlyph(''), '?');
assert.equal(initialsGlyph('   '), '?');
assert.equal(initialsGlyph(undefined), '?');

// --- metricCount -------------------------------------------------------------

assert.equal(metricCount(cursorCard), 3);
assert.equal(metricCount(cards[0]), 1);
assert.equal(metricCount({ rows: [] }), 0);
assert.equal(metricCount({}), 0);
assert.equal(metricCount(null), 0);

// --- sendCommand merges extra fields -----------------------------------------

{
  // ARRANGE: capture what the host would receive
  const sent = [];
  globalThis.window = { ipc: { postMessage(msg) { sent.push(msg); } } };
  try {
    // ACT
    sendCommand('resize', { height: 512, theme: 'dark' });
    sendCommand('refresh');
    sendCommand('quit', ['not', 'an', 'object']);
    sendCommand('open', { cmd: 'hijack', tab: 'settings' });
    // ASSERT: cmd comes first, extras follow, non-objects are ignored, cmd can't be overridden
    assert.deepEqual(sent.map((msg) => JSON.parse(msg)), [
      { cmd: 'resize', height: 512, theme: 'dark' },
      { cmd: 'refresh' },
      { cmd: 'quit' },
      { cmd: 'open', tab: 'settings' },
    ]);
    assert.equal(sent[0], '{"cmd":"resize","height":512,"theme":"dark"}');
  } finally {
    delete globalThis.window;
  }
}

{
  // ARRANGE: no host bridge at all
  // ACT / ASSERT: sending is a no-op rather than a throw
  assert.doesNotThrow(() => sendCommand('refresh', { x: 1 }));
}

// --- resolvedTheme --------------------------------------------

assert.equal(resolvedTheme('dark'), 'dark');
assert.equal(resolvedTheme('light'), 'light');
{
  // ARRANGE: an OS that prefers dark
  globalThis.window = { matchMedia: () => ({ matches: true }) };
  try {
    // ACT / ASSERT
    assert.equal(resolvedTheme('system'), 'dark');
    assert.equal(resolvedTheme('bogus'), 'dark');
  } finally {
    delete globalThis.window;
  }
}
{
  // ARRANGE: an OS that prefers light
  globalThis.window = { matchMedia: () => ({ matches: false }) };
  try {
    assert.equal(resolvedTheme('system'), 'light');
  } finally {
    delete globalThis.window;
  }
}
// without a window, "system" resolves to light
assert.equal(resolvedTheme('system'), 'light');

// --- themeCommand ---------------------------------------------
// The macOS host pins the window's appearance to `theme`, and WKWebView reads
// prefers-color-scheme from that window. Once pinned, "system" resolved to the
// pin forever, so System must say so and let the host unpin.
{
  let received;
  globalThis.window = {
    matchMedia: () => ({ matches: true }),
    ipc: { postMessage: (json) => { received = JSON.parse(json); } },
  };
  try {
    assert.deepEqual(themeCommand('light'), { theme: 'light', system: false });
    assert.deepEqual(themeCommand('dark'), { theme: 'dark', system: false });
    assert.deepEqual(themeCommand('system'), { theme: 'dark', system: true });
    assert.deepEqual(themeCommand('bogus'), { theme: 'dark', system: true });
    sendCommand('resize', { ...themeCommand('system'), style: 'classic' });
    assert.deepEqual(received, { cmd: 'resize', theme: 'dark', system: true, style: 'classic' });
  } finally {
    delete globalThis.window;
  }
}

{
  const layout = emptyLayout();
  assert.equal(layout.stripStyle, 'bars');
  assert.deepEqual(layout.stars, {});
  const restored = normalizeLayout({
    stripStyle: 'text',
    stars: { anthropic: ['metric:Weekly', 'metric:Session', 'metric:Extra'] },
  });
  assert.equal(restored.stripStyle, 'bars');
  assert.deepEqual(restored.stars.anthropic, ['metric:Weekly', 'metric:Session']);
  assert.equal(MAX_STARS_PER_PROVIDER, 2);
}

{
  // 1.41.0 put Anthropic API's changing coverage date in persisted row keys.
  // Loading that layout migrates every variant to the stable spend row,
  // deduplicates it, and frees the second star slot.
  const restored = normalizeLayout({
    stars: {
      anthropic_api: [
        'metric:Month to date (through Oct 17)',
        'metric:Month to date (through Oct 18)',
      ],
      'anthropic_api@work': ['text:Completed daily buckets this month'],
    },
    rows: {
      anthropic_api: {
        always: ['metric:Month to date (through Oct 17)', 'metric:Spend (mo)'],
        demand: ['text:Completed daily buckets this month', 'text:Other'],
        off: {
          'metric:Month to date (through Oct 18)': true,
          'text:Completed daily buckets this month': true,
        },
      },
    },
  });
  assert.deepEqual(restored.stars.anthropic_api, ['metric:Spend (mo)']);
  assert.deepEqual(restored.stars['anthropic_api@work'], ['text:Spend (mo)']);
  assert.deepEqual(restored.rows.anthropic_api, {
    always: ['metric:Spend (mo)'],
    demand: ['text:Spend (mo)', 'text:Other'],
    off: { 'metric:Spend (mo)': true, 'text:Spend (mo)': true },
  });
  const added = toggleStar(restored.stars, 'anthropic_api', 'metric:Requests');
  assert.equal(added.error, '');
  assert.deepEqual(added.stars.anthropic_api, ['metric:Spend (mo)', 'metric:Requests']);
}

{
  const payload = parseHostPayload({
    entries: [{
      id: 'anthropic',
      display_name: 'Claude',
      sections: [
        { type: 'metric', label: 'Weekly', percent: 19 },
        { type: 'metric', label: 'Session', percent: 41 },
        { type: 'text', label: 'Extra', value: '$1' },
      ],
    }],
  });
  const cards = projectCards(payload, 0);
  const stars = defaultStars(cards);
  assert.deepEqual(stars.anthropic, ['metric:Weekly', 'metric:Session']);
  assert.equal(isStarred(stars, 'anthropic', 'metric:Weekly'), true);
  const added = toggleStar(stars, 'anthropic', 'metric:Weekly');
  assert.equal(isStarred(added.stars, 'anthropic', 'metric:Weekly'), false);
  assert.equal(added.error, '');
  const capped = toggleStar(stars, 'anthropic', 'text:Extra');
  assert.equal(capped.error, 'Up to 2 stars per provider');
  assert.deepEqual(capped.stars, stars);
  const seeded = seedStars(emptyLayout(), cards);
  assert.deepEqual(seeded.stars, stars);
  const kept = seedStars(seeded, cards);
  assert.equal(kept, seeded);
  assert.deepEqual(stripCommand(seeded, cards), {
    style: 'bars',
    stars,
    order: ['anthropic'],
    show_as: 'left',
    hidden_rows: {},
  });
  // The menu bar follows the Used/Left reading, so the strip message carries it.
  assert.equal(stripCommand({ ...seeded, showAs: 'used' }, cards).show_as, 'used');
  assert.equal(stripCommand({ ...seeded, showAs: 'sideways' }, cards).show_as, 'left');
}

// --- a star whose row the card no longer has does not hold a slot (#639) --

{
  // ARRANGE: first-launch stars on Session and Weekly, then a report without the
  // five-hour window, so Customize has no Session row to unstar it from
  const payload = parseHostPayload({
    entries: [{
      id: 'anthropic',
      display_name: 'Claude',
      sections: [
        { type: 'metric', label: 'Weekly (7d)', percent: 19 },
        { type: 'metric', label: 'Fable (7d)', percent: 7 },
        { type: 'text', label: 'Extra usage', value: '$1' },
      ],
    }],
  });
  const rowKeys = projectCards(payload, 0)[0].rows.map(rowKey);
  const stars = { anthropic: ['metric:Session (5h)', 'metric:Weekly (7d)'] };

  // ACT
  const added = toggleStar(stars, 'anthropic', 'metric:Fable (7d)', rowKeys);
  const capped = toggleStar(added.stars, 'anthropic', 'text:Extra usage', rowKeys);
  const roomy = toggleStar({ anthropic: ['metric:Session (5h)'] }, 'anthropic', 'metric:Weekly (7d)', rowKeys);

  // ASSERT: the new star takes the absent row's slot; two present stars still
  // cap; with room to spare the absent star stays for when its row returns
  assert.equal(added.error, '');
  assert.deepEqual(added.stars.anthropic, ['metric:Weekly (7d)', 'metric:Fable (7d)']);
  assert.equal(capped.error, 'Up to 2 stars per provider');
  assert.deepEqual(capped.stars, added.stars);
  assert.equal(roomy.error, '');
  assert.deepEqual(roomy.stars.anthropic, ['metric:Session (5h)', 'metric:Weekly (7d)']);
}

// --- stars for providers that arrive late, and stars taken off on purpose (#437) --

{
  // ARRANGE: Claude was starred on first launch; Antigravity was enabled later
  const payload = parseHostPayload({
    entries: [
      { id: 'anthropic', display_name: 'Claude', sections: [
        { type: 'metric', label: 'Session', percent: 41 },
        { type: 'metric', label: 'Weekly', percent: 19 },
      ] },
      { id: 'antigravity', display_name: 'Antigravity', sections: [
        { type: 'text', label: 'Session', value: '' },
        { type: 'metric', label: 'Gemini', percent: 0 },
        { type: 'text', label: 'Weekly', value: '' },
        { type: 'metric', label: 'Gemini', percent: 95 },
      ] },
    ],
  });
  const cards = projectCards(payload, 0);
  const remembered = { ...emptyLayout(), stars: { anthropic: ['metric:Weekly'] } };

  // ACT
  const seeded = seedStars(remembered, cards);

  // ASSERT: the newcomer gets its defaults and reaches the strip; the remembered
  // choice is untouched, and with nothing left to seed the same layout comes back
  assert.deepEqual(seeded.stars.anthropic, ['metric:Weekly']);
  assert.deepEqual(seeded.stars.antigravity, ['metric:Gemini (Session)', 'metric:Gemini (Weekly)']);
  assert.deepEqual(stripCommand(seeded, cards).stars.antigravity, ['metric:Gemini (Session)', 'metric:Gemini (Weekly)']);
  assert.equal(seedStars(seeded, cards), seeded);
}

{
  // ARRANGE: two starred providers
  const payload = parseHostPayload({
    entries: [
      { id: 'anthropic', display_name: 'Claude', sections: [{ type: 'metric', label: 'Weekly', percent: 19 }] },
      { id: 'openai', display_name: 'Codex', sections: [{ type: 'metric', label: 'Codex weekly', percent: 2 }] },
    ],
  });
  const cards = projectCards(payload, 0);
  const start = seedStars(emptyLayout(), cards);
  assert.deepEqual(start.stars.openai, ['metric:Codex weekly']);

  // ACT: the user unstars Codex's only metric
  const off = { ...start, stars: toggleStar(start.stars, 'openai', 'metric:Codex weekly').stars };

  // ASSERT: an explicit empty list that seeding, storage, sync and the strip respect
  assert.deepEqual(off.stars.openai, []);
  assert.equal(seedStars(off, cards), off);
  const restored = normalizeLayout(JSON.parse(JSON.stringify(off)));
  assert.deepEqual(restored.stars.openai, []);
  assert.equal(seedStars(restored, cards), restored);
  assert.deepEqual(syncLayout(restored, ['anthropic', 'openai']).stars.openai, []);
  assert.deepEqual(stripCommand(off, cards).stars, { anthropic: ['metric:Weekly'], openai: [] });
}

{
  // ARRANGE: a user with one or more visible providers unstars every metric (#831)
  const payload = parseHostPayload({
    entries: [
      { id: 'anthropic', display_name: 'Claude', sections: [{ type: 'metric', label: 'Weekly', percent: 19 }] },
      { id: 'openai', display_name: 'Codex', sections: [{ type: 'metric', label: 'Codex weekly', percent: 2 }] },
    ],
  });
  const cards = projectCards(payload, 0);
  const start = seedStars(emptyLayout(), cards);

  // ACT: remove the last star from every provider
  let stars = toggleStar(start.stars, 'openai', 'metric:Codex weekly').stars;
  stars = toggleStar(stars, 'anthropic', 'metric:Weekly').stars;
  const allOff = { ...start, stars };

  // ASSERT: stripCommand sends empty-list tombstones instead of {}, so the host
  // does not fall back to first-launch defaults; an unseeded layout still sends {}
  assert.deepEqual(stripCommand(allOff, cards).stars, { anthropic: [], openai: [] });
  assert.deepEqual(stripCommand(allOff, [cards[0]]).stars, { anthropic: [] });
  assert.deepEqual(stripCommand(emptyLayout(), cards).stars, {});
}

{
  // ARRANGE: Antigravity's entry id switches as agy statusline sessions come and go
  const entriesFor = (id) => [
    { id: 'anthropic', display_name: 'Claude', sections: [{ type: 'metric', label: 'Weekly', percent: 19 }] },
    { id, display_name: 'Antigravity', sections: [{ type: 'metric', label: 'Gemini', percent: 95 }] },
  ];
  const step = (layout, id) => {
    const payload = parseHostPayload({ entries: entriesFor(id) });
    return seedStars(absorbPayload(layout, payload.entries), projectCards(payload, 0));
  };

  // ACT: the plain id, then a per-account one, then the plain id again
  const first = step(emptyLayout(), 'antigravity');
  const perAccount = step(first, 'antigravity@abc123');
  const back = step(perAccount, 'antigravity');

  // ASSERT: whichever id the report uses is starred, so the strip never drops it
  assert.deepEqual(first.stars.antigravity, ['metric:Gemini']);
  assert.deepEqual(perAccount.stars['antigravity@abc123'], ['metric:Gemini']);
  assert.deepEqual(back.stars.antigravity, ['metric:Gemini']);
}

{
  // ARRANGE: the user's own place, stars, rows and flags for Antigravity's
  // per-account entry, among other providers (#452)
  const mine = {
    ...emptyLayout(),
    seeded: true,
    cardOrder: ['anthropic', 'supergrok', 'antigravity@abc123', 'zai'],
    collapsed: { 'antigravity@abc123': true },
    rows: { 'antigravity@abc123': { always: ['metric:Gemini (Weekly)'], demand: [], off: {} } },
    stars: {
      anthropic: ['metric:Session (5h)'],
      'antigravity@abc123': ['metric:Gemini (Session)', 'metric:Gemini (Weekly)'],
    },
  };

  // ACT: a reboot leaves no agy session, so the plain id comes back; then one starts
  const plain = syncLayout(mine, ['anthropic', 'supergrok', 'antigravity', 'zai']);
  const again = syncLayout(plain, ['anthropic', 'supergrok', 'antigravity@abc123', 'zai']);

  // ASSERT: the plain id takes the card's place and settings over, and hands them back
  assert.deepEqual(plain.cardOrder, ['anthropic', 'supergrok', 'antigravity', 'zai']);
  assert.deepEqual(plain.stars.antigravity, ['metric:Gemini (Session)', 'metric:Gemini (Weekly)']);
  assert.equal(plain.collapsed.antigravity, true);
  assert.deepEqual(plain.rows.antigravity, mine.rows['antigravity@abc123']);
  assert.equal(plain.stars['antigravity@abc123'], undefined, 'moved, not copied');
  assert.deepEqual(again.cardOrder, mine.cardOrder);
  assert.deepEqual(again.stars, mine.stars);
  assert.deepEqual(again.collapsed, mine.collapsed);
  assert.deepEqual(again.rows, mine.rows);
}

{
  // ARRANGE: a provider missing from one payload — switched off, or failing to list
  const mine = {
    ...emptyLayout(),
    cardOrder: ['openai', 'anthropic', 'zai'],
    stars: { openai: ['metric:Codex weekly'], zai: [] },
  };

  // ACT
  const without = syncLayout(mine, ['anthropic', 'openai']);
  const back = syncLayout(without, ['anthropic', 'openai', 'zai']);

  // ASSERT: its place, stars (even "off the menu bar") and flags wait for it
  assert.deepEqual(without.cardOrder, ['openai', 'anthropic', 'zai']);
  assert.deepEqual(back.cardOrder, ['openai', 'anthropic', 'zai']);
  assert.deepEqual(back.stars.zai, []);
}

{
  // ARRANGE: two accounts on screen at once, each with its own settings
  const mine = {
    ...emptyLayout(),
    cardOrder: ['antigravity@a', 'anthropic', 'antigravity@b'],
    stars: { 'antigravity@a': ['metric:Gemini (Session)'], 'antigravity@b': ['metric:Gemini (Weekly)'] },
  };

  // ACT: both present, then a third account appears beside them
  const both = syncLayout(mine, ['antigravity@a', 'anthropic', 'antigravity@b', 'antigravity@c']);

  // ASSERT: a present sibling is never taken over; the newcomer starts at the end
  assert.deepEqual(both.cardOrder, ['antigravity@a', 'anthropic', 'antigravity@b', 'antigravity@c']);
  assert.deepEqual(both.stars['antigravity@a'], ['metric:Gemini (Session)']);
  assert.deepEqual(both.stars['antigravity@b'], ['metric:Gemini (Weekly)']);
  assert.equal(both.stars['antigravity@c'], undefined);
}

{
  // ARRANGE: two saved accounts are both absent when the provider's plain id appears
  const mine = {
    ...emptyLayout(),
    cardOrder: ['antigravity@a', 'anthropic', 'antigravity@b'],
    stars: { 'antigravity@a': ['metric:Gemini (Session)'], 'antigravity@b': ['metric:Gemini (Weekly)'] },
  };

  // ACT
  const plain = syncLayout(mine, ['anthropic', 'antigravity']);

  // ASSERT: there is no safe account to inherit from, so neither account's
  // preferences are moved onto the provider-wide card.
  assert.deepEqual(plain.cardOrder, ['antigravity@a', 'anthropic', 'antigravity@b', 'antigravity']);
  assert.deepEqual(plain.stars, mine.stars);
  assert.equal(plain.stars.antigravity, undefined);
}

{
  const payload = parseHostPayload({
    entries: [
      { id: 'anthropic', display_name: 'Claude', sections: [{ type: 'metric', label: 'Weekly', percent: 10 }] },
      { id: 'openai', display_name: 'Codex', sections: [{ type: 'metric', label: 'Codex weekly', percent: 2 }] },
    ],
  });
  const cards = projectCards(payload, 0);
  const layout = {
    ...emptyLayout(),
    cardOrder: ['openai', 'anthropic'],
    stars: {
      anthropic: ['metric:Weekly'],
      openai: ['metric:Codex weekly'],
    },
  };
  assert.deepEqual(stripCommand(layout, cards).order, ['openai', 'anthropic']);
}

{
  // A metric switched off in Customize does not count toward the macOS name chip's
  // highest window: the strip message names it, under the key the host derives
  // (src/tray/strip.rs metric_key). A hidden text row is not a metric and stays out.
  const payload = parseHostPayload({
    entries: [{
      id: 'zai',
      display_name: 'Z.AI',
      sections: [
        { type: 'metric', label: 'Session (5h)', percent: 0 },
        { type: 'metric', label: 'Weekly', percent: 0 },
        { type: 'metric', label: 'MCP tools (monthly)', percent: 18 },
        { type: 'text', label: 'Plan', value: 'Pro' },
      ],
    }],
  });
  const cards = projectCards(payload, 0);
  const zai = cards[0];
  let prefs = setRowEnabled(prefsForCard(zai, emptyLayout()), 'metric:MCP tools (monthly)', false);
  prefs = setRowEnabled(prefs, 'text:Plan', false);
  const layout = { ...emptyLayout(), rows: { zai: prefs } };
  assert.deepEqual(hiddenMetricKeys(zai, layout), ['metric:MCP tools (monthly)']);
  assert.deepEqual(stripCommand(layout, cards).hidden_rows, { zai: ['metric:MCP tools (monthly)'] });
  // Switched back on, nothing is hidden.
  const shown = { ...layout, rows: { zai: setRowEnabled(prefs, 'metric:MCP tools (monthly)', true) } };
  assert.deepEqual(hiddenMetricKeys(zai, shown), []);
  assert.deepEqual(stripCommand(shown, cards).hidden_rows, {});
  // hideExtras switches non-metric rows off by default; it never hides a metric.
  assert.deepEqual(stripCommand({ ...emptyLayout(), hideExtras: true }, cards).hidden_rows, {});
}

{
  assert.equal(expirySeverity(1_000 + 8 * 24 * 3600 * 1000, 1_000), 'blue');
  assert.equal(expirySeverity(1_000 + 3 * 24 * 3600 * 1000, 1_000), 'yellow');
  assert.equal(expirySeverity(1_000 + 2 * 3600 * 1000, 1_000), 'red');
  assert.equal(expirySeverity(500, 1_000), 'red');
  // A host that sends `reset_credits` without the text block still gets the
  // row, and it starts On Demand like every non-metric row.
  const payload = parseHostPayload({
    entries: [{
      id: 'openai',
      display_name: 'Codex',
      reset_credits: { available: 2, credits: [{ expires_at: '2026-10-03T23:00:00Z' }] },
      sections: [
        { type: 'metric', label: 'Weekly', percent: 10, reset_at: '2026-10-01T00:00:00Z' },
      ],
    }],
  });
  const [card] = projectCards(payload, 0);
  assert.equal(card.resetCredits.available, 2);
  const resets = card.rows.find((row) => row.kind === 'resetCredits');
  assert.equal(resets.label, 'Rate Limit Resets');
  assert.equal(resets.available, 2);
  assert.equal(resets.credits.length, 1);
  assert.equal(card.rows.filter((row) => row.kind === 'resetCredits').length, 1);
  const prefs = defaultRowPrefs(card.rows);
  assert.ok(prefs.demand.indexOf('resetCredits:Rate Limit Resets') >= 0);
  assert.ok(prefs.always.indexOf('resetCredits:Rate Limit Resets') < 0);
}

{
  // A stated zero (Codex) is a row reading "0 available", not a missing one,
  // and its "Reset credits" text block becomes that row rather than a block.
  const payload = parseHostPayload({
    entries: [{
      id: 'openai',
      display_name: 'Codex',
      reset_credits: { available: 0, credits: [] },
      sections: [
        { type: 'metric', label: 'Weekly', percent: 10, reset_at: '2026-10-01T00:00:00Z' },
        { type: 'block', label: 'Reset credits', body: ['None available'] },
      ],
    }],
  });
  const [card] = projectCards(payload, 0);
  assert.equal(card.resetCredits.available, 0);
  const resets = card.rows.filter((row) => row.kind === 'resetCredits');
  assert.equal(resets.length, 1);
  assert.equal(resets[0].available, 0);
  assert.equal(resets[0].credits.length, 0);
  assert.ok(!card.rows.some((row) => row.kind !== 'resetCredits' && /reset credits/i.test(row.label || '')));
}

{
  // Only an explicit finite number means the provider stated a reset-credit
  // balance. Malformed or partial objects must not invent a zero balance.
  for (const resetCredits of [{}, { available: '0' }, { available: null }, { available: Infinity }]) {
    const payload = parseHostPayload({
      entries: [{ id: 'openai', display_name: 'Codex', reset_credits: resetCredits, sections: [] }],
    });
    assert.equal(payload.entries[0].resetCredits, null);
  }
  const payload = parseHostPayload({
    entries: [{ id: 'openai', display_name: 'Codex', reset_credits: { available: -2 }, sections: [] }],
  });
  assert.equal(payload.entries[0].resetCredits.available, 0);
}

{
  assert.equal(isHttpUrl('https://status.anthropic.com/'), true);
  assert.equal(isHttpUrl('javascript:alert(1)'), false);
  const claude = providerLinks('anthropic');
  assert.equal(claude.length, 2);
  assert.equal(claude[0].label, 'Status');
  assert.equal(claude[1].label, 'Dashboard');
  const codex = providerLinks('openai@work');
  assert.equal(codex[0].label, 'Status');
  assert.equal(codex[1].label, 'Dashboard');
  assert.equal(providerLinks('unknown-vendor').length, 0);
  const grok = providerLinks('supergrok');
  assert.equal(grok.length, 1);
  assert.equal(grok[0].label, 'Usage');
  assert.ok(grok[0].url.indexOf('https://grok.com/') === 0);
}

{
  assert.equal(prettyMetricLabel('anthropic', 'Session (5h)'), 'Session');
  assert.equal(prettyMetricLabel('anthropic', 'Weekly (7d)'), 'Weekly');
  assert.equal(prettyMetricLabel('anthropic', 'Fable (7d)'), 'Fable');
  assert.equal(prettyMetricLabel('openai', 'Codex weekly'), 'Weekly');
  assert.equal(prettyMetricLabel('openai', 'Codex 5h'), 'Session');
  assert.equal(prettyMetricLabel('cursor', 'Cursor Models'), 'Cursor Models');
  assert.equal(prettyMetricLabel('antigravity', 'Gemini', 'Session'), 'Gemini (Session)');
  const payload = parseHostPayload({
    entries: [{
      id: 'openai',
      display_name: 'Codex',
      sections: [
        { type: 'metric', label: 'Codex weekly', percent: 28 },
        { type: 'metric', label: 'Codex 5h', percent: 0 },
      ],
    }],
  });
  const [card] = projectCards(payload, 0);
  assert.equal(card.rows[0].label, 'Weekly');
  assert.equal(card.rows[0].key, 'metric:Codex weekly');
  assert.equal(card.rows[1].label, 'Session');
  assert.equal(card.rows[1].key, 'metric:Codex 5h');
}

// Account switch: only the macOS host reports switchable logins, keyed by
// vendor; each named card finds its own label and nothing else does.
{
  const payload = parseHostPayload(JSON.stringify({
    entries: [],
    accounts: {
      anthropic: { active: 'main', labels: ['main', 'work'], target: 'work', switching: false, error: 'no stored credential' },
      openai: { active: '', labels: ['main', 'work'], target: 'work', switching: true, error: '' },
      cursor: { active: 'x', labels: ['x'] },
      grok: 'not an object',
    },
  }));
  assert.deepEqual(Object.keys(payload.accounts).sort(), ['anthropic', 'openai']);

  const active = accountSwitchFor('anthropic@main', payload.accounts);
  assert.equal(active.active, true);
  assert.equal(active.error, '');

  const failed = accountSwitchFor('anthropic@work', payload.accounts);
  assert.equal(failed.active, false);
  assert.equal(failed.error, 'no stored credential');

  const running = accountSwitchFor('openai@work', payload.accounts);
  assert.equal(running.switching, true);
  assert.equal(running.busy, false);
  const waiting = accountSwitchFor('openai@main', payload.accounts);
  assert.equal(waiting.busy, true);
  assert.equal(waiting.switching, false);

  assert.equal(accountSwitchFor('anthropic', payload.accounts), null);
  assert.equal(accountSwitchFor('anthropic@unknown', payload.accounts), null);
  assert.equal(accountSwitchFor('cursor@x', payload.accounts), null);
  assert.equal(accountSwitchFor('openai@work', {}), null);
  assert.deepEqual(parseHostPayload(JSON.stringify({ entries: [] })).accounts, {});
}

// A Claude card the CLI does not know falls back to the Claude Desktop login
// of the same label, whose switch moves the app alone and asks twice; a label
// the CLI knows keeps the CLI switch.
{
  const payload = parseHostPayload(JSON.stringify({
    entries: [],
    accounts: {
      anthropic: { active: 'work', labels: ['work'] },
      'claude-desktop': { active: 'home', labels: ['home', 'work', 'club'], target: 'club', switching: true },
    },
  }));
  assert.equal(accountSwitchFor('anthropic@work', payload.accounts).vendor, 'anthropic');
  assert.equal(accountSwitchFor('anthropic@work', payload.accounts).desktop, false);
  const home = accountSwitchFor('anthropic@home', payload.accounts);
  assert.equal(home.vendor, 'claude-desktop');
  assert.equal(home.desktop, true);
  assert.equal(home.active, true);
  const club = accountSwitchFor('anthropic@club', payload.accounts);
  assert.equal(club.switching, true);
  assert.equal(accountSwitchFor('anthropic@other', payload.accounts), null);
  assert.equal(accountSwitchFor('openai@home', payload.accounts), null);
  assert.equal(accountSwitchFor('claude-desktop@home', payload.accounts), null);
}

// Every card that renders keeps its switch control: as many accounts as there
// are cards, and a label longer than a card id matched through the id's cut.
{
  const many = Array.from({ length: 63 }, (_, i) => `acct${i}`);
  const long = 'x'.repeat(200);
  const payload = parseHostPayload(JSON.stringify({
    entries: [{ id: `openai@${long}` }],
    accounts: {
      openai: { active: long, labels: [...many, long] },
      anthropic: { active: '', labels: [`${long}-a`, `${long}-b`] },
    },
  }));
  assert.equal(accountSwitchFor('openai@acct62', payload.accounts).label, 'acct62');
  const cardId = payload.entries[0].id;
  assert.notEqual(cardId, `openai@${long}`);
  const control = accountSwitchFor(cardId, payload.accounts);
  assert.equal(control.label, long);
  assert.equal(control.active, true);
  // Two labels that share the cut id are ambiguous, so neither card offers one.
  assert.equal(accountSwitchFor(cardId.replace('openai', 'anthropic'), payload.accounts), null);
}

// Early in a window there is no pace yet: the meter says "Estimating…". The wait
// is 1% of the window, capped at an hour so long windows do not sit for hours.
{
  const now = Date.parse('2026-09-23T15:00:00Z');
  const week = 604800;
  const at = (window, elapsedSecs, used = 1) => ({
    usedPercent: used,
    resetAt: new Date(now + (window - elapsedSecs) * 1000).toISOString(),
    window,
  });
  const young = at(week, 1800); // 30m into a week
  assert.equal(pace(young, now), null);
  assert.equal(paceWarmupMs(young, now), 1800_000);
  assert.equal(paceWarmupText(young, now), 'Estimating…');
  assert.equal(paceWarmupHint(young), 'The pace shows after the first 1h of each window.');
  // A week or a month waits an hour, not 1h 41m or 7h 12m.
  assert.notEqual(pace(at(week, 3600), now), null);
  assert.notEqual(pace(at(2592000, 3600), now), null);
  // A 5h session keeps its 3 minutes.
  assert.equal(pace(at(18000, 170), now), null);
  assert.equal(paceWarmupHint(at(18000, 170)), 'The pace shows after the first 3m of each window.');
  // Nothing spent, already spent, no window, or already projecting: no warm-up note.
  assert.equal(paceWarmupText({ ...young, usedPercent: 0 }, now), '');
  assert.equal(paceWarmupMs({ ...young, usedPercent: 100 }, now), 0);
  assert.equal(paceWarmupText({ ...young, usedPercent: 100 }, now), '');
  assert.equal(paceWarmupText({ ...young, window: 0 }, now), '');
  assert.equal(paceWarmupText(at(week, 7200), now), '');
}

// Star keys are a contract with the tray host (src/tray/strip.rs metric_key),
// which reads the same fixture: a rule changed here alone fails its test there.
{
  const fixture = JSON.parse(readFileSync(new URL('../../tests/fixtures/strip_metric_keys.json', import.meta.url), 'utf8'));
  assert.ok(fixture.cases.length > 0);
  for (const c of fixture.cases) {
    assert.equal(metricRowKey(c.id, c.label, c.group || ''), c.key, JSON.stringify(c));
  }
}

// --- options menu labels / native menu action --------------------------------

{
  // The native tray menu reuses the popover's Options labels in the popover's
  // current language; the host publishes them via the `menu-labels` command.
  assert.deepEqual(optionsMenuLabels('en'), {
    customize: 'Customize',
    settings: 'Settings',
    refresh: 'Refresh',
    detect: 'Detect Providers',
    openTui: 'Open TUI',
    startAtLogin: 'Start at Login',
    checkForUpdates: 'Check for Updates…',
    about: 'About',
    quit: 'Quit',
  });
  assert.deepEqual(optionsMenuLabels('pt-BR'), {
    customize: 'Personalizar',
    settings: 'Configurações',
    refresh: 'Atualizar',
    detect: 'Detectar provedores',
    openTui: 'Abrir TUI',
    startAtLogin: 'Iniciar ao entrar',
    checkForUpdates: 'Verificar atualizações…',
    about: 'Sobre',
    quit: 'Sair',
  });
  assert.deepEqual(optionsMenuLabels('ko'), {
    customize: '사용자화',
    settings: '설정',
    refresh: '새로 고침',
    detect: '제공자 감지',
    openTui: 'TUI 열기',
    startAtLogin: '로그인 시 시작',
    checkForUpdates: '업데이트 확인…',
    about: '정보',
    quit: '종료',
  });
  assert.deepEqual(optionsMenuLabels('es'), {
    customize: 'Personalizar',
    settings: 'Ajustes',
    refresh: 'Actualizar',
    detect: 'Detectar proveedores',
    openTui: 'Abrir TUI',
    startAtLogin: 'Abrir al iniciar sesión',
    checkForUpdates: 'Buscar actualizaciones…',
    about: 'Acerca de',
    quit: 'Salir',
  });
  // Unknown locales resolve to English, like the `lang` helper.
  assert.deepEqual(optionsMenuLabels('de'), optionsMenuLabels('en'));

  // menuAction whitelists the four native-menu actions; anything else — a
  // case/spacing variant, a non-string, the empty string — is ignored ("").
  assert.equal(menuAction('customize'), 'customize');
  assert.equal(menuAction('settings'), 'settings');
  assert.equal(menuAction('about'), 'about');
  assert.equal(menuAction('check-updates'), 'check-updates');
  assert.equal(menuAction('refresh'), '');
  assert.equal(menuAction('Settings'), '');
  assert.equal(menuAction(' about'), '');
  assert.equal(menuAction(''), '');
  assert.equal(menuAction(undefined), '');
  assert.equal(menuAction(42), '');
}

console.log('ok');

// Manual preparation belongs only to inactive Desktop cards. Fresh server
// windows suppress repeated messages even while tiny usage rounds to 0%.
{
  const now = Date.parse('2026-10-10T14:00:01Z');
  const card = { stale: false, errorTitle: '', rows: [
    { kind: 'metric', window: 18000, usedPercent: 0, resetAt: '' },
    { kind: 'metric', window: 604800, usedPercent: 20, resetAt: '' },
  ] };
  const account = { vendor: 'claude-desktop', label: 'two', active: false, prepareEnabled: true, busy: false };
  assert.equal(desktopPreparation(card, { ...account, active: true }, now), null);
  assert.equal(desktopPreparation(card, { ...account, vendor: 'anthropic' }, now), null);
  assert.equal(desktopPreparation(card, { ...account, prepareEnabled: false }, now), null);
  assert.equal(desktopPreparation(card, account, now).label, 'Prepare');
  assert.equal(desktopPreparation(card, account, now).disabled, false);
  assert.equal(desktopPreparation(card, { ...account, busy: true }, now).disabled, true);
  assert.equal(desktopPreparation(card, { ...account, preparing: true }, now).label, 'Preparing…');
  const running = { ...card, rows: [{ ...card.rows[0], resetAt: '2026-10-10T19:00:00Z' }, card.rows[1]] };
  assert.equal(desktopPreparation(running, account, now).label, 'Ready');
  assert.equal(desktopPreparation(running, account, now).disabled, true);
  const exhausted = { ...running, rows: [{ ...running.rows[0], usedPercent: 100 }, card.rows[1]] };
  assert.equal(desktopPreparation(exhausted, { ...account, preparedReset: '2026-10-10T19:00:00Z' }, now).label, 'Prepare');
  assert.equal(desktopPreparation(exhausted, account, now).disabled, true);
  assert.equal(desktopPreparation({ ...card, stale: true }, account, now).disabled, true);
  assert.equal(desktopPreparation({ ...card, errorTitle: 'Offline' }, account, now).disabled, true);
  assert.equal(desktopPreparation({ ...card, rows: [card.rows[0], { ...card.rows[1], usedPercent: 100 }] }, account, now).disabled, true);
  assert.equal(desktopPreparation(card, { ...account, prepareError: 'Proxy unavailable' }, now).hint, 'Proxy unavailable');
  const payload = parseHostPayload({ accounts: { 'claude-desktop': {
    active: 'one', labels: ['one', 'two'], prepare_enabled: true, prepare_target: 'two', preparing: true,
  } } });
  assert.equal(accountSwitchFor('anthropic@two', payload.accounts).preparing, true);
  assert.equal(accountSwitchFor('anthropic@one', payload.accounts).busy, true);
  assert.equal(accountSwitchFor('anthropic@one', payload.accounts).active, true);
}

// --- provider catalog (Settings → Providers) ---------------------------------
{
  const payload = parseHostPayload(JSON.stringify({
    entries: [{ id: 'custom:mine', brand: 'opencode-go', display_name: 'Mine', sections: [] }],
    providers_error: 'Could not write',
    providers: [
      { id: 'cursor', name: 'Cursor', enabled: false, configured: true, env: '', sign_in: 'Sign in to the Cursor app, then Refresh.', action: 'app', add_accounts: ['codex', 'bogus'] },
      { id: 'zai', name: 'Z.AI', enabled: true, configured: false, env: 'ZAI_API_KEY', sign_in: 'Add an API key', action: 'settings' },
      { id: 'kiro', name: 'Kiro', enabled: true, configured: true, action: 'rm -rf' },
      { id: '', name: 'nameless' },
      'junk',
    ],
  }));
  assert.deepEqual(payload.providers.map((p) => p.id), ['cursor', 'zai', 'kiro']);
  assert.equal(payload.providers[2].action, '', 'unknown actions are dropped');
  assert.deepEqual(payload.providers[0].addAccounts, ['codex']);
  assert.deepEqual(payload.providers[1].addAccounts, []);
  assert.equal(payload.providersError, 'Could not write');
  assert.deepEqual(payload.providers.map(providerState), ['off-ready', 'needs', 'ready']);
  assert.equal(providerState({ enabled: false, configured: false }), 'off');
  assert.deepEqual(parseHostPayload('{}').providers, []);
  // A custom provider that declares a brand draws that brand's mark.
  assert.equal(projectCards(payload, 0, 'en')[0].icon, 'opencode-go');
  // A black-or-white brand sends no color; the mark keeps the label tint.
  assert.equal(projectCards(payload, 0, 'en')[0].brandColor, '');
}

// --- brand colors ---------------------------------------------------------------
{
  // Only a complete hex reaches a style attribute; anything else tints nothing.
  assert.equal(hexColor('#D97757'), '#d97757');
  for (const bad of ['red', '#fff', '#d97757ff', 'url(x)', 'var(--red)', ' #d97757', 7, null, undefined]) {
    assert.equal(hexColor(bad), '', String(bad));
  }
  const payload = parseHostPayload(JSON.stringify({ entries: [
    { id: 'anthropic', brand: 'anthropic', brand_color: '#d97757', display_name: 'Claude', sections: [] },
    { id: 'openai', brand: 'openai', brand_color: 'expression(alert(1))', display_name: 'Codex', sections: [] },
  ] }));
  const cards = projectCards(payload, 0, 'en');
  assert.equal(cards[0].brandColor, '#d97757');
  assert.equal(cards[1].brandColor, '');
}

// --- capped text rows become meters --------------------------------------------
{
  const payload = parseHostPayload(JSON.stringify({ entries: [{ id: 'cursor', sections: [
    { type: 'text', label: 'On-Demand', value: '$12.00 / $10.00', used_cents: 1200, limit_cents: 1000, percent: 120, severity: 'critical' },
    { type: 'text', label: 'Plan', value: 'Pro' },
  ] }] }));
  const [meter, plain] = payload.entries[0].sections;
  assert.equal(meter.type, 'metric');
  assert.equal(meter.percent, 100);
  assert.equal(meter.headline, 'value');
  assert.equal(meter.value, '$12.00 / $10.00');
  assert.equal(meter.severity, 'critical');
  assert.equal(plain.type, 'text');
}

// --- stale cards know how old their payload is -------------------------------------
{
  const payload = parseHostPayload(JSON.stringify({ entries: [{ id: 'zai', stale: true, fetched_at: '2026-10-16T12:00:00Z', sections: [] }, { id: 'kiro', fetched_at: null, sections: [] }] }));
  const [stale, fresh] = projectCards(payload, 0, 'en');
  assert.equal(stale.fetchedAt, Date.parse('2026-10-16T12:00:00Z'));
  assert.equal(fresh.fetchedAt, 0);
}

// --- card image export (copy one provider's card as a PNG) --------------------------
{
  // A 320 px card becomes a 960 px PNG: the fixed scale is part of the contract.
  assert.equal(CARD_IMAGE_SCALE, 3);

  // The SVG document: the SVG namespace on the root with the CSS-px dimensions, an
  // opaque rounded background (the export's surface color, the card's radius), and the
  // card HTML inside a foreignObject wrapped in the XHTML namespace — without it the
  // data-URL SVG's XML re-parse drops the HTML semantics and the card renders blank.
  // The card sits inset by the padding, so its edges never touch the image's.
  const svg = buildCardSvg({ html: '<section data-card-id="anthropic"></section>', height: 180, padding: 12, radius: 10, surface: '#ffffff', width: 320 });
  assert.match(svg, /^<svg xmlns="http:\/\/www\.w3\.org\/2000\/svg" width="344" height="204">/);
  assert.match(svg, /<rect x="0" y="0" width="344" height="204" rx="10" fill="#ffffff"\/>/);
  assert.ok(svg.includes('<foreignObject x="12" y="12" width="320" height="180">'));
  assert.ok(svg.includes('xmlns="http://www.w3.org/1999/xhtml"'));
  assert.ok(svg.includes('<section data-card-id="anthropic"></section>'));
}

{
  // Nested <svg> icons are re-namespaced for the XML re-parse (they would inherit the
  // XHTML namespace and vanish); an icon that already declares the SVG namespace keeps
  // its single declaration.
  const html = '<div><svg viewBox="0 0 24 24"></svg><svg xmlns="http://www.w3.org/2000/svg" width="10"></svg><svg width="12" aria-hidden="true"></svg></div>';
  const out = namespacedCardHtml(html);
  assert.match(out, /<svg xmlns="http:\/\/www\.w3\.org\/2000\/svg" viewBox="0 0 24 24">/);
  assert.match(out, /<svg xmlns="http:\/\/www\.w3\.org\/2000\/svg" width="12" aria-hidden="true">/);
  assert.ok(!out.includes('xmlns="http://www.w3.org/2000/svg" xmlns='));
  assert.equal((out.match(/<svg/g) || []).length, 3);
}

{
  // Only the PNG data-URL prefix comes off, and only off a PNG data URL.
  assert.equal(stripPngDataUrlPrefix(`${PNG_DATA_URL_PREFIX}iVBORw0KGgo`), 'iVBORw0KGgo');
  assert.throws(() => stripPngDataUrlPrefix('data:image/jpeg;base64,zzz'));
  assert.throws(() => stripPngDataUrlPrefix('iVBORw0KGgo'));
}

{
  // F1: the clone is XML-serialized into the SVG, never outerHTML'd. The HTML serializer
  // writes U+00A0 as &nbsp; — an entity that does not exist in an XML document — and the
  // SVG data URL then fails to load (a card whose name carries a non-breaking space could
  // not be copied). The serializer is the injectable seam, so the pure pipeline
  // (serializeCardHtml -> namespacedCardHtml -> buildCardSvg) runs here with
  // XMLSerializer's documented output for a text with an nbsp, & and <.
  const content = 'Alice\u00a0Example & Co <tag>';
  const xmlSerialized = `<section xmlns="http://www.w3.org/1999/xhtml"><div class="card-surface">${content.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replace(/\u00a0/g, '&#160;')}</div></section>`;
  const html = serializeCardHtml({ fake: 'clone' }, { serialize: () => xmlSerialized });
  const svg = buildCardSvg({ html: namespacedCardHtml(html), height: 120, padding: 12, radius: 10, surface: '#ffffff', width: 320 });
  assert.equal(svg.includes('&nbsp;'), false, 'no HTML-only &nbsp; entity may reach the SVG');
  assert.ok(svg.includes('&#160;') || svg.includes('\u00a0'), 'the nbsp survives as a numeric reference or the literal character');
  assert.ok(svg.includes('&amp;') && svg.includes('&lt;'), 'the & and < stay XML-escaped');
}

{
  // F2: the card id is never interpolated into a selector. A macOS account label may
  // carry a double quote, and anthropic@work"demo would make [data-card-id="..."] an
  // invalid selector that throws before the copy starts; the attribute value is compared
  // directly instead.
  const id = 'anthropic@work"demo';
  const make = (value) => ({ getAttribute: (name) => (name === 'data-card-id' ? value : null) });
  const first = make('anthropic');
  const quoted = make(id);
  const root = { querySelectorAll: () => [first, quoted, make('openai')] };
  assert.equal(findCardElement(root, id), quoted, 'the quoted id is found by attribute comparison');
  assert.equal(findCardElement(root, 'anthropic'), first);
  assert.equal(findCardElement(root, 'not-there'), null);
  assert.equal(findCardElement(null, 'anthropic'), null, 'no shell yet: nothing to find, no throw');
}

{
  // Contract v2: the pending copies are keyed by the id sent with each command — no
  // queue, no order dependency. Each id settles exactly once (its own answer, the
  // timeout, or a pre-send failure) and leaves the pending set, so an answer for an
  // unknown, expired or null id is ignored.
  const makeRegistry = () => {
    const timers = new Map();
    let seq = 0;
    const registry = createCopyRegistry({
      setTimer: (task, ms) => {
        const id = ++seq;
        timers.set(id, { task, ms });
        return id;
      },
      clearTimer: (id) => timers.delete(id),
    });
    const expire = () => {
      for (const [id, t] of [...timers])
        if (t.ms === 5000) {
          timers.delete(id);
          t.task();
        }
    };
    return { registry, expire };
  };

  assert.equal(IMAGE_COPIED_TIMEOUT_MS, 5000, 'the timeout the registry defaults to is 5 s');

  // Ids: the per-instance counter only grows, and copy-<n> matches the contract's shape
  // ^[A-Za-z0-9_-]{1,64}$.
  {
    const { registry } = makeRegistry();
    const first = registry.begin(() => {});
    const second = registry.begin(() => {});
    assert.equal(first.id, 'copy-1');
    assert.equal(second.id, 'copy-2');
    assert.match(first.id, /^[A-Za-z0-9_-]{1,64}$/);
    assert.equal(registry.isBusy(), true);
    registry.answer(first.id, true);
    assert.equal(registry.isBusy(), true, 'the second copy still holds the lock');
    second.settle(false);
    assert.equal(registry.isBusy(), false);
  }

  // R1: A's raster is slow, A expires, B is sent before A is. B's own answer settles B;
  // A's answer is ignored because A's id is no longer pending.
  {
    const { registry, expire } = makeRegistry();
    const notices = [];
    const a = registry.begin((ok) => notices.push(['a', ok]));
    expire(); // A times out before its dispatch
    assert.deepEqual(notices, [['a', false]]);
    const b = registry.begin((ok) => notices.push(['b', ok]));
    assert.equal(registry.isBusy(), true);
    registry.answer(b.id, false); // B's own answer (its IPC arrived before A's) settles B
    assert.deepEqual(notices, [['a', false], ['b', false]]);
    registry.answer(a.id, true); // A's late answer: the id expired, so it is ignored
    assert.equal(notices.length, 2, "A's answer after its timeout settled nothing");
    assert.equal(registry.isBusy(), false);
  }

  // R2: A's answer never arrives and A expires; B and C each receive their own true
  // answer and announce success — nothing is stuck a response behind.
  {
    const { registry, expire } = makeRegistry();
    const notices = [];
    registry.begin((ok) => notices.push(['a', ok]));
    expire(); // A never answered: the timeout settles A and removes the id
    for (const who of ['b', 'c']) {
      const handle = registry.begin((ok) => notices.push([who, ok]));
      registry.answer(handle.id, true);
    }
    assert.deepEqual(notices, [['a', false], ['b', true], ['c', true]]);
    assert.equal(registry.isBusy(), false);
  }

  // Pre-send failure after the timeout: settling removes the id (nothing stays
  // pending), and a later answer for it cannot settle it twice.
  {
    const { registry, expire } = makeRegistry();
    const notices = [];
    const a = registry.begin((ok) => notices.push(['a', ok]));
    expire();
    a.settle(false); // the raster fails after the timeout: idempotent no-op, nothing pending
    assert.equal(registry.isBusy(), false);
    registry.answer(a.id, true);
    assert.deepEqual(notices, [['a', false]], 'the expired id settled exactly once');
  }

  // Double click: one send while a copy is pending.
  {
    const { registry, expire } = makeRegistry();
    const started = [];
    const click = () => {
      if (registry.isBusy()) return;
      started.push(1);
      registry.begin(() => {});
    };
    click();
    click();
    assert.equal(started.length, 1, 'a second click while a copy is pending starts nothing');
    assert.equal(registry.isBusy(), true, 'the pending copy holds the lock');
    expire();
    assert.equal(registry.isBusy(), false);
  }

  // null, unknown and already-settled ids are ignored, without throwing.
  {
    const { registry, expire } = makeRegistry();
    const notices = [];
    registry.answer(null, true); // the host's null-id answer
    registry.answer('copy-9', true); // no such id was reserved in this instance
    const live = registry.begin((ok) => notices.push(ok));
    registry.answer(live.id, true);
    assert.deepEqual(notices, [true], 'only the live id settled');
    live.settle(true); // a second settle for the same id is a no-op
    assert.deepEqual(notices, [true]);
    expire();
  }
}

// --- the key dialog: key_check from the host -------------------------------------
{
  const ok = parseHostPayload(JSON.stringify({ key_check: { id: 'zai', seq: 7, state: 'ok', error: '' } }));
  assert.deepEqual(ok.keyCheck, { id: 'zai', seq: 7, state: 'ok', error: '' });
  // Absent, non-object, missing id, or an unknown state all mean "no fact",
  // never a guessed one.
  assert.equal(parseHostPayload('{}').keyCheck, null);
  assert.equal(parseHostPayload(JSON.stringify({ key_check: null })).keyCheck, null);
  assert.equal(parseHostPayload(JSON.stringify({ key_check: 'ok' })).keyCheck, null);
  assert.equal(parseHostPayload(JSON.stringify({ key_check: { id: 'zai', seq: 7, state: 'exploded' } })).keyCheck, null);
  assert.equal(parseHostPayload(JSON.stringify({ key_check: { seq: 7, state: 'ok' } })).keyCheck, null);
  assert.equal(parseHostPayload(JSON.stringify({ key_check: { id: 'zai', seq: 7.5, state: 'ok' } })).keyCheck, null);
  assert.equal(parseHostPayload(JSON.stringify({ key_check: { id: 'zai', seq: -1, state: 'ok' } })).keyCheck, null);
  // The error is untrusted text: it is cleaned with the same limit as providers_error.
  const dirty = parseHostPayload(JSON.stringify({ key_check: { id: 'zai', seq: 7, state: 'failed', error: 'bad\u001b[31m key' } }));
  assert.equal(dirty.keyCheck.state, 'failed');
  assert.equal(dirty.keyCheck.id, 'zai');
  assert.ok(!dirty.keyCheck.error.includes('\u001b'));
  assert.match(dirty.keyCheck.error, /bad/);
}

// --- the key dialog: keyDialogPhase -----------------------------------------------
{
  const now = 10_000_000;
  const sent = (ago) => now - ago;
  assert.equal(keyDialogPhase(null, null, 0, now), 'idle');
  // Nothing pending means idle, even when a verdict for another send is on screen.
  assert.equal(keyDialogPhase({ id: 'zai', seq: 1, state: 'ok', error: '' }, null, sent(1_000), now), 'idle');
  const inFlight = { id: 'zai', seq: 5, state: 'checking', error: '' };
  assert.equal(keyDialogPhase(inFlight, 5, sent(1_000), now), 'checking');
  assert.equal(keyDialogPhase({ id: 'zai', seq: 5, state: 'ok', error: '' }, 5, sent(1_000), now), 'ok');
  assert.equal(keyDialogPhase({ id: 'zai', seq: 5, state: 'failed', error: '' }, 5, sent(1_000), now), 'failed');
  // A verdict for another send is not this dialog's: earlier or later, it
  // counts as no answer and the spinner keeps running.
  assert.equal(keyDialogPhase({ id: 'zai', seq: 4, state: 'ok', error: '' }, 5, sent(1_000), now), 'checking');
  assert.equal(keyDialogPhase({ id: 'zai', seq: 6, state: 'failed', error: '' }, 5, sent(1_000), now), 'checking');
  // No answer at the limit, inclusive; still checking one millisecond before it.
  assert.equal(keyDialogPhase(inFlight, 5, sent(KEY_CHECK_NO_ANSWER_MS - 1), now), 'checking');
  assert.equal(keyDialogPhase(inFlight, 5, sent(KEY_CHECK_NO_ANSWER_MS), now), 'no-answer');
  assert.equal(keyDialogPhase(null, 5, sent(KEY_CHECK_NO_ANSWER_MS), now), 'no-answer');
  assert.equal(KEY_CHECK_NO_ANSWER_MS, 60_000);
}

// --- the catalog rows carry the credential's label and note -----------------------
{
  const payload = parseHostPayload(JSON.stringify({ providers: [
    { id: 'zai', name: 'Z.AI', enabled: true, configured: true, key_label: 'API key', key_note: 'From the Z.AI console.' },
    { id: 'anthropic', name: 'Anthropic', enabled: true, configured: true },
  ] }));
  assert.equal(payload.providers[0].keyLabel, 'API key');
  assert.equal(payload.providers[0].keyNote, 'From the Z.AI console.');
  // A row without the pair carries the pair as empty text, not undefined.
  assert.equal(payload.providers[1].keyLabel, '');
  assert.equal(payload.providers[1].keyNote, '');
}

// --- the key dialog: the line for a refused key ----------------------------------
{
  // A rejection names the key, never the error card's "sign-in expired".
  assert.equal(keyCheckError('HTTP 401: {"type":"error"}', 'Z.AI', 'en'), 'Z.AI rejected this key.');
  assert.equal(keyCheckError('HTTP 403 forbidden', 'Z.AI', 'pt-BR'), 'Z.AI recusou esta chave.');
  assert.equal(keyCheckError('authentication rejected', 'OpenRouter', 'en'), 'OpenRouter rejected this key.');
  // Anything else reads as the card does.
  const unreachable = keyCheckError('network transport error: connection refused', 'Z.AI', 'en');
  assert.equal(unreachable, friendlyError('network transport error: connection refused', null, 'en'));
  assert.doesNotMatch(unreachable, /rejected this key/);
  assert.equal(keyCheckError('', 'Z.AI', 'en'), '');
}

// --- the provider list rows carry the credential's label and note ----------------
{
  const providers = parseHostPayload(JSON.stringify({
    entries: [],
    providers: [
      { id: 'zai', name: 'Z.AI', kind: 'api_key', enabled: true, configured: false, env: 'ZAI_API_KEY', sign_in: 'Add an API key in Settings, then Refresh.', action: 'settings', add_accounts: [], key_label: 'API key', key_note: 'From the Z.AI console.' },
      { id: 'openai', name: 'Codex', kind: 'oauth', enabled: true, configured: true, env: '', sign_in: 'Run `codex login` in a terminal, then Refresh.', action: 'terminal', add_accounts: [] },
    ],
  })).providers;
  const { enabled } = providerListRows(providers, [], emptyLayout());
  const zai = enabled.find((row) => row.id === 'zai');
  assert.equal(zai.keyLabel, 'API key');
  assert.equal(zai.keyNote, 'From the Z.AI console.');
  const codex = enabled.find((row) => row.id === 'openai');
  assert.equal(codex.keyLabel, '');
  assert.equal(codex.keyNote, '');
}

// --- the sign-in sheet: sign_in from the host -------------------------------------
{
  const fact = { id: 'openai', seq: 7, state: 'waiting', code: 'ABCD-12345', expires_at: 1_700_000_000_000, reason: '', error: '' };
  assert.deepEqual(parseHostPayload(JSON.stringify({ sign_in: fact })).signIn, {
    id: 'openai', seq: 7, state: 'waiting', code: 'ABCD-12345', expiresAt: 1_700_000_000_000, reason: '', error: '',
  });
  // Absent, malformed, or an unknown state: no fact, never a guess.
  assert.equal(parseHostPayload('{}').signIn, null);
  assert.equal(parseHostPayload(JSON.stringify({ sign_in: 'waiting' })).signIn, null);
  assert.equal(parseHostPayload(JSON.stringify({ sign_in: { ...fact, state: 'exploded' } })).signIn, null);
  assert.equal(parseHostPayload(JSON.stringify({ sign_in: { ...fact, seq: 7.5 } })).signIn, null);
  assert.equal(parseHostPayload(JSON.stringify({ sign_in: { ...fact, id: '' } })).signIn, null);
  // The code is shown and typed elsewhere: anything but its shape is dropped,
  // and so is an unknown reason; the error is cleaned like every host text.
  const odd = parseHostPayload(JSON.stringify({ sign_in: { ...fact, code: '<img src=x>', reason: 'hacked', error: 'bad\u001b[31m', expires_at: -4 } })).signIn;
  assert.equal(odd.code, '');
  assert.equal(odd.reason, '');
  assert.equal(odd.expiresAt, 0);
  assert.ok(!odd.error.includes('\u001b'));
  assert.equal(parseHostPayload(JSON.stringify({ sign_in: { ...fact, state: 'unavailable', reason: 'device-off' } })).signIn.reason, 'device-off');
}

// --- the sign-in sheet: signInPhase and the countdown -----------------------------
{
  const now = 10_000_000;
  const sent = (ago) => now - ago;
  const fact = (state, extra = {}) => ({ id: 'openai', seq: 5, state, code: 'ABCD-1234', expiresAt: 0, reason: '', error: '', ...extra });
  assert.equal(signInPhase(null, null, 0, now), 'idle');
  // Until the host answers this start, the sheet is asking for a code.
  assert.equal(signInPhase(null, 5, sent(1_000), now), 'starting');
  assert.equal(signInPhase(fact('ok', { seq: 4 }), 5, sent(1_000), now), 'starting');
  assert.equal(signInPhase(null, 5, sent(SIGN_IN_NO_ANSWER_MS - 1), now), 'starting');
  assert.equal(signInPhase(null, 5, sent(SIGN_IN_NO_ANSWER_MS), now), 'no-answer');
  // The host's own fact answers, whatever its age.
  for (const state of ['starting', 'waiting', 'ok', 'expired', 'unavailable', 'failed']) {
    assert.equal(signInPhase(fact(state), 5, sent(SIGN_IN_NO_ANSWER_MS * 10), now), state);
  }
  // A code past its expiry on this clock reads as expired before the host gives up on it.
  assert.equal(signInPhase(fact('waiting', { expiresAt: now + 1 }), 5, sent(1_000), now), 'waiting');
  assert.equal(signInPhase(fact('waiting', { expiresAt: now }), 5, sent(1_000), now), 'expired');
  assert.equal(countdownText(now + (14 * 60 + 32) * 1000 + 999, now), '14:32');
  assert.equal(countdownText(now + 5_000, now), '0:05');
  assert.equal(countdownText(now - 5_000, now), '0:00');
}

// --- a device-code provider's card offers the sign-in sheet -----------------------
{
  const device = (configured) => ({ id: 'openai', account: 'ChatGPT', configured });
  // No login at all: "Not signed in", whatever the read failure said.
  const missing = explainError('io error: No such file or directory at ~/.codex/auth.json', 'openai', 'en', device(false));
  assert.equal(missing.title, 'Not signed in');
  assert.equal(missing.hint, 'Sign in with your ChatGPT account to track usage.');
  assert.deepEqual(missing.action, { cmd: 'sign-in', id: 'openai', label: 'Sign in' });
  // A login the provider refused: the same fix, under "Sign-in expired".
  const refused = explainError('HTTP 401: authentication rejected', 'openai', 'en', device(true));
  assert.equal(refused.title, 'Sign-in expired');
  assert.deepEqual(refused.action, { cmd: 'sign-in', id: 'openai', label: 'Sign in' });
  assert.equal(explainError('Kimi Code CLI token refresh failed (x). Run `kimi` and log in again.', 'kimi', 'en', { id: 'kimi', account: 'Kimi', configured: true }).action.cmd, 'sign-in');
  // Any other failure of a signed-in provider reads as before.
  assert.deepEqual(explainError('HTTP 503: down', 'openai', 'en', device(true)).action, { cmd: 'refresh', label: 'Refresh' });
  // Without a device flow, a refused login keeps the terminal hint and no button.
  assert.equal(explainError('HTTP 401: authentication rejected', 'openai', 'en', null).action, undefined);
  assert.equal(explainError('HTTP 401: authentication rejected', 'openai', 'pt-BR', device(false)).title, 'Não conectado');
}

// --- the catalog rows carry a device-code provider's sheet words ------------------
{
  const payload = parseHostPayload(JSON.stringify({ providers: [
    { id: 'openai', name: 'Codex', enabled: true, configured: false, action: 'device', sign_in_account: 'ChatGPT', sign_in_issuer: 'OpenAI' },
    { id: 'anthropic', name: 'Claude', enabled: true, configured: false, action: 'terminal' },
  ] }));
  assert.equal(payload.providers[0].action, 'device');
  assert.equal(payload.providers[0].signInAccount, 'ChatGPT');
  assert.equal(payload.providers[0].signInIssuer, 'OpenAI');
  assert.equal(payload.providers[1].signInAccount, '');
  const { enabled } = providerListRows(payload.providers, [], emptyLayout());
  const codex = enabled.find((row) => row.id === 'openai');
  assert.equal(codex.action, 'device');
  assert.equal(codex.signInAccount, 'ChatGPT');
  assert.equal(codex.signInIssuer, 'OpenAI');
}

// --- active provider incident normalization & card projection ---------------
{
  const payload = parseHostPayload(JSON.stringify({
    entries: [
      {
        id: 'anthropic',
        display_name: 'Claude',
        short_name: 'cld',
        status: 'ready',
        incident: {
          severity: 'major_outage',
          title: 'Claude API outage',
          url: 'https://status.claude.com/',
        },
        sections: [],
      },
      {
        id: 'openai',
        display_name: 'Codex',
        short_name: 'oai',
        status: 'ready',
        incident: {
          severity: 'something_new',
          title: 'Elevated latency',
          url: 'http://insecure.example/bad',
        },
        sections: [],
      },
    ],
  }));
  assert.deepEqual(payload.entries[0].incident, {
    severity: 'major_outage',
    title: 'Claude API outage',
    url: 'https://status.claude.com/',
  });
  assert.deepEqual(payload.entries[1].incident, {
    severity: 'degraded_performance',
    title: 'Elevated latency',
    url: '',
  });
  const cards = projectCards(payload, 0, 'en');
  assert.deepEqual(cards[0].incident, payload.entries[0].incident);
  assert.deepEqual(cards[1].incident, payload.entries[1].incident);
  assert.equal(incidentTone(null), '');
  assert.deepEqual(
    ['degraded_performance', 'partial_outage', 'major_outage', 'under_maintenance'].map((severity) => incidentTone({ severity })),
    ['text-incident-yellow', 'text-incident-orange', 'text-meter-red', 'text-meter-blue'],
  );
  // ASSERT: a name every object inherits is not a status: it reads as the mildest, like any unknown one.
  assert.equal(incidentTone({ severity: 'constructor' }), 'text-incident-yellow');
  const incidentOf = (incident) => parseHostPayload(JSON.stringify({
    entries: [{ id: 'anthropic', display_name: 'Claude', status: 'ready', incident, sections: [] }],
  })).entries[0].incident;
  assert.equal(incidentOf({ severity: 'constructor', title: 'x', url: '' }).severity, 'degraded_performance');
  // ASSERT: a link past the limit is dropped whole, never cut to a different address.
  const longLink = `https://stspg.io/${'a'.repeat(300)}`;
  assert.equal(incidentOf({ severity: 'major_outage', title: 'x', url: longLink }).url, '');
  assert.equal(incidentOf({ severity: 'major_outage', title: 'x', url: 'https://stspg.io/abc' }).url, 'https://stspg.io/abc');
}

// Grouped [[custom]] sources (`custom:<group>@<account>`) collapse into one
// provider category with account tabs and a clean header title (#592).
{
  const payload = parseHostPayload(JSON.stringify({
    entries: [
      { id: 'custom:gemini@personal', display_name: 'Gemini · personal', status: 'ready', sections: [] },
      { id: 'custom:gemini@work', display_name: 'Gemini · work', status: 'ready', sections: [] },
      { id: 'custom:solo', display_name: 'Solo', status: 'ready', sections: [] },
    ],
  }));
  const cards = projectCards(payload, 0, 'en');
  const groups = providerGroups(cards);
  assert.equal(groups.length, 2);
  assert.equal(groups[0].id, 'custom:gemini');
  assert.equal(groups[0].cards.length, 2);
  const header = groupDisplayName(groups[0], payload.providers);
  assert.equal(header, 'Gemini');
  assert.deepEqual(
    groups[0].cards.map((card) => accountLabel(card, header, 'en')),
    ['personal', 'work'],
  );
  assert.equal(groupDisplayName(groups[1], payload.providers), 'Solo');
}

// --- [tray] width and each style's own width ---------------------------------
{
  assert.equal(parseHostPayload({}).popoverWidth, null);
  assert.equal(parseHostPayload({ popover_width: 337 }).popoverWidth, 337);
  // A hand-edited 0 is a set width like any other: the host draws it at the lower limit, so
  // the control must not read it as "unset".
  assert.equal(parseHostPayload({ popover_width: 0 }).popoverWidth, 0);
  // Anything that is not a u16 is "unset", never a width to draw.
  for (const width of [65536, -1, 350.5, '350', true, {}, null]) {
    assert.equal(parseHostPayload({ popover_width: width }).popoverWidth, null);
  }
  // The host names both styles' own widths; without them the hosts' constants stand in.
  assert.deepEqual(parseHostPayload({}).popoverWidthDefaults, { classic: 300, native: 390 });
  assert.deepEqual(parseHostPayload({ os: 'macos' }).popoverWidthDefaults, { classic: 320, native: 390 });
  assert.deepEqual(parseHostPayload({ popover_width_defaults: [350, 440] }).popoverWidthDefaults, { classic: 350, native: 440 });
  assert.deepEqual(parseHostPayload({ popover_width_defaults: [0, 99999] }).popoverWidthDefaults, { classic: 300, native: 390 });
  assert.equal(parseHostPayload({}).popoverWidthError, '');
  assert.equal(parseHostPayload({ popover_width_error: 'Could not save' }).popoverWidthError, 'Could not save');
}
