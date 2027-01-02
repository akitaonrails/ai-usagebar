// Pure popover view-model. Node tests and the Vite UI both import this file.
// Keep it free of React/DOM/wry globals so the contract stays hermetic.
// The JSDoc below only types the exports for the TypeScript side (allowJs);
// it is inert at runtime.

import { m } from "./paraglide/messages.js";

/** @typedef {import("./lib/types").Card} Card */
/** @typedef {import("./lib/types").Layout} Layout */
/** @typedef {import("./lib/types").Payload & {desktop: string, omarchy: ReturnType<typeof normalizeOmarchy>}} Payload */
/** @typedef {import("./lib/types").Row} Row */
/** @typedef {import("./lib/types").RowPrefs} RowPrefs */
/** @typedef {import("./lib/types").ExplainedError} ExplainedError */
/** @typedef {import("./lib/types").Pace} Pace */
/** @typedef {import("./lib/types").ResetItem} ResetItem */
/** @typedef {import("./lib/types").UpdateInfo} UpdateInfo */
/** @typedef {import("./lib/types").UpdateMode} UpdateMode */
/** @typedef {import("./lib/types").TimeFormat} TimeFormat */

export const LAYOUT_KEY = "aiub.tray.layout.v1";
const COLLAPSED_METRIC_CAP = 2;
const lang = (locale) => locale === "pt-BR" || locale === "ko" || locale === "es" ? locale : "en";
/** At most two starred metrics per provider, matching OpenUsage. */
export const MAX_STARS_PER_PROVIDER = 2;

/** @returns {Payload} */
export function parseHostPayload(raw) {
  if (raw && typeof raw === "object" && !Array.isArray(raw)) return normalizePayload(raw);
  try {
    return normalizePayload(JSON.parse(String(raw || "")));
  } catch {
    return emptyPayload("The usage report did not contain valid JSON.");
  }
}

/** @returns {Payload} */
export function emptyPayload(hostError) {
  return {
    version: "",
    generatedAt: 0,
    nextRefreshAt: 0,
    startupEnabled: false,
    hostError: hostError || "",
    menuBarLook: "chart",
    menuBarShortName: true,
    notificationsEnabled: true,
    notificationsThreshold: 97,
    os: "",
    desktop: "",
    omarchy: null,
    primary: "",
    entries: [],
    refreshMinutes: 5,
    popoverWidth: null,
    popoverWidthDefaults: { classic: 300, native: 390 },
    popoverWidthError: "",
    shortcut: "",
    shortcutError: "",
    updates: "notify",
    update: null,
    updateCheckedAt: 0,
    repository: "",
    accounts: {},
    providers: [],
    providersError: "",
    accent: null,
    keyCheck: null,
    signIn: null,
  };
}

// `[tray] width` as the host read it: any u16, or null for the style's own width. It can
// sit outside the active style's limits (a hand-edited file, 0 included, or a style change);
// the control clamps it for display the way the host clamps it for the window.
function normalizePopoverWidth(value) {
  return Number.isInteger(value) && value >= 0 && value <= 65535 ? value : null;
}

// Each style's own width on this host, sent as [classic, native]. The fallbacks are the
// hosts' constants, for a payload that carries none (the empty one before the first report).
// 21845 is the widest whose upper limit, three times it, still fits the u16 the host stores.
function normalizePopoverWidthDefaults(value, os) {
  const own = (width, fallback) => (Number.isInteger(width) && width > 0 && width <= 21845 ? width : fallback);
  return {
    classic: own(value?.[0], os === "macos" ? 320 : 300),
    native: own(value?.[1], 390),
  };
}

function clean(value, max) {
  let text = value === undefined || value === null ? "" : String(value);
  text = text.replace(/[\t\r]/g, " ")
    .replace(/[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f-\u009f]/g, "")
    .replace(/[\u200e\u200f\u202a-\u202e\u2066-\u2069]/g, "");
  const limit = Number(max) || 2048;
  if (text.length <= limit) return text;
  return text.slice(0, limit - 1) + "…";
}

// How many report entries are rendered, and how long a card id may be. The
// account switch metadata is bounded by the same two numbers, so every card
// that renders can still find its switch control.
const MAX_ENTRIES = 64;
const MAX_ENTRY_ID = 180;

/** @returns {Payload} */
function normalizePayload(parsed) {
  const entriesIn = Array.isArray(parsed.entries) ? parsed.entries : [];
  const entries = [];
  for (let i = 0; i < entriesIn.length && i < MAX_ENTRIES; i++) {
    const entry = normalizeEntry(entriesIn[i]);
    if (entry) entries.push(entry);
  }
  return {
    version: clean(parsed.version, 32),
    generatedAt: Number(parsed.generated_at) || 0,
    nextRefreshAt: Number(parsed.next_refresh_at) || 0,
    startupEnabled: parsed.startup_enabled === true,
    hostError: clean(parsed.host_error, 1200),
    menuBarLook: normalizeMenuBarLook(parsed.menu_bar_look),
    menuBarShortName: parsed.menu_bar_short_name !== false,
    notificationsEnabled: parsed.notifications_enabled !== false,
    notificationsThreshold: Number.isInteger(parsed.notifications_threshold) && parsed.notifications_threshold >= 1 && parsed.notifications_threshold <= 100 ? parsed.notifications_threshold : 97,
    os: normalizeOs(parsed.os),
    desktop: normalizeDesktop(parsed.desktop),
    omarchy: normalizeOmarchy(parsed.omarchy),
    primary: clean(parsed.primary, 180),
    entries,
    refreshMinutes: normalizeRefreshMinutes(parsed.refresh_minutes),
    popoverWidth: normalizePopoverWidth(parsed.popover_width),
    popoverWidthDefaults: normalizePopoverWidthDefaults(parsed.popover_width_defaults, normalizeOs(parsed.os)),
    popoverWidthError: clean(parsed.popover_width_error, 300),
    shortcut: clean(parsed.shortcut, 64),
    shortcutError: clean(parsed.shortcut_error, 300),
    updates: normalizeUpdateMode(parsed.updates),
    update: normalizeUpdate(parsed.update),
    updateCheckedAt: finiteNumber(parsed.update_checked_at),
    repository: githubPage(parsed.repository),
    accounts: normalizeAccounts(parsed.accounts),
    providers: normalizeProviders(parsed.providers),
    providersError: clean(parsed.providers_error, 300),
    accent: normalizeAccent(parsed.accent),
    keyCheck: normalizeKeyCheck(parsed.key_check),
    signIn: normalizeSignIn(parsed.sign_in),
  };
}

// Both colors must be complete CSS hex values before either reaches styles.
function normalizeAccent(value) {
  if (!isPlainObject(value)) return null;
  const color = /^#[0-9a-f]{6}$/i;
  if (!color.test(value.light) || !color.test(value.dark)) return null;
  return { light: value.light.toLowerCase(), dark: value.dark.toLowerCase() };
}

/** A complete `#rrggbb`, lowercased, or "" — never a CSS keyword or expression. */
export function hexColor(value) {
  return typeof value === "string" && /^#[0-9a-f]{6}$/i.test(value) ? value.toLowerCase() : "";
}

const OMARCHY_COLORS = [
  "background", "dark_background", "darker_background", "lighter_background",
  "foreground", "dark_foreground", "light_foreground", "bright_foreground",
  "accent", "muted", "selection", "red", "yellow", "orange", "green", "blue", "cyan", "magenta",
];

function normalizeDesktop(value) {
  return value === "omarchy" ? value : "";
}

function isPlainRecord(value) {
  if (!isPlainObject(value)) return false;
  const prototype = Object.getPrototypeOf(value);
  return prototype === Object.prototype || prototype === null;
}

/** @returns {{mode: "dark" | "light", rounding: number, colors: Record<string, string>} | null} */
function normalizeOmarchy(value) {
  if (!isPlainRecord(value)) return null;
  const { mode, rounding, colors: input } = value;
  if (mode !== "dark" && mode !== "light") return null;
  if (!Number.isInteger(rounding) || rounding < 0 || rounding > 40) return null;
  if (!isPlainRecord(input)) return null;

  const colors = {};
  for (const key of OMARCHY_COLORS) {
    if (!Object.hasOwn(input, key)) continue;
    const color = input[key];
    if (typeof color !== "string" || color.length !== 7 || !/^#[0-9a-f]{6}$/i.test(color)) return null;
    colors[key] = color.toLowerCase();
  }
  return { mode, rounding, colors };
}

// The host's key-check verdict (`key_check` in the payload). Only the three
// states the host publishes reach the dialog; any other shape means "no
// fact" rather than a guessed one, exactly like a missing account switch.
const KEY_CHECK_STATES = ["checking", "ok", "failed"];

/** @returns {import("./lib/types").KeyCheck | null} */
function normalizeKeyCheck(value) {
  if (!isPlainObject(value)) return null;
  const state = KEY_CHECK_STATES.includes(value.state) ? value.state : null;
  if (!state) return null;
  const id = clean(value.id, 64).trim();
  const seq = Number(value.seq);
  if (!id || !Number.isInteger(seq) || seq < 0) return null;
  return { id, seq, state, error: clean(value.error, 300) };
}

/** A check that has not answered by then is reported, not left spinning. */
export const KEY_CHECK_NO_ANSWER_MS = 60_000;

/**
 * The key dialog's phase for one send. Only the verdict for `pendingSeq`
 * belongs to the dialog: a verdict for another send — or none — is no
 * answer, and the wait is measured on this clock, from the send, exactly
 * like the update check. The host's clock never enters the comparison.
 *
 * @returns {"idle" | "checking" | "ok" | "failed" | "no-answer"}
 */
export function keyDialogPhase(keyCheck, pendingSeq, sentAtMs, nowMs) {
  if (pendingSeq === null || pendingSeq === undefined) return "idle";
  const mine = keyCheck && keyCheck.seq === pendingSeq ? keyCheck : null;
  if (mine && (mine.state === "ok" || mine.state === "failed")) return mine.state;
  return Number(nowMs) - Number(sentAtMs) >= KEY_CHECK_NO_ANSWER_MS ? "no-answer" : "checking";
}

// The host's device-code sign-in (`sign_in` in the payload). As with the key
// check, an unknown state or a malformed fact means "no fact", never a guess.
const SIGN_IN_STATES = ["starting", "waiting", "ok", "expired", "unavailable", "failed"];
const SIGN_IN_REASONS = ["device-off", "cli-missing", "custom-path", "denied"];

/** @returns {import("./lib/types").SignInFact | null} */
function normalizeSignIn(value) {
  if (!isPlainObject(value)) return null;
  const state = SIGN_IN_STATES.includes(value.state) ? value.state : null;
  if (!state) return null;
  const id = clean(value.id, 64).trim();
  const seq = Number(value.seq);
  if (!id || !Number.isInteger(seq) || seq < 0) return null;
  // The code is typed on the provider's page; anything but its shape is dropped.
  const code = /^[A-Za-z0-9-]{4,24}$/.test(String(value.code || "")) ? String(value.code) : "";
  const expiresAt = Number(value.expires_at);
  return {
    id,
    seq,
    state,
    code,
    expiresAt: Number.isFinite(expiresAt) && expiresAt > 0 ? expiresAt : 0,
    reason: SIGN_IN_REASONS.includes(value.reason) ? value.reason : "",
    error: clean(value.error, 300),
  };
}

/** A start the host has not acknowledged by then is reported, not left spinning. */
export const SIGN_IN_NO_ANSWER_MS = 15_000;

/**
 * The sign-in sheet's phase for one start. Only the fact for `pendingSeq`
 * belongs to the sheet. A code past its expiry on this clock reads as
 * expired at once, though the host only gives up on it a little later.
 *
 * @returns {"idle" | "starting" | "waiting" | "ok" | "expired" | "unavailable" | "failed" | "no-answer"}
 */
export function signInPhase(fact, pendingSeq, sentAtMs, nowMs) {
  if (pendingSeq === null || pendingSeq === undefined) return "idle";
  const mine = fact && fact.seq === pendingSeq ? fact : null;
  if (!mine) return Number(nowMs) - Number(sentAtMs) >= SIGN_IN_NO_ANSWER_MS ? "no-answer" : "starting";
  if (mine.state === "waiting" && mine.expiresAt > 0 && Number(nowMs) >= mine.expiresAt) return "expired";
  return mine.state;
}

/** "14:32": what is left of a code, floored at zero. */
export function countdownText(expiresAt, nowMs) {
  const left = Math.max(0, Math.floor((Number(expiresAt) - Number(nowMs)) / 1000));
  const minutes = Math.floor(left / 60);
  const seconds = left % 60;
  return `${minutes}:${String(seconds).padStart(2, "0")}`;
}

const SIGN_IN_ACTIONS = ["device", "terminal", "app", "settings"];
const ADD_ACCOUNT_KINDS = ["code", "desktop", "codex"];

// Every built-in provider from the host's catalog (Settings → Providers).
// The host owns names, hints and actions; this only bounds and types them.
function normalizeProviders(value) {
  if (!Array.isArray(value)) return [];
  const out = [];
  for (const raw of value.slice(0, MAX_ENTRIES)) {
    if (!isPlainObject(raw)) continue;
    const id = clean(raw.id, 64).trim();
    if (!id) continue;
    out.push({
      id,
      name: clean(raw.name, 120) || id,
      enabled: raw.enabled === true,
      configured: raw.configured === true,
      env: clean(raw.env, 120),
      signIn: clean(raw.sign_in, 200),
      keyLabel: clean(raw.key_label, 120),
      keyNote: clean(raw.key_note, 300),
      signInAccount: clean(raw.sign_in_account, 60),
      signInIssuer: clean(raw.sign_in_issuer, 60),
      action: SIGN_IN_ACTIONS.includes(raw.action) ? raw.action : "",
      addAccounts: Array.isArray(raw.add_accounts) ? ADD_ACCOUNT_KINDS.filter((kind) => raw.add_accounts.includes(kind)) : [],
    });
  }
  return out;
}

/** "off" | "off-ready" (credential found) | "ready" | "needs" (enabled, not signed in). */
export function providerState(provider) {
  if (!provider.enabled) return provider.configured ? "off-ready" : "off";
  return provider.configured ? "ready" : "needs";
}

const SWITCHABLE_VENDORS = ["anthropic", "openai", "claude-desktop"];

// Switchable logins per vendor. Only the macOS host sends any; anything absent
// or malformed means no switch control at all rather than a guessed one.
function normalizeAccounts(value) {
  const out = {};
  if (!isPlainObject(value)) return out;
  for (const vendor of SWITCHABLE_VENDORS) {
    const raw = value[vendor];
    if (!isPlainObject(raw) || !Array.isArray(raw.labels)) continue;
    // Labels are kept whole, since the whole label is what a switch sends;
    // matching a card goes through the card id's own cut (see `cardIdOf`).
    const labels = raw.labels.slice(0, MAX_ENTRIES).map((label) => clean(label, 4096)).filter(Boolean);
    if (labels.length === 0) continue;
    out[vendor] = {
      active: clean(raw.active, 4096),
      labels,
      target: clean(raw.target, 4096),
      switching: raw.switching === true,
      error: clean(raw.error, 300),
      prepareEnabled: vendor === "claude-desktop" && raw.prepare_enabled === true,
      prepareTarget: clean(raw.prepare_target, 4096),
      preparing: vendor === "claude-desktop" && raw.preparing === true,
      prepareError: clean(raw.prepare_error, 300),
      preparedReset: clean(raw.prepared_reset, 64),
    };
  }
  return out;
}

/** The id the card for `vendor`'s `label` account gets, cut as entry ids are. */
function cardIdOf(vendor, label) {
  return clean(`${vendor}@${label}`, MAX_ENTRY_ID).trim();
}

/**
 * The switch control for one card: a `vendor@label` entry whose label the host
 * listed as switchable. Null for every other card, including the unnamed default.
 * @returns {import("./lib/types").CardAccount | null}
 */
export function accountSwitchFor(cardId, accounts) {
  const id = String(cardId || "");
  const at = id.indexOf("@");
  if (at <= 0) return null;
  const vendor = id.slice(0, at);
  // A Claude card the CLI does not know can still be a Claude Desktop login,
  // whose switch moves the app alone.
  const sources = vendor === "anthropic" ? [vendor, "claude-desktop"] : vendor === "claude-desktop" ? [] : [vendor];
  for (const source of sources) {
    const info = accounts && Object.prototype.hasOwnProperty.call(accounts, source) ? accounts[source] : null;
    if (!info) continue;
    // Two labels that only differ past the cut share one card; neither is
    // offered, since the control could not say which one it switches to.
    const matches = info.labels.filter((label) => cardIdOf(vendor, label) === id);
    if (matches.length > 1) return null;
    if (matches.length === 0) continue;
    const label = matches[0];
    const mine = info.target === label;
    return {
      vendor: source,
      label,
      desktop: source === "claude-desktop",
      active: info.active === label,
      switching: info.switching && mine,
      busy: (info.switching || info.preparing) && !mine,
      error: mine && !info.switching && info.active !== label ? info.error : "",
      prepareEnabled: source === "claude-desktop" && info.prepareEnabled === true,
      preparing: info.preparing && info.prepareTarget === label,
      prepareError: info.prepareTarget === label && !info.preparing ? info.prepareError : "",
      preparedReset: info.prepareTarget === label ? info.preparedReset : "",
    };
  }
  return null;
}

/** A Prepare click is one optional turn, not an automatic quota polling loop. */
export function desktopPreparation(card, account, nowMs) {
  if (!account || account.vendor !== "claude-desktop" || !account.prepareEnabled || account.active) return null;
  if (account.preparing) return { label: "Preparing…", disabled: true, hint: "Preparing this inactive account without switching Claude Desktop." };
  const session = card.rows.find((row) => row.kind === "metric" && row.window === 18000);
  const weekly = card.rows.find((row) => row.kind === "metric" && row.window === 604800);
  const reset = Date.parse(session?.resetAt || "");
  const confirmed = Date.parse(account.preparedReset || "");
  const blocked = card.stale || Boolean(card.errorTitle) || (reset > nowMs && session?.usedPercent >= 100) || weekly?.usedPercent >= 100;
  if (!blocked && (reset > nowMs && session.usedPercent < 100 || confirmed > nowMs)) {
    return { label: "Ready", disabled: true, hint: "The five-hour window is already running. No additional message is needed." };
  }
  return { label: "Prepare", disabled: account.busy || account.switching || blocked, hint: account.prepareError || (blocked
    ? "Wait for the limit to reset and refresh live usage before preparing."
    : "Send one short Haiku message using this inactive account. Uses a little quota; no saved conversation or Desktop restart.") };
}

function githubPage(value) {
  const url = clean(value, 300);
  return url.startsWith("https://github.com/") ? url : "";
}

function finiteNumber(value) {
  const number = Number(value);
  return Number.isFinite(number) ? number : 0;
}

// A metric's window length in seconds; 0 when the host reports none.
function windowSeconds(value) {
  const secs = finiteNumber(value);
  return secs > 0 ? secs : 0;
}

const REFRESH_MINUTES = [1, 5, 10, 15, 30, 60];

function normalizeOs(value) {
  const os = String(value || "").toLowerCase();
  if (["macos", "windows", "linux"].includes(os)) return os;
  return "";
}

// The menu-bar look the host reports; anything else reads as the default chart.
function normalizeMenuBarLook(value) {
  return value === "icon" || value === "logos" || value === "quattro" ? value : "chart";
}

// The host's refresh interval; anything outside the offered set reads as the
// 5-minute default.
function normalizeRefreshMinutes(value) {
  const minutes = Number(value);
  return REFRESH_MINUTES.indexOf(minutes) < 0 ? 5 : minutes;
}

/** @returns {UpdateMode} */
function normalizeUpdateMode(value) {
  return value === "auto" || value === "off" ? value : "notify";
}

const UPDATE_STATES = ["checking", "available", "downloading", "installing", "failed"];
const UPDATE_URL_PREFIX = "https://github.com/";

// The host's in-flight update, if any. Only a GitHub URL survives: it is the
// one origin the release workflow publishes to, and the banner opens it.
/** @returns {UpdateInfo|null} */
function normalizeUpdate(raw) {
  if (!isPlainObject(raw)) return null;
  const state = String(raw.state || "");
  const url = clean(raw.url, 400);
  return {
    error: clean(raw.error, 300),
    homebrew: raw.homebrew === true,
    installable: raw.installable === true,
    state: UPDATE_STATES.indexOf(state) < 0 ? "available" : state,
    url: url.startsWith(UPDATE_URL_PREFIX) ? url : "",
    version: clean(raw.version, 32),
  };
}

function normalizeEntry(raw) {
  if (!raw || typeof raw !== "object") return null;
  const id = clean(raw.id, MAX_ENTRY_ID).trim();
  if (id === "") return null;
  const source = Array.isArray(raw.sections) ? raw.sections : [];
  const sections = [];
  for (let i = 0; i < source.length && i < 96; i++) {
    const section = normalizeSection(source[i]);
    if (section) sections.push(section);
  }
  const error = clean(raw.error, 1200);
  return {
    id,
    displayName: clean(raw.display_name || raw.name, 240),
    shortName: clean(raw.short_name, 24),
    plan: clean(raw.plan, 240),
    resetCredits: normalizeResetCredits(raw.reset_credits),
    status: error !== "" || raw.status === "error" ? "error" : "ready",
    error,
    stale: raw.stale === true,
    // How to sign this provider in, from VendorId::sign_in_hint on the host.
    // Deliberately not a table in this file; see signInHint.
    signIn: clean(raw.sign_in, 200),
    // A `[[custom]]` provider can name the built-in it mirrors; its mark follows.
    brand: clean(raw.brand, 64),
    // The brand's own color for its mark, `#rrggbb` from VendorId::brand_color;
    // "" for a black-or-white mark and for anything that is not a plain hex.
    brandColor: hexColor(raw.brand_color),
    // Wall-clock ms of the payload on screen; 0 when the report has none.
    fetchedAt: Date.parse(clean(raw.fetched_at, 64)) || 0,
    incident: normalizeIncident(raw.incident),
    sections,
  };
}

// The colour the status page itself gives each status, using WCAG-AA text
// tokens on light surfaces while keeping bright tones in dark mode.
const INCIDENT_TONES = {
  degraded_performance: "text-incident-yellow",
  partial_outage: "text-incident-orange",
  major_outage: "text-meter-red",
  under_maintenance: "text-meter-blue",
};

/** Text colour class for a provider whose status page flags `incident`; "" when it flags nothing. */
export function incidentTone(incident) {
  if (!incident) return "";
  return Object.hasOwn(INCIDENT_TONES, incident.severity) ? INCIDENT_TONES[incident.severity] : INCIDENT_TONES.degraded_performance;
}

function normalizeIncident(raw) {
  if (!isPlainObject(raw)) return null;
  const title = clean(raw.title, 200).trim();
  if (!title) return null;
  // An unknown status still means the page flagged something: show the mildest.
  const status = clean(raw.severity, 32).trim().toLowerCase();
  const severity = Object.hasOwn(INCIDENT_TONES, status) ? status : "degraded_performance";
  // A link that is too long is dropped whole: cut short it would open somewhere else.
  const rawUrl = clean(raw.url).trim();
  const url = rawUrl.length <= 240 && /^https:\/\/[^\s]+$/i.test(rawUrl) ? rawUrl : "";
  return { severity, title, url };
}

function normalizeResetCredits(raw) {
  if (!isPlainObject(raw)) return null;
  if (typeof raw.available !== "number" || !Number.isFinite(raw.available)) return null;
  // The host only sends a zero when the provider states it (Codex), so it
  // stays a row reading "0 available" instead of disappearing.
  const available = Math.max(0, Math.min(10_000, Math.floor(raw.available)));
  const source = Array.isArray(raw.credits) ? raw.credits : [];
  const credits = [];
  for (let i = 0; i < source.length && i < 64; i++) {
    if (!isPlainObject(source[i])) continue;
    credits.push({
      title: clean(source[i].title, 120),
      expiresAt: clean(source[i].expires_at, 80),
    });
  }
  return { available, credits };
}

/** Blue > 7 days, yellow within a week, red within 48 hours — OpenUsage bands. */
export function expirySeverity(atMs, nowMs) {
  const remaining = Number(atMs) - Number(nowMs);
  if (!(remaining > 0)) return "red";
  if (remaining <= 48 * 3600 * 1000) return "red";
  if (remaining <= 7 * 24 * 3600 * 1000) return "yellow";
  return "blue";
}

function normalizeSection(raw) {
  if (!raw || typeof raw !== "object") return null;
  const type = String(raw.type || "");
  if (type === "metric") {
    const percent = Number(raw.percent);
    if (!Number.isFinite(percent)) return null;
    let severity = String(raw.severity || "");
    if (["low", "mid", "high", "critical"].indexOf(severity) < 0) severity = "low";
    return {
      type: "metric",
      label: clean(raw.label, 160),
      percent: Math.max(0, Math.min(100, Math.round(percent))),
      value: clean(raw.value, 240),
      detail: clean(raw.detail, 1000),
      // Which number the report puts on the bar. An older report omits it,
      // and a metric is a percentage by default.
      headline: raw.headline === "value" ? "value" : "percent",
      severity,
      resetAt: clean(raw.reset_at, 80),
      window: windowSeconds(raw.window_secs),
      // The sub-group the report assigned this metric ("Breakdown" slices,
      // Claude CLI "Sessions"); "" when it stands on its own.
      group: clean(raw.group, 80),
      // One model's own limit (Antigravity's "Gemini 4 Argon"), not a window
      // the whole provider shares.
      modelPool: raw.model_pool === true,
      // What a refilling window (Synthetic's weekly credits) gets back at
      // `reset_at`, such as "2%"; "" for a window that resets.
      regen: clean(raw.regen, 40),
    };
  }
  // A text row that meters a cap (Cursor's On-Demand spend) carries `percent`
  // and `severity`: draw it as a bar headed by its amount.
  if (type === "text" && typeof raw.percent === "number" && Number.isFinite(raw.percent) && raw.severity) {
    return normalizeSection({ ...raw, type: "metric", headline: "value", detail: "" });
  }
  if (type === "text") {
    return { type: "text", label: clean(raw.label, 160), value: clean(raw.value, 1000) };
  }
  if (type === "block") {
    const body = Array.isArray(raw.body) ? raw.body : [];
    return {
      type: "block",
      label: clean(raw.label, 160),
      body: body.slice(0, 24).map((line) => clean(line, 1000)),
    };
  }
  return null;
}

export function formatDuration(milliseconds, locale) {
  if (!(milliseconds > 0)) return m.now({}, { locale: lang(locale) });
  const minutes = Math.floor(milliseconds / 60000);
  const hours = Math.floor(minutes / 60);
  const days = Math.floor(hours / 24);
  if (days > 0) return days + "d " + (hours % 24) + "h";
  if (hours > 0) return hours + "h " + (minutes % 60) + "m";
  return Math.max(1, minutes) + "m";
}

export function resetLabel(section, nowMs, locale) {
  if (!section || section.type !== "metric") return "";
  if (section.resetAt) {
    const at = Date.parse(section.resetAt);
    if (!Number.isNaN(at)) {
      const duration = formatDuration(at - nowMs, locale);
      if (section.regen) return m.regenerates_in({ amount: section.regen, duration }, { locale: lang(locale) });
      return m.resets_in({ duration }, { locale: lang(locale) });
    }
  }
  const detail = section.detail || "";
  if (/reset/i.test(detail)) return detail;
  return "";
}

export function displayPlan(title, plan) {
  const name = String(title || "").replace(/\s+/g, " ").trim();
  const label = String(plan || "").replace(/\s+/g, " ").trim();
  if (!label) return "";
  // A plan that merely repeats the card title ("SuperGrok" / "SuperGrok")
  // adds nothing next to it.
  if (name && label.toLowerCase() === name.toLowerCase()) return "";
  if (name && label.toLowerCase().startsWith(name.toLowerCase() + " ")) {
    return label.slice(name.length).trim();
  }
  return label;
}

export function leftLabel(leftPercent) {
  if (leftPercent === 0) return "Limit reached";
  return leftPercent + "% left";
}

export function quotaLabel(row, showAs) {
  if (!row || row.kind !== "metric") return "";
  if (row.leftPercent === 0) return "Limit reached";
  if (showAs === "used") return row.usedPercent + "% used";
  return row.leftPercent + "% left";
}

// The headline in the other mode, for hover tooltips. "Limit reached" has
// no alternate reading, so it yields "".
export function quotaAlternate(row, showAs) {
  if (!row || row.kind !== "metric") return "";
  if (row.leftPercent === 0) return "";
  return quotaLabel(row, showAs === "used" ? "left" : "used");
}

// Dashboard headline under the meter. Unlike quotaLabel it never collapses a spent
// row into "Limit reached": the flame beside the label carries that verdict, and the
// headline keeps reading "0% left" / "100% used" like OpenUsage's WidgetRowView.
//
// A metric that names `value` as its headline (a prepaid balance with
// `headline = "amount"`) puts that money figure there instead, like the Omarchy
// bar does; the percentage and the report's detail move to the hover text.
export function headlineLabel(row, showAs) {
  if (!row || row.kind !== "metric") return "";
  if (row.headline === "value") return row.value;
  return percentHeadline(row, showAs);
}

export function headlineAlternate(row, showAs) {
  if (!row || row.kind !== "metric") return "";
  if (row.headline === "value") {
    return [percentHeadline(row, showAs), row.detail].filter(Boolean).join(" · ");
  }
  return percentHeadline(row, showAs === "used" ? "left" : "used");
}

function percentHeadline(row, showAs) {
  if (showAs === "used") return row.usedPercent + "% used";
  return row.leftPercent + "% left";
}

// Bands of the bar color on what is left of the window. Under 20% left the bar
// turns orange whatever the pace says, so the end of a quota always shows.
// Without a pace projection yet (the first stretch of a window) the bands
// decide alone: red under 10%, orange under 20%, yellow under 50%, else green.
const METER_RED_BELOW_LEFT = 10;
const METER_ORANGE_BELOW_LEFT = 20;
const METER_YELLOW_BELOW_LEFT = 50;

// Tolerance around the pace line. The tick is the ideal; landing a little over
// it is noise. Two conditions must both hold before a row warns: the ratio
// (projected use at the reset) and the absolute gap between the bar and the
// tick, in percentage points. The gap matters early in a long window, where a
// single whole percent of use swings the projection by twenty points or more:
// 7% used eight hours into a week projects 147% while sitting 2 points past the
// tick. Over 110% and 3 points is worth a look (yellow, no flame); over 130% and
// 5 points, or over the line with under 10% left, runs out before the reset
// (red, flame).
const PACE_OVER_PERCENT = 110;
const PACE_OVER_GAP = 3;
const PACE_CRITICAL_PERCENT = 130;
const PACE_CRITICAL_GAP = 5;
const PACE_CRITICAL_LEFT = 10;

/**
 * The row's verdict against the pace line: "calm" within the tolerance,
 * "over" above it, "critical" when it runs out well before the reset or is
 * nearly spent. Null without a projection.
 * @returns {"calm"|"over"|"critical"|null}
 */
export function paceVerdict(pace, leftPercent) {
  if (!pace || !pace.state) return null;
  const projected = Number(pace.projectedPercent);
  const left = Number(leftPercent);
  // Points the bar sits past the tick: used minus the share of the window elapsed.
  const gap = Number.isFinite(left) ? (100 - left) - Number(pace.elapsedPercent) : 0;
  // Nearly spent and still over the line: the last few percent go fast.
  if (projected > 100 && Number.isFinite(left) && left < PACE_CRITICAL_LEFT) return "critical";
  if (projected > PACE_CRITICAL_PERCENT && gap >= PACE_CRITICAL_GAP) {
    if (Number(pace.elapsedPercent) < 15 && Number.isFinite(left) && left >= METER_YELLOW_BELOW_LEFT) {
      return "over";
    }
    return "critical";
  }
  if (projected > PACE_OVER_PERCENT && gap >= PACE_OVER_GAP) return "over";
  return "calm";
}

/**
 * Bar color, quietest when all is well: green within the pace, yellow over
 * it, orange under 20% left, red when it runs out before the reset or is
 * spent. Without a pace projection the left-percent bands decide. The same in
 * Left and Used mode.
 * @returns {"green"|"yellow"|"orange"|"red"}
 */
export function meterColor(leftPercent, pace, spent) {
  if (spent) return "red";
  const verdict = paceVerdict(pace, leftPercent);
  if (verdict === "critical") return "red";
  const left = Number(leftPercent);
  const known = Number.isFinite(left);
  if (!verdict && known && left < METER_RED_BELOW_LEFT) return "red";
  if (known && left < METER_ORANGE_BELOW_LEFT) return "orange";
  if (verdict === "over") return "yellow";
  if (!verdict && known && left < METER_YELLOW_BELOW_LEFT) return "yellow";
  return "green";
}

/**
 * The note beside a row's label. Only a critical row gets "Limit in …" (and the
 * flame); an "over" row says by how much it is over the line; a calm row over
 * 100% reads as no spare left rather than a run-out warning.
 */
export function paceNote(pace, leftPercent, nowMs, opts) {
  const verdict = paceVerdict(pace, leftPercent);
  if (verdict === null) return "";
  if (verdict === "over") {
    return m.percent_over_pace({ percent: Math.round(Number(pace.projectedPercent) - 100) }, { locale: lang(opts && opts.locale) });
  }
  if (verdict === "calm" && pace.state === "behind") return paceText(Object.assign({}, pace, { state: "onTrack", sparePercent: 0 }), nowMs, opts);
  return paceText(pace, nowMs, opts);
}

function dayKey(atMs, locale, timeZone) {
  const options = { year: "numeric", month: "2-digit", day: "2-digit" };
  if (timeZone) options.timeZone = timeZone;
  return new Intl.DateTimeFormat(locale, options).format(new Date(atMs));
}

// "today at 6:38 PM", "tomorrow at 6:38 PM", or "Sep 12 at 6:38 PM".
// `opts.timeZone` is optional; tests pass "UTC" so the output is deterministic.
// `opts.timeFormat` forces a 12- or 24-hour clock; "auto" (or absent) leaves
// it to the locale.
export function formatResetExact(atMs, nowMs, opts) {
  const locale = (opts && opts.locale) || "en-US";
  const timeZone = opts && opts.timeZone ? opts.timeZone : undefined;
  const timeFormat = opts && opts.timeFormat;
  const at = new Date(atMs);
  const timeOptions = { hour: "numeric", minute: "2-digit" };
  if (timeZone) timeOptions.timeZone = timeZone;
  if (timeFormat === "12") timeOptions.hour12 = true;
  // "h23" rather than `hour12: false`: older ICU builds render midnight as
  // "24:05" under the latter.
  else if (timeFormat === "24") timeOptions.hourCycle = "h23";
  // Newer ICU builds separate "6:38" and "PM" with a narrow no-break space;
  // fold it to a plain space so the string is stable across runtimes.
  const time = new Intl.DateTimeFormat(locale, timeOptions).format(at).replace(/ /g, " ");
  const atDay = dayKey(atMs, locale, timeZone);
  if (atDay === dayKey(nowMs, locale, timeZone)) return m.today_at({ time }, { locale: lang(locale) });
  if (atDay === dayKey(nowMs + 86_400_000, locale, timeZone)) return m.tomorrow_at({ time }, { locale: lang(locale) });
  const dayOptions = { month: "short", day: "numeric" };
  if (timeZone) dayOptions.timeZone = timeZone;
  const day = new Intl.DateTimeFormat(locale, dayOptions).format(at).replace(/ /g, " ");
  return m.day_at({ day, time }, { locale: lang(locale) });
}

// Banked reset credits always show a calendar date, even when they expire
// today or tomorrow: unlike a rolling quota reset, each row is an inventory
// item and the stable date makes neighboring expiries easy to compare.
export function formatResetCreditDate(value, opts) {
  const atMs = typeof value === "number" ? value : Date.parse(String(value || ""));
  if (!Number.isFinite(atMs)) return m.date_unavailable({}, { locale: lang(opts && opts.locale) });
  // `undefined` asks Intl for the WebView/Windows locale. Tests can still
  // inject a locale explicitly to keep their expected strings deterministic.
  const locale = opts && opts.locale ? opts.locale : undefined;
  const timeZone = opts && opts.timeZone ? opts.timeZone : undefined;
  const timeFormat = opts && opts.timeFormat;
  const at = new Date(atMs);
  const dayOptions = { month: "short", day: "numeric" };
  const timeOptions = { hour: "numeric", minute: "2-digit" };
  if (timeZone) {
    dayOptions.timeZone = timeZone;
    timeOptions.timeZone = timeZone;
  }
  if (timeFormat === "12") timeOptions.hour12 = true;
  else if (timeFormat === "24") timeOptions.hourCycle = "h23";
  const day = new Intl.DateTimeFormat(locale, dayOptions).format(at).replace(/ /g, " ");
  const time = new Intl.DateTimeFormat(locale, timeOptions).format(at).replace(/ /g, " ");
  return m.day_at({ day, time }, { locale: lang(opts && opts.locale) });
}

/** @returns {{ items: ResetItem[], hidden: number }} */
export function resetCreditDetails(row, nowMs, opts) {
  if (!row || row.kind !== "resetCredits") return { items: [], hidden: 0 };
  const available = Math.max(0, Math.floor(finiteNumber(row.available)));
  const credits = Array.isArray(row.credits) ? row.credits.slice() : [];
  credits.sort((a, b) => {
    const left = Date.parse(String(a && a.expiresAt || ""));
    const right = Date.parse(String(b && b.expiresAt || ""));
    return (Number.isNaN(left) ? Infinity : left) - (Number.isNaN(right) ? Infinity : right);
  });
  const shown = Math.min(available, 24);
  const items = [];
  for (let index = 0; index < shown; index++) {
    const credit = credits[index] || {};
    const atMs = Date.parse(String(credit.expiresAt || ""));
    items.push({
      date: formatResetCreditDate(credit.expiresAt, opts),
      remaining: Number.isNaN(atMs) ? "—" : atMs <= nowMs ? m.expired({}, { locale: lang(opts && opts.locale) }) : formatDuration(atMs - nowMs, opts && opts.locale),
      severity: Number.isNaN(atMs) ? "" : expirySeverity(atMs, nowMs),
      title: String(credit.title || ""),
    });
  }
  return { items, hidden: Math.max(0, available - shown) };
}

function parseResetAt(row) {
  if (!row || !row.resetAt) return NaN;
  return Date.parse(row.resetAt);
}

// Reset display for a projected metric row. Falls back to the row's own
// `reset` text when there is no parseable absolute timestamp.
export function resetText(row, mode, nowMs, opts) {
  const at = parseResetAt(row);
  if (Number.isNaN(at)) {
    const fallback = (row && row.reset) || "";
    const resetFallback = /^Resets in (.*)$/.exec(fallback);
    return resetFallback ? m.resets_in({ duration: resetFallback[1] }, { locale: lang(opts && opts.locale) }) : fallback;
  }
  // A refilling window gets `regen` back at that instant instead of resetting.
  const amount = row.regen;
  if (mode === "exact") {
    const exact = formatResetExact(at, Number(nowMs) || 0, opts);
    if (amount) return m.regenerates_at({ amount, exact }, { locale: lang(opts && opts.locale) });
    return m.resets_at({ exact }, { locale: lang(opts && opts.locale) });
  }
  const duration = formatDuration(at - (Number(nowMs) || 0), opts && opts.locale);
  if (amount) return m.regenerates_in({ amount, duration }, { locale: lang(opts && opts.locale) });
  return m.resets_in({ duration }, { locale: lang(opts && opts.locale) });
}

// Same row in the other mode, for hover tooltips; "" without a timestamp.
export function resetAlternate(row, mode, nowMs, opts) {
  if (Number.isNaN(parseResetAt(row))) return "";
  return resetText(row, mode === "exact" ? "countdown" : "exact", nowMs, opts);
}

// Compact countdown/exact label for condensed gauge cells.
export function resetShort(row, mode, nowMs, opts) {
  const at = parseResetAt(row);
  if (Number.isNaN(at)) {
    const fallback = (row && row.reset) || "";
    const countdown = /^Resets in (.*)$/.exec(fallback);
    return countdown ? countdown[1] : fallback;
  }
  if (mode === "exact") return formatResetExact(at, Number(nowMs) || 0, opts);
  return formatDuration(at - (Number(nowMs) || 0), opts && opts.locale);
}

// Burn-rate pacing, ported from OpenUsage's Pace.swift. Projects the row's
// usage at its current rate to the end of the reset window. Null when there is
// no signal: no window length, no parseable reset, the window already reset,
// nothing spent yet, too early in the window (see paceMinElapsedMs; under 1% of it, at least a
// minute) for the projection to be stable, or the meter already spent: a row at 100% reads
// "Limit reached" and has no pace to keep, so it gets no tick.
/** @returns {Pace|null} */
export function pace(row, nowMs) {
  if (!row || typeof row !== "object") return null;
  const window = windowSeconds(row.window);
  if (window === 0) return null;
  const now = Number(nowMs) || 0;
  const resetMs = Date.parse(String(row.resetAt || ""));
  if (Number.isNaN(resetMs) || resetMs <= now) return null;
  const windowMs = window * 1000;
  const elapsed = windowMs - (resetMs - now);
  if (elapsed < paceMinElapsedMs(window)) return null;
  const used = finiteNumber(row.usedPercent);
  if (used <= 0 || used >= 100) return null;
  const rate = used / elapsed; // percent per millisecond
  // Multiply before dividing so a whole-percent meter at a clean fraction of the
  // window lands exactly on the 90 / 100 thresholds instead of a hair past them.
  const projected = used * windowMs / elapsed;
  let state = "behind";
  if (projected <= 90) state = "ahead";
  else if (projected <= 100) state = "onTrack";
  let runsOutMs = null;
  if (state === "behind") {
    // Only a run-out still ahead of us and before the reset is worth a warning.
    const at = now + (100 - used) / rate;
    if (at > now && at < resetMs) runsOutMs = at;
  }
  return {
    elapsedPercent: clampPercent(elapsed * 100 / windowMs),
    projectedPercent: projected,
    runsOutMs,
    sparePercent: Math.round(100 - projected),
    state,
  };
}

// The goal is the share of the window elapsed since its start. Unlike pace,
// it remains useful at zero actual usage and during the first minute.
// Monthly metrics without an exact duration use the preceding calendar month;
// the UI labels those goals as estimates because billing dates may vary.
export function usageGoal(row, nowMs) {
  if (!row || typeof row !== "object") return null;
  const resetMs = Date.parse(String(row.resetAt || ""));
  const now = Number(nowMs);
  if (!Number.isFinite(resetMs) || !Number.isFinite(now) || now > resetMs) return null;
  const seconds = windowSeconds(row.window);
  let startMs;
  let estimated = false;
  if (seconds > 0) {
    startMs = resetMs - seconds * 1000;
  } else if (/^monthly(?:\s|$|\()/i.test(String(row.label || ""))) {
    const end = new Date(resetMs);
    const year = end.getUTCFullYear();
    const month = end.getUTCMonth();
    const day = Math.min(end.getUTCDate(), new Date(Date.UTC(year, month, 0)).getUTCDate());
    startMs = Date.UTC(year, month - 1, day, end.getUTCHours(), end.getUTCMinutes(), end.getUTCSeconds(), end.getUTCMilliseconds());
    estimated = true;
  } else {
    return null;
  }
  if (!Number.isFinite(startMs) || startMs >= resetMs) return null;
  return { percent: clampPercent((now - startMs) * 100 / (resetMs - startMs)), estimated };
}

function clampPercent(value) {
  const number = finiteNumber(value);
  return Math.max(0, Math.min(100, number));
}

// The goal in the meter's reading: the share that should be spent by now in
// Used mode, the share that should still remain in Left mode. Reading it as
// spent beside a meter that shows what is left put `97%` next to `7% left`.
export function usageGoalPercent(goal, showAs) {
  if (!goal) return null;
  const elapsed = clampPercent(goal.percent);
  return showAs === "used" ? elapsed : 100 - elapsed;
}

// Where the "you should be here" tick sits on the meter, as a percent of its
// width: the elapsed share, because the meter always fills with what is
// consumed — the Used/Left toggle reads the headline number, never the ink.
export function paceTickPercent(pace) {
  if (!pace) return null;
  return clampPercent(pace.elapsedPercent);
}

// One-line pace verdict beside the row label, in OpenUsage's WidgetRowView
// wording. `opts` is the reset-time display: with `resetTimes: "exact"` the
// run-out instant is a clock time and `timeFormat`/`locale`/`timeZone` flow
// through to formatResetExact.
export function paceText(pace, nowMs, opts) {
  if (!pace) return "";
  const now = Number(nowMs) || 0;
  const locale = lang(opts && opts.locale);
  if (pace.state === "ahead") return m.percent_left_at_reset({ percent: Math.round(pace.sparePercent) }, { locale });
  if (pace.state === "onTrack") return m.percent_spare({ percent: Math.max(Math.round(pace.sparePercent), 0) }, { locale });
  if (pace.runsOutMs === null || pace.runsOutMs === undefined) return "";
  if (opts && opts.resetTimes === "exact") return m.limit_at({ exact: formatResetExact(pace.runsOutMs, now, opts) }, { locale });
  return m.limit_in({ duration: formatDuration(pace.runsOutMs - now, opts && opts.locale) }, { locale });
}

const PACE_MIN_WAIT_MS = 60_000;
const PACE_MAX_WAIT_MS = 3_600_000;

// How much of a window must pass before its pace is projected: 1% of it, at
// least a minute and at most an hour. Earlier than that a few requests swing
// the projection wildly; the hour cap keeps a weekly or monthly window from
// waiting 1h 41m or 7h 12m for its first estimate.
function paceMinElapsedMs(windowSecs) {
  return Math.min(PACE_MAX_WAIT_MS, Math.max(PACE_MIN_WAIT_MS, windowSecs * 10));
}

// Milliseconds until pace() has a projection for this row, or 0 when it has
// one already or never will (no window, no reset, nothing spent, or already
// spent). The meter shows "Estimating…" meanwhile instead of an empty note.
export function paceWarmupMs(row, nowMs) {
  if (!row || typeof row !== "object") return 0;
  const window = windowSeconds(row.window);
  const used = finiteNumber(row.usedPercent);
  if (window === 0 || used <= 0 || used >= 100) return 0;
  const now = Number(nowMs) || 0;
  const resetMs = Date.parse(String(row.resetAt || ""));
  if (Number.isNaN(resetMs) || resetMs <= now) return 0;
  const elapsed = window * 1000 - (resetMs - now);
  return Math.max(0, paceMinElapsedMs(window) - elapsed);
}

// The warm-up note and its hover explanation, or "" once there is a pace.
export function paceWarmupText(row, nowMs, locale) {
  return paceWarmupMs(row, nowMs) > 0 ? m.estimating({}, { locale: lang(locale) }) : "";
}

export function paceWarmupHint(row, locale) {
  const window = windowSeconds(row && row.window);
  if (window === 0) return "";
  const duration = formatDuration(paceMinElapsedMs(window), locale).replace(/ 0m$/, "");
  return m.pace_shows_after_first({ duration }, { locale: lang(locale) });
}

// Ahead-of-pace rows stay quiet unless the layout asks for pacing everywhere.
export function paceVisible(pace, layout) {
  return !!pace && !!(layout && layout.alwaysShowPace || pace.state !== "ahead");
}

export function rowKey(row) {
  if (row && row.key) return String(row.key);
  return String(row && row.kind || "") + ":" + String(row && row.label || "");
}

// Row keys index layout preferences, so two rows with the same kind and label
// (a vendor repeating a metric name) must not collapse into one: the repeat
// gets a numbered suffix, in report order, so the preference stays stable.
function dedupeRowKeys(rows) {
  const seen = new Map();
  for (const row of rows) {
    const base = row.key;
    const count = seen.get(base) || 0;
    seen.set(base, count + 1);
    if (count > 0) row.key = base + " #" + (count + 1);
  }
}

/** @returns {Card[]} */
export function projectCards(payload, nowMs, locale) {
  const now = Number(nowMs) || 0;
  const cards = [];
  for (const entry of payload.entries || []) {
    const rows = [];
    // A text section with a label and no value is a group heading (Antigravity
    // reports "Session" and "Weekly" groups that both contain "Gemini"). It gets
    // no row of its own; the metrics under it carry the group in their label so
    // the two "Gemini" meters stay distinct rows.
    let group = "";
    let warning = null;
    for (const section of entry.sections || []) {
      if (isWarningSection(section)) {
        const explained = explainError(section.value || section.label, entry, locale);
        warning = { title: explained.title, hint: explained.hint, raw: shortenDiagnostic(section.value || section.label, locale) };
        continue;
      }
      if (section.type === "text" && section.label && !section.value) {
        group = section.label;
        continue;
      }
      if (section.type === "metric") {
        const left = Math.max(0, 100 - section.percent);
        const hostLabel = metricLabel(entry.id, section.label);
        // A metric can also name its group directly in the report (SuperGrok's
        // product slices, the Claude entry's CLI sessions): that field wins
        // over the positional heading in effect, so both mechanisms label and
        // key the row identically.
        const metricGroup = section.group || group;
        const row = {
          kind: "metric",
          label: prettyMetricLabel(entry.id, hostLabel, metricGroup),
          leftPercent: left,
          usedPercent: section.percent,
          headline: section.headline === "value" && section.value ? "value" : "percent",
          value: section.value || "",
          detail: section.detail || "",
          severity: section.severity,
          reset: resetLabel(section, now, locale),
          resetAt: section.resetAt || "",
          regen: section.regen || "",
          window: section.window || 0,
          grouped: Boolean(metricGroup),
          modelPool: Boolean(section.modelPool),
        };
        row.key = metricRowKey(entry.id, section.label, metricGroup);
        rows.push(row);
      } else if (section.type === "text" && (section.label || section.value)) {
        const row = { kind: "text", label: section.label, value: section.value };
        row.key = rowKey(row);
        rows.push(row);
      } else if (section.type === "block" && section.body && section.body.length) {
        const resetCredits = entry.resetCredits;
        const isResetCredits = resetCredits && /^reset credits$/i.test(section.label || "");
        const row = isResetCredits
          ? resetCreditsRow(resetCredits)
          : { kind: "block", label: section.label, body: section.body };
        row.key = rowKey(row);
        rows.push(row);
      }
    }
    if (entry.resetCredits && !rows.some((row) => row.kind === "resetCredits")) {
      const row = resetCreditsRow(entry.resetCredits);
      row.key = rowKey(row);
      rows.push(row);
    }
    dropRedundantResetRows(rows);
    dedupeRowKeys(rows);
    const explained = explainError(entry.error, entry, locale);
    cards.push({
      id: entry.id,
      icon: providerIconId(entry.brand || entry.id),
      brandColor: entry.brandColor,
      fetchedAt: entry.fetchedAt,
      title: entry.displayName || entry.shortName || entry.id,
      plan: entry.plan,
      stale: entry.stale,
      error: joinError(explained),
      errorTitle: explained.title,
      errorHint: explained.hint,
      errorDetail: entry.error || "",
      rows,
      warning,
      incident: entry.incident || null,
      resetCredits: entry.resetCredits || null,
    });
  }
  return cards;
}

// The banked-reset row the host's "Reset credits" block becomes; also appended
// when the report carries `reset_credits` but no such block.
function resetCreditsRow(credits) {
  return {
    kind: "resetCredits",
    label: "Rate Limit Resets",
    available: credits.available,
    credits: credits.credits,
  };
}

// SuperGrok names the overall meter "<Window> usage" (older reports used
// "<Window> Build credits"). The card title already says SuperGrok, so the
// row keeps only the window. Product slices (Grok Build, Grok Chat, …) keep
// their full labels.
// The key a starred metric is stored under. The tray host derives the same key
// from the report to paint the menu-bar bars (src/tray/strip.rs metric_key), so
// both follow tests/fixtures/strip_metric_keys.json.
export function metricRowKey(entryId, label, group) {
  const name = metricLabel(entryId, label);
  return canonicalAntigravityRowKey(entryId, "metric:" + (group ? name + " (" + group + ")" : name));
}

function metricLabel(entryId, label) {
  if (vendorSlug(entryId) !== "supergrok") return label;
  return String(label || "")
    .replace(/\s+Build credits$/i, "")
    .replace(/\s+usage$/i, "");
}

const PROVIDER_LABEL_PREFIX = {
  anthropic: ["Claude"],
  openai: ["Codex", "ChatGPT"],
  cursor: ["Cursor"],
  copilot: ["Copilot", "GitHub Copilot"],
  grok: ["Grok", "SuperGrok"],
  supergrok: ["Grok", "SuperGrok"],
  zai: ["Z.AI", "GLM"],
};

/**
 * Card-local names: drop well-known window lengths ("Session (5h)" → "Session")
 * and a redundant provider prefix ("Codex weekly" → "Weekly"). Keep
 * Antigravity's "Gemini (Session)" vs "Third-party models (Session)".
 */
export function prettyMetricLabel(entryId, raw, group) {
  let name = String(raw || "").trim();
  name = name.replace(/\s*\((?:5h|7d)\)$/i, "");
  const slug = vendorSlug(entryId);
  const prefixes = PROVIDER_LABEL_PREFIX[slug] || [];
  for (const prefix of prefixes) {
    const re = new RegExp("^" + prefix.replace(/[.*+?^${}()|[\]\\]/g, "\\$&") + "\\s+", "i");
    if (re.test(name)) {
      const rest = name.replace(re, "");
      if (/^(5h|weekly|session)$/i.test(rest)) {
        name = rest;
        break;
      }
    }
  }
  if (/^5h$/i.test(name)) name = "Session";
  if (/^weekly$/i.test(name)) name = "Weekly";
  if (group) return (name || raw) + " (" + group + ")";
  return name || String(raw || "").trim();
}

export const GAUGE_DENSITIES = ["normal", "condensed", "mega", "giga", "tera"];

/** @returns {import("./lib/types").GaugeDensity} `value` when it names a density, "normal" otherwise. */
export function normalizeGaugeDensity(value) {
  return GAUGE_DENSITIES.indexOf(value) < 0 ? "normal" : value;
}

/** True when the footer Layout menu is enabled (works in Classic and Native). */
export function layoutMenuActive(layout) {
  return Boolean(layout && layout.layoutMenu === true);
}

/**
 * The condensed density the dashboard draws, or undefined while the Layout
 * menu is off, gauges are off, or density is normal.
 * @param {Layout} layout
 * @returns {import("./lib/types").GaugeDensity|undefined}
 */
export function condensedGauges(layout) {
  if (!layoutMenuActive(layout) || layout.gaugeMeters !== true) return undefined;
  const density = normalizeGaugeDensity(layout.gaugeDensity);
  return density === "normal" ? undefined : density;
}

/**
 * How the layout draws quota metrics. Stays "bars" whenever the Layout menu is off.
 * @param {Layout} layout
 * @returns {import("./lib/types").QuotaView}
 */
export function quotaView(layout) {
  if (!layoutMenuActive(layout) || layout.gaugeMeters !== true) return "bars";
  return layout.gaugeNumbers === true ? "numbers" : "gauges";
}

/** @returns {Layout} */
export function emptyLayout() {
  return {
    accountTab: {},
    alwaysShowPace: false,
    layoutMenu: false,
    groupAccounts: true,
    gaugeMeters: false,
    gaugeNumbers: false,
    gaugeDensity: "normal",
    usageGoal: false,
    cardOrder: [],
    collapsed: {},
    hideExtras: false,
    hintDismissed: false,
    language: "en",
    popoverStyle: "classic",
    resetTimes: "countdown",
    rows: {},
    seeded: false,
    showAs: "left",
    stars: {},
    stripStyle: "bars",
    theme: "system",
    timeFormat: "auto",
  };
}

/** @returns {TimeFormat} */
function normalizeTimeFormat(value) {
  return value === "12" || value === "24" ? value : "auto";
}

function normalizeResetTimes(value) {
  return value === "exact" ? "exact" : "countdown";
}

function normalizeShowAs(value) {
  return value === "used" ? "used" : "left";
}

function normalizeTheme(value) {
  return value === "light" || value === "dark" ? value : "system";
}

/** The remembered account tab per provider (provider id → card id). */
function normalizeAccountTab(raw) {
  const tabs = {};
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) return tabs;
  for (const id of Object.keys(raw)) {
    const key = clean(id, 180).trim();
    const value = clean(raw[id], 180).trim();
    if (key && value) tabs[key] = value;
  }
  return tabs;
}

/** @returns {Record<string, string[]>} */
function isLegacyAnthropicSpendKey(key) {
  return /^(metric|text):(?:Month to date \(through [^)]+\)|Completed daily buckets this month)$/.test(key);
}

// Layout settings and CLI reports may come from different versions. Normalize
// only the identity of the renamed pool; labels shown on the card stay intact.
function canonicalAntigravityRowKey(providerId, key) {
  if (vendorSlug(providerId) === "antigravity") {
    if (key === "metric:Claude & GPT OSS (Session)") return "metric:Third-party models (Session)";
    if (key === "metric:Claude & GPT OSS (Weekly)") return "metric:Third-party models (Weekly)";
  }
  return key;
}

function canonicalStoredRowKey(providerId, key) {
  if (vendorSlug(providerId) === "anthropic_api" && isLegacyAnthropicSpendKey(key)) {
    return key.slice(0, key.indexOf(":")) + ":Spend (mo)";
  }
  return canonicalAntigravityRowKey(providerId, key);
}

function normalizeStoredRowKeys(providerId, raw) {
  const keys = cleanIdList(raw).map((key) => canonicalStoredRowKey(providerId, key));
  return keys.filter((key, index) => keys.indexOf(key) === index);
}

function normalizeStars(raw) {
  const stars = {};
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) return stars;
  for (const id of Object.keys(raw)) {
    const key = clean(id, 180).trim();
    if (!key) continue;
    // An empty list is a provider the user took off the menu bar (see
    // `toggleStar`); it must survive storage, or `seedStars` would star it again.
    if (!Array.isArray(raw[id])) continue;
    stars[key] = normalizeStoredRowKeys(key, raw[id]).slice(0, MAX_STARS_PER_PROVIDER);
  }
  return stars;
}

/** First two metric rows on each card, used on first launch. */
export function defaultStars(cards) {
  const stars = {};
  for (const card of cards || []) {
    if (!card || !card.id) continue;
    const keys = [];
    for (const row of card.rows || []) {
      if (row.kind !== "metric") continue;
      keys.push(rowKey(row));
      if (keys.length >= MAX_STARS_PER_PROVIDER) break;
    }
    if (keys.length) stars[card.id] = keys;
  }
  return stars;
}

/**
 * Star or unstar a metric. Caps at two per provider; the extra click is a
 * no-op that returns an error the Customize row can show.
 *
 * A star whose row the card no longer has (Claude without a five-hour window,
 * an Antigravity cadence the running product does not report) stays stored
 * while there is room, so it is back when the row returns. It does not hold a
 * slot against a new star: Customize lists only the card's rows, so nothing
 * could unstar it.
 * @param {string[]} [rowKeys] keys of the rows the card has now
 * @returns {{ stars: Record<string, string[]>, error: string }}
 */
export function toggleStar(stars, providerId, key, rowKeys) {
  const id = clean(providerId, 180).trim();
  const metric = clean(key, 180).trim();
  const current = Object.assign({}, stars && typeof stars === "object" ? stars : {});
  if (!id || !metric) return { stars: current, error: "" };
  let list = Array.isArray(current[id]) ? current[id].slice() : [];
  const idx = list.indexOf(metric);
  if (idx >= 0) {
    list.splice(idx, 1);
    // Unstarring the last metric keeps an empty list rather than dropping the
    // provider: "off the menu bar on purpose", which `seedStars` leaves alone,
    // unlike a provider that never had an entry.
    current[id] = list;
    return { stars: current, error: "" };
  }
  if (list.length >= MAX_STARS_PER_PROVIDER && Array.isArray(rowKeys)) {
    list = list.filter((stored) => rowKeys.indexOf(stored) >= 0);
  }
  if (list.length >= MAX_STARS_PER_PROVIDER) {
    return { stars: current, error: "Up to 2 stars per provider" };
  }
  list.push(metric);
  current[id] = list;
  return { stars: current, error: "" };
}

export function isStarred(stars, providerId, key) {
  const list = stars && stars[providerId];
  return Array.isArray(list) && list.indexOf(key) >= 0;
}

/** Payload the host paints the menu-bar strip from. */
export function stripCommand(layout, cards) {
  const visible = applyCardLayout(cards || [], layout || emptyLayout());
  const order = visible.map((card) => card.id);
  const source = layout && layout.stars ? layout.stars : {};
  const stars = {};
  if (visible.length) {
    for (const card of visible) {
      if (!Array.isArray(source[card.id])) continue;
      const wanted = source[card.id];
      const keys = [];
      for (const row of card.rows || []) {
        const key = rowKey(row);
        if (wanted.indexOf(key) >= 0 && keys.indexOf(key) < 0) keys.push(key);
      }
      for (const key of wanted) {
        if (keys.indexOf(key) < 0) keys.push(key);
      }
      // Keep an explicit empty list as a tombstone so the host does not treat
      // an all-unstarred layout as first-launch defaults (src/tray/strip.rs).
      stars[card.id] = keys.slice(0, MAX_STARS_PER_PROVIDER);
    }
  } else {
    for (const id of Object.keys(source)) stars[id] = source[id];
  }
  // The macOS Quattro chip leaves out the metrics hidden here, like the native tab.
  const hiddenRows = {};
  for (const card of cards || []) {
    const keys = hiddenMetricKeys(card, layout || emptyLayout());
    if (keys.length) hiddenRows[card.id] = keys;
  }
  // The menu bar's percentages follow the popover's Used/Left reading.
  return {
    style: "bars",
    stars,
    order,
    show_as: normalizeShowAs(layout && layout.showAs),
    hidden_rows: hiddenRows,
  };
}

function cleanIdList(list) {
  const out = [];
  if (!Array.isArray(list)) return out;
  for (let i = 0; i < list.length && i < 96; i++) {
    const id = clean(list[i], 180).trim();
    if (id && out.indexOf(id) < 0) out.push(id);
  }
  return out;
}

function copyFlagMap(source, dest) {
  if (!source || typeof source !== "object" || Array.isArray(source)) return;
  for (const key of Object.keys(source)) {
    if (source[key] === true) dest[clean(key, 180).trim()] = true;
  }
}

/** @returns {Layout} */
export function normalizeLayout(raw) {
  const layout = emptyLayout();
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) return layout;
  layout.alwaysShowPace = raw.alwaysShowPace === true;
  layout.layoutMenu = raw.layoutMenu === true || raw.classicLayoutMenu === true;
  layout.groupAccounts = raw.groupAccounts !== false;
  layout.gaugeMeters = raw.gaugeMeters === true;
  layout.gaugeNumbers = raw.gaugeNumbers === true;
  layout.gaugeDensity = normalizeGaugeDensity(raw.gaugeDensity);
  layout.usageGoal = raw.usageGoal === true;
  layout.cardOrder = cleanIdList(raw.cardOrder);
  copyFlagMap(raw.collapsed, layout.collapsed);
  layout.timeFormat = normalizeTimeFormat(raw.timeFormat);
  layout.hideExtras = raw.hideExtras === true;
  layout.hintDismissed = raw.hintDismissed === true;
  layout.language = lang(raw.language);
  layout.popoverStyle = raw.popoverStyle === "native" || raw.popoverStyle === "glass" ? "native" : "classic";
  layout.seeded = raw.seeded === true;
  layout.resetTimes = normalizeResetTimes(raw.resetTimes);
  layout.showAs = normalizeShowAs(raw.showAs);
  layout.stars = normalizeStars(raw.stars);
  layout.stripStyle = "bars";
  layout.theme = normalizeTheme(raw.theme);
  layout.accountTab = normalizeAccountTab(raw.accountTab);
  if (raw.rows && typeof raw.rows === "object" && !Array.isArray(raw.rows)) {
    for (const id of Object.keys(raw.rows)) {
      const prefs = raw.rows[id];
      if (!prefs || typeof prefs !== "object") continue;
      const key = clean(id, 180).trim();
      if (!key) continue;
      const off = {};
      if (prefs.off && typeof prefs.off === "object" && !Array.isArray(prefs.off)) {
        for (const rowKey of Object.keys(prefs.off)) {
          if (prefs.off[rowKey] !== true) continue;
          const cleanKey = clean(rowKey, 180).trim();
          if (cleanKey) off[canonicalStoredRowKey(key, cleanKey)] = true;
        }
      }
      layout.rows[key] = {
        always: normalizeStoredRowKeys(key, prefs.always),
        demand: normalizeStoredRowKeys(key, prefs.demand),
        off,
      };
    }
  }
  return layout;
}

export function memoryStorage(seed) {
  const map = new Map();
  if (seed && typeof seed === "object") {
    for (const key of Object.keys(seed)) map.set(key, String(seed[key]));
  }
  return {
    getItem(key) {
      return map.has(key) ? map.get(key) : null;
    },
    setItem(key, value) {
      map.set(String(key), String(value));
    },
    removeItem(key) {
      map.delete(String(key));
    },
  };
}

/** @returns {Layout} */
export function loadLayout(storage) {
  try {
    const raw = storage && storage.getItem ? storage.getItem(LAYOUT_KEY) : null;
    if (!raw) return emptyLayout();
    return normalizeLayout(JSON.parse(raw));
  } catch {
    return emptyLayout();
  }
}

export function saveLayout(storage, layout) {
  if (!storage || typeof storage.setItem !== "function") return;
  storage.setItem(LAYOUT_KEY, JSON.stringify(normalizeLayout(layout)));
}

/** The provider a card id belongs to: `antigravity@3f2a` is an account of `antigravity`. */
export function providerOf(id) {
  const at = id.indexOf("@");
  return at < 0 ? id : id.slice(0, at);
}

/**
 * Dashboard groups for the active layout. Stock default and Native always group
 * multi-account providers; Classic Layout menu presets can separate accounts.
 * @param {import("./lib/types").Card[]} cards
 * @param {Layout} layout
 * @param {import("./lib/types").ProviderStatus[]} providers
 * @param {string} [locale]
 * @returns {{ id: string, cards: import("./lib/types").Card[], name: string }[]}
 */
export function dashboardGroups(cards, layout, providers, locale) {
  const groups = providerGroups(cards);
  const named = groups.map((group) => ({ ...group, name: groupDisplayName(group, providers) }));
  if (!layoutMenuActive(layout) || layout.groupAccounts !== false) return named;
  const owner = new Map(named.flatMap((group) => group.cards.map((card) => [card.id, group])));
  return (cards || []).filter((card) => card && card.id).map((card) => {
    const group = owner.get(card.id);
    return {
      id: card.id,
      cards: [card],
      name: group.cards.length > 1 ? `${group.name} · ${accountLabel(card, group.name, locale)}` : card.title,
    };
  });
}

const UNAVAILABLE_SEPARATOR = " — ";
const UNAVAILABLE_BACK = "back ";

function unavailableModel(line) {
  const at = line.indexOf(UNAVAILABLE_SEPARATOR);
  const model = at < 0 ? line : line.slice(0, at);
  const rest = at < 0 ? "" : line.slice(at + UNAVAILABLE_SEPARATOR.length);
  const back = rest.startsWith(UNAVAILABLE_BACK) ? rest.slice(UNAVAILABLE_BACK.length) : "";
  return { model, back: back.replace(/^0[dh] /, "") };
}

/**
 * A text row that the condensed-numbers preset draws as an indicator cell:
 * one-line Credits balance, Codex Unavailable models, and single-line "Not reported" rows.
 * @returns {{ label: string, figure: string, note: string, tone: "neutral" | "red" | "muted", lines: string[] } | null}
 */
export function textIndicatorCell(row) {
  if (!row || (row.kind !== "block" && row.kind !== "text")) return null;
  const lines = row.kind === "block" ? row.body || [] : [row.value];
  if (row.label === "Credits" && lines.length === 1) {
    return { label: row.label, figure: lines[0], note: "", tone: "neutral", lines };
  }
  if (lines.length === 1 && String(lines[0] || "").trim().toLowerCase() === "not reported") {
    const rawLabel = String(row.label || "").trim();
    const stripped = rawLabel.replace(/^codex\s+/i, "");
    const shortLabel = stripped ? stripped.charAt(0).toUpperCase() + stripped.slice(1) : rawLabel;
    return { label: shortLabel, figure: "—", note: "Not reported", tone: "muted", lines: [String(lines[0]).trim()] };
  }
  if (row.label !== "Unavailable" || lines.length === 0) return null;
  const first = unavailableModel(lines[0]);
  const note = lines.length > 1 ? `${first.model} +${lines.length - 1}` : first.model;
  return { label: row.label, figure: first.back || "—", note, tone: "red", lines };
}

/**
 * The dashboard's cards grouped by provider, in the order each provider's
 * first card appears: a provider with several accounts becomes one group the
 * dashboards render as one card with a tab per account, and a card whose
 * provider is not in the catalog (a custom provider) is a group of one.
 * @param {import("./lib/types").Card[]} cards the ordered visible list
 * @returns {{ id: string, cards: import("./lib/types").Card[] }[]} one group per provider
 */
export function providerGroups(cards) {
  const groups = [];
  const byProvider = new Map();
  for (const card of Array.isArray(cards) ? cards : []) {
    if (!card || !card.id) continue;
    const id = providerOf(card.id);
    if (!byProvider.has(id)) {
      const group = { id, cards: [] };
      byProvider.set(id, group);
      groups.push(group);
    }
    byProvider.get(id).cards.push(card);
  }
  return groups;
}

/**
 * The card order to save after dragging a grouped dashboard: each group id
 * in the new order expands to its own cards in their relative order, so the
 * accounts of a provider stay together wherever it lands.
 * @param {{ id: string, cards: import("./lib/types").Card[] }[]} groups
 * @param {string[]} groupIds the groups' ids in the new order
 * @returns {string[]} the card ids
 */
export function expandGroupOrder(groups, groupIds) {
  const list = Array.isArray(groups) ? groups : [];
  const byId = new Map(list.map((group) => [String(group && group.id), group]));
  const ids = [];
  const seen = new Set();
  for (const id of Array.isArray(groupIds) ? groupIds : []) {
    const group = byId.get(String(id));
    if (!group) continue;
    for (const card of group.cards) {
      if (card && card.id && !seen.has(card.id)) {
        seen.add(card.id);
        ids.push(card.id);
      }
    }
  }
  // Groups the drag order left out keep their cards at the end, so a drop
  // never loses an account from `cardOrder`.
  for (const group of list) {
    for (const card of group.cards) {
      if (card && card.id && !seen.has(card.id)) {
        seen.add(card.id);
        ids.push(card.id);
      }
    }
  }
  return ids;
}

/**
 * Reorder the cards within a single provider group without moving that group relative to others.
 * Returns the full expanded card order across `groups`; omitted cards stay at the end of the group.
 * @param {Array<{id: string, cards: Array<{id: string}>}>} groups the visible groups in dashboard order
 * @param {string} groupId the provider group whose accounts were reordered
 * @param {string[]} cardIds the group's account card ids in their new order
 * @returns {string[]} the full card order
 */
export function reorderGroupAccounts(groups, groupId, cardIds) {
  const list = Array.isArray(groups) ? groups : [];
  const targetId = String(groupId);
  const nextIds = Array.isArray(cardIds) ? cardIds.map(String) : [];
  const updated = list.map((group) => {
    if (String(group && group.id) !== targetId) return group;
    const byId = new Map((group.cards || []).map((card) => [String(card && card.id), card]));
    const cards = [];
    const seen = new Set();
    for (const id of nextIds) {
      const card = byId.get(id);
      if (card && !seen.has(id)) {
        seen.add(id);
        cards.push(card);
      }
    }
    for (const card of group.cards || []) {
      const id = String(card && card.id);
      if (card && !seen.has(id)) {
        seen.add(id);
        cards.push(card);
      }
    }
    return { ...group, cards };
  });
  return expandGroupOrder(updated, updated.map((group) => String(group && group.id)));
}

/**
 * The account a provider's card shows: the remembered choice in
 * `layout.accountTab`, when it still names one of the provider's cards;
 * else the payload's primary, when it is one of them (the host's main entry
 * is the account the selection pointed at before tabs existed); else the
 * first card (a tab with no value, or one whose account is gone, never
 * blanks the card).
 * @param {import("./lib/types").Card[]} cards the provider's cards, in dashboard order
 * @param {import("./lib/types").Layout} layout
 * @param {string} providerId
 * @param {string} [primary] the payload's primary card id
 * @returns {string} the card id
 */
export function activeAccountTab(cards, layout, providerId, primary) {
  const ids = (Array.isArray(cards) ? cards : []).map((card) => String(card && card.id)).filter(Boolean);
  if (ids.length === 0) return "";
  const remembered = layout && layout.accountTab ? layout.accountTab[String(providerId)] : "";
  if (ids.indexOf(remembered) >= 0) return remembered;
  const fallback = String(primary || "");
  if (fallback !== "" && ids.indexOf(fallback) >= 0) return fallback;
  return ids[0];
}

/**
 * Display name for a provider group header: the catalog's name when present,
 * otherwise the first card's title with any `" · <account>"` suffix stripped
 * (so grouped `[[custom]]` sources like `custom:gemini@personal` titled
 * `"Gemini · personal"` show `"Gemini"` as the category header).
 * @param {{ id: string, cards: import("./lib/types").Card[] }} group
 * @param {import("./lib/types").ProviderCatalogRow[]} [providers]
 * @returns {string}
 */
export function groupDisplayName(group, providers) {
  const fromCatalog = Array.isArray(providers)
    ? providers.find((provider) => provider && provider.id === group.id)?.name
    : undefined;
  if (fromCatalog) return fromCatalog;
  const first = Array.isArray(group?.cards) ? group.cards[0] : null;
  const title = String((first && first.title) || "");
  const id = String((first && first.id) || "");
  const at = id.indexOf("@");
  if (at >= 0) {
    const suffix = id.slice(at + 1).trim();
    const tail = ` · ${suffix}`;
    if (suffix && title.endsWith(tail)) {
      const base = title.slice(0, -tail.length).trim();
      if (base) return base;
    }
  }
  return title;
}

/**
 * The account's tab label. A title of `"<providerName> · <label>"` loses its
 * prefix ("Claude · work" → "work"); an id with an account suffix uses it
 * ("openai@work" → "work"); the default account has no suffix, so it reads
 * the catalog's word for that.
 * @param {{ id: string, title: string }} card
 * @param {string} providerName the provider's display name
 * @param {string} [locale]
 * @returns {string}
 */
export function accountLabel(card, providerName, locale) {
  const name = String(providerName || "");
  const title = String((card && card.title) || "");
  const prefix = `${name} · `;
  if (name && title.startsWith(prefix)) {
    const rest = title.slice(prefix.length).trim();
    if (rest) return rest;
  }
  const id = String((card && card.id) || "");
  const at = id.indexOf("@");
  const suffix = at >= 0 ? id.slice(at + 1).trim() : "";
  return suffix || m.default_account({}, { locale: lang(locale) });
}

/** "1 metric" / "6 metrics", in the layout's language. */
export function metricsCountText(count, locale) {
  const total = Number(count) || 0;
  return `${total} ${total === 1 ? m.metric_singular({}, { locale: lang(locale) }) : m.metric_plural({}, { locale: lang(locale) })}`;
}

/**
 * The list row's subtitle for a provider with several accounts: the account
 * labels joined by ", ", then the provider's total metric count
 * ("Default, work · 6 metrics").
 * @param {{ id: string, title: string }[]} cards the provider's accounts
 * @param {number} total the provider's total metric count
 * @param {string} providerName
 * @param {string} [locale]
 * @returns {string}
 */
export function multiAccountSubtitle(cards, total, providerName, locale) {
  const list = Array.isArray(cards) ? cards : [];
  const labels = list.map((card) => accountLabel(card, providerName, locale));
  return `${labels.join(", ")} · ${metricsCountText(total, locale)}`;
}

/**
 * What the list row's "+" does: nothing (the provider is off, or the
 * catalog offers no account kinds), the one kind's `add-account` directly,
 * or a menu with one item per kind.
 * @param {{ enabled: boolean, addAccounts: string[] }} row
 * @returns {null | { kind: "direct", value: string } | { kind: "menu", value: string[] }}
 */
export function addAccountDecision(row) {
  const kinds = row && Array.isArray(row.addAccounts) ? row.addAccounts.map(String) : [];
  if (!row || row.enabled !== true || kinds.length === 0) return null;
  if (kinds.length === 1) return { kind: "direct", value: kinds[0] };
  return { kind: "menu", value: kinds.slice() };
}

/**
 * Reconcile the stored layout with the ids a payload carries.
 *
 * Settings outlive a payload that lacks their id: a provider switched off, or
 * an account whose entry is gone for a while, keeps its place, stars, rows and
 * flags for when it returns. An id seen for the first time takes over the place
 * and settings of its sole absent sibling — another id of the same provider —
 * instead of starting over at the end. More than one absent sibling is
 * ambiguous, so those settings stay separate. Antigravity is why: its entry is `antigravity`
 * without a live `agy` status-line session and `antigravity@<account>` with
 * one, so every reboot switches it, and pruning the absent id reset the card's
 * place and stars on each switch (#452). The settings move rather than copy,
 * so the two forms never diverge.
 * @returns {Layout}
 */
export function syncLayout(layout, cardIds) {
  const ids = Array.isArray(cardIds) ? cardIds.filter(Boolean) : [];
  const present = new Set(ids);
  const order = (layout.cardOrder || []).filter(Boolean);
  const collapsed = {};
  const rows = Object.assign({}, layout.rows || {});
  const stars = {};
  for (const id of Object.keys(layout.collapsed || {})) {
    if (layout.collapsed[id]) collapsed[id] = true;
  }
  const starSource = layout.stars && typeof layout.stars === "object" ? layout.stars : {};
  for (const id of Object.keys(starSource)) {
    if (Array.isArray(starSource[id])) stars[id] = starSource[id].slice(0, MAX_STARS_PER_PROVIDER);
  }
  for (const id of ids) {
    if (order.indexOf(id) >= 0) continue;
    const siblings = order.filter((other) => other !== id && !present.has(other) && providerOf(other) === providerOf(id));
    if (siblings.length !== 1) {
      order.push(id);
      continue;
    }
    const [sibling] = siblings;
    order[order.indexOf(sibling)] = id;
    for (const settings of [collapsed, rows, stars]) {
      if (Object.prototype.hasOwnProperty.call(settings, sibling)) {
        settings[id] = settings[sibling];
        delete settings[sibling];
      }
    }
  }
  return {
    alwaysShowPace: layout.alwaysShowPace === true,
    layoutMenu: layout.layoutMenu === true,
    groupAccounts: layout.groupAccounts !== false,
    gaugeMeters: layout.gaugeMeters === true,
    gaugeNumbers: layout.gaugeNumbers === true,
    gaugeDensity: normalizeGaugeDensity(layout.gaugeDensity),
    usageGoal: layout.usageGoal === true,
    cardOrder: order,
    collapsed,
    hideExtras: layout.hideExtras === true,
    hintDismissed: layout.hintDismissed === true,
    language: lang(layout.language),
    popoverStyle: layout.popoverStyle === "native" || layout.popoverStyle === "glass" ? "native" : "classic",
    resetTimes: normalizeResetTimes(layout.resetTimes),
    seeded: layout.seeded === true,
    rows,
    showAs: normalizeShowAs(layout.showAs),
    stars,
    stripStyle: "bars",
    theme: normalizeTheme(layout.theme),
    timeFormat: normalizeTimeFormat(layout.timeFormat),
    accountTab: Object.assign({}, layout.accountTab || {}),
  };
}

export function metricCount(card) {
  const rows = card && Array.isArray(card.rows) ? card.rows : [];
  let count = 0;
  for (const row of rows) {
    if (row && row.kind === "metric") count += 1;
  }
  return count;
}

// Indexes of one-line (non-metric) rows sitting directly under another
// one-line row, so the UI can tighten the gap between them.
export function condensedTextRowIndexes(rows) {
  if (!Array.isArray(rows)) return [];
  const out = [];
  for (let i = 1; i < rows.length; i++) {
    const row = rows[i];
    const prev = rows[i - 1];
    if (!row || !prev) continue;
    if (row.kind !== "metric" && prev.kind !== "metric") out.push(i);
  }
  return out;
}

/** @returns {Card[]} */
export function orderedCards(cards, layout) {
  const list = Array.isArray(cards) ? cards : [];
  const byId = new Map();
  for (const card of list) byId.set(card.id, card);
  const seen = new Set();
  const ordered = [];
  for (const id of layout.cardOrder || []) {
    const card = byId.get(id);
    if (card) {
      ordered.push(card);
      seen.add(id);
    }
  }
  for (const card of list) {
    if (!seen.has(card.id)) ordered.push(card);
  }
  return ordered;
}

/** @returns {Card[]} */
export function applyCardLayout(cards, layout) {
  return orderedCards(cards, layout);
}

export function moveCardBefore(order, draggedId, beforeId) {
  const from = Array.isArray(order) ? order.slice() : [];
  const drag = String(draggedId || "");
  if (!drag) return from;
  const next = from.filter((id) => id !== drag);
  if (!beforeId) {
    next.push(drag);
    return next;
  }
  const idx = next.indexOf(String(beforeId));
  if (idx < 0) next.push(drag);
  else next.splice(idx, 0, drag);
  return next;
}

export function nudgeCard(order, id, dir) {
  const next = Array.isArray(order) ? order.slice() : [];
  const idx = next.indexOf(id);
  const j = idx + (Number(dir) || 0);
  if (idx < 0 || j < 0 || j >= next.length) return next;
  const tmp = next[idx];
  next[idx] = next[j];
  next[j] = tmp;
  return next;
}

export function mergeVisibleOrder(fullOrder, visibleOrder) {
  const vis = Array.isArray(visibleOrder) ? visibleOrder.filter(Boolean) : [];
  const seen = new Set(vis);
  const next = vis.slice();
  for (const id of fullOrder || []) {
    if (!seen.has(id)) {
      next.push(id);
      seen.add(id);
    }
  }
  return next;
}

// Runs once, on the first payload that carries entries. A host error (no
// entries) is not a first launch. It only marks the layout seeded, so the
// dashboard's welcome hint can show; which providers are visible is the
// provider's `enabled` in config.toml, and the list's switch is the only one.
/** @returns {Layout} */
export function seedLayout(layout, entries) {
  const list = Array.isArray(entries) ? entries.filter((e) => e && typeof e === "object" && e.id) : [];
  if (!layout || layout.seeded === true || list.length === 0) return layout;
  return Object.assign({}, layout, { seeded: true });
}

/**
 * One row of the single provider list (Customize and Settings → Providers
 * share it): a catalog provider with its cards in the dashboard's order, or
 * a card whose provider is not in the catalog — a custom provider — which
 * stands alone, keeps the card's place and has no switch (it toggles in
 * config.toml).
 * @param {import("./lib/types").ProviderInfo[]} providers
 * @param {import("./lib/types").Card[]} cards
 * @param {import("./lib/types").Layout} layout
 * @returns {{ enabled: import("./lib/types").ProviderListRow[], disabled: import("./lib/types").ProviderListRow[] }}
 */
export function providerListRows(providers, cards, layout) {
  const catalog = new Map();
  for (const provider of Array.isArray(providers) ? providers : []) catalog.set(String(provider.id), provider);
  // First-card order: grouped in the order `orderedCards` sees the cards.
  const grouped = new Map();
  for (const card of orderedCards(cards, layout)) {
    const id = providerOf(card.id);
    const list = grouped.get(id) || [];
    list.push(card);
    grouped.set(id, list);
  }
  const toRow = (provider, id, list) => ({
    id,
    name: provider ? provider.name : list[0].title,
    icon: provider ? providerIconId(provider.id) : list[0].icon,
    enabled: provider ? provider.enabled === true : true,
    switchable: provider ? true : false,
    state: provider ? providerState(provider) : "",
    signIn: provider ? provider.signIn : "",
    action: provider ? provider.action : "",
    signInAccount: provider ? provider.signInAccount || "" : "",
    signInIssuer: provider ? provider.signInIssuer || "" : "",
    keyLabel: provider ? provider.keyLabel || "" : "",
    keyNote: provider ? provider.keyNote || "" : "",
    addAccounts: provider ? provider.addAccounts : [],
    cards: list.map((card) => ({ id: card.id, title: card.title, metrics: metricCount(card) })),
    metrics: list.reduce((total, card) => total + metricCount(card), 0),
  });
  const enabled = [];
  for (const [id, list] of grouped) {
    const provider = catalog.get(id);
    if (provider && !provider.enabled) continue; // its row lives in the disabled block
    enabled.push(toRow(provider, id, list));
  }
  // Enabled without a card on screen (just turned on, or a missing report
  // entry) trails the block, in the catalog's order.
  for (const provider of Array.isArray(providers) ? providers : []) {
    if (provider.enabled && !grouped.has(provider.id)) enabled.push(toRow(provider, provider.id, []));
  }
  const disabled = [];
  for (const provider of Array.isArray(providers) ? providers : []) {
    if (!provider.enabled) disabled.push(toRow(provider, provider.id, grouped.get(provider.id) || []));
  }
  return { enabled, disabled };
}

/**
 * The card order to save after dragging one row of the enabled block: every
 * card of the dragged row moves together, in its own relative order, to the
 * row it landed on, and every card outside the block (a switched-off
 * provider's) keeps its relative place after them, as `mergeVisibleOrder`.
 * @param {string[]} cardOrder the stored order
 * @param {import("./lib/types").ProviderListRow[]} rows the enabled rows, before the move
 * @param {string[]} rowIds the enabled row ids, after the move
 * @returns {string[]}
 */
export function reorderProviderRows(cardOrder, rows, rowIds) {
  const byId = new Map();
  for (const row of Array.isArray(rows) ? rows : []) {
    byId.set(String(row && row.id), (row && Array.isArray(row.cards) ? row.cards : []).map((card) => String(card && card.id)).filter(Boolean));
  }
  const visible = [];
  for (const id of Array.isArray(rowIds) ? rowIds : []) {
    for (const cardId of byId.get(String(id)) || []) if (visible.indexOf(cardId) < 0) visible.push(cardId);
  }
  return mergeVisibleOrder(Array.isArray(cardOrder) ? cardOrder : [], visible);
}

/**
 * Give every provider without a stars entry its default stars, from projected
 * cards (metric keys). Filling the map only while it was empty — on first
 * launch — left a provider switched on later, or one whose entry `syncLayout`
 * pruned while its id was missing from a payload (Antigravity switches between
 * `antigravity` and `antigravity@<account>`), off the menu bar for good
 * (#437). An empty list is the user's own "off" and is left alone.
 */
export function seedStars(layout, cards) {
  if (!layout) return layout;
  const current = layout.stars && typeof layout.stars === "object" ? layout.stars : {};
  const defaults = defaultStars(cards);
  const missing = Object.keys(defaults).filter((id) => !Array.isArray(current[id]));
  if (!missing.length) return layout;
  const stars = Object.assign({}, current);
  for (const id of missing) stars[id] = defaults[id];
  return Object.assign({}, layout, { stars });
}

// What a fresh host payload does to the stored layout. A payload without
// entries (the host's placeholder before the first report, or a host error)
// must leave the layout alone: syncing against an empty id list would wipe
// every remembered order and row preference.
/** @returns {Layout} */
export function absorbPayload(layout, entries) {
  const list = Array.isArray(entries) ? entries : [];
  if (list.length === 0) return layout;
  const ids = list.map((entry) => entry && entry.id).filter(Boolean);
  return syncLayout(seedLayout(layout, list), ids);
}

export function hintPending(layout) {
  return !!layout && layout.seeded === true && layout.hintDismissed !== true;
}

/** @returns {RowPrefs} */
export function defaultRowPrefs(rows) {
  const always = [];
  const demand = [];
  let metrics = 0;
  for (const row of rows || []) {
    const key = rowKey(row);
    if (row.kind === "metric" && metrics < COLLAPSED_METRIC_CAP) {
      always.push(key);
      metrics += 1;
    } else {
      demand.push(key);
    }
  }
  return { always, demand, off: {} };
}

function hasStoredPrefs(prefs) {
  if (!prefs || typeof prefs !== "object") return false;
  if (Array.isArray(prefs.always) && prefs.always.length) return true;
  if (Array.isArray(prefs.demand) && prefs.demand.length) return true;
  if (prefs.off && Object.keys(prefs.off).length) return true;
  return false;
}

/** @returns {RowPrefs} */
export function mergeRowPrefs(rows, prefs, opts) {
  const hideExtras = !!(opts && opts.hideExtras);
  const def = defaultRowPrefs(rows);
  const known = new Set((rows || []).map(rowKey));
  const off = {};
  const stored = hasStoredPrefs(prefs);
  if (stored) copyFlagMap(prefs.off, off);
  if (hideExtras && !stored) {
    for (const row of rows || []) {
      if (row.kind !== "metric") off[rowKey(row)] = true;
    }
  }
  if (!stored) {
    return {
      always: def.always.filter((key) => !off[key]),
      demand: def.demand.filter((key) => !off[key]),
      off,
    };
  }
  const always = [];
  const demand = [];
  const seen = new Set();
  for (const key of prefs.always || []) {
    if (known.has(key) && !seen.has(key)) {
      always.push(key);
      seen.add(key);
    }
  }
  for (const key of prefs.demand || []) {
    if (known.has(key) && !seen.has(key)) {
      demand.push(key);
      seen.add(key);
    }
  }
  for (const key of def.always.concat(def.demand)) {
    if (!seen.has(key) && known.has(key)) {
      if (def.always.indexOf(key) >= 0) always.push(key);
      else demand.push(key);
      seen.add(key);
    }
  }
  return { always, demand, off };
}

/** @returns {RowPrefs} */
export function prefsForCard(card, layout) {
  return mergeRowPrefs(card.rows || [], layout.rows && layout.rows[card.id], {
    hideExtras: layout.hideExtras,
  });
}

/** @returns {Row[]} */
export function visibleRowsFor(card, opts) {
  const rows = card.rows || [];
  const byKey = new Map();
  for (const row of rows) byKey.set(rowKey(row), row);
  const prefs = mergeRowPrefs(rows, opts && opts.prefs, { hideExtras: opts && opts.hideExtras });
  const keys = opts && opts.collapsed ? prefs.always : prefs.always.concat(prefs.demand);
  const out = [];
  for (const key of keys) {
    if (prefs.off && prefs.off[key]) continue;
    const row = byKey.get(key);
    if (row) out.push(row);
  }
  return out;
}

/**
 * Keys of the card's metric rows switched off in Customize. A hidden metric
 * does not count toward the provider's headline percentage: the native tab
 * and, through `stripCommand`, the macOS menu bar's Quattro chip both skip it.
 * @returns {string[]}
 */
export function hiddenMetricKeys(card, layout) {
  const off = prefsForCard(card, layout).off || {};
  return (card.rows || [])
    .filter((row) => row.kind === "metric" && off[rowKey(row)])
    .map(rowKey);
}

export function cardHasExtras(card, hideExtras, prefs) {
  const merged = mergeRowPrefs(card.rows || [], prefs, { hideExtras });
  return merged.demand.some((key) => !merged.off[key]);
}

/** Toggle a row on/off without moving it between Always / On Demand. */
export function setRowEnabled(prefs, key, enabled) {
  const next = {
    always: (prefs.always || []).slice(),
    demand: (prefs.demand || []).slice(),
    off: Object.assign({}, prefs.off || {}),
  };
  if (enabled) {
    delete next.off[key];
    if (next.always.indexOf(key) < 0 && next.demand.indexOf(key) < 0) {
      next.demand.push(key);
    }
  } else {
    next.off[key] = true;
  }
  return next;
}

/** @returns {RowPrefs} */
export function moveRowToList(prefs, key, list, beforeKey) {
  const next = {
    always: (prefs.always || []).filter((item) => item !== key),
    demand: (prefs.demand || []).filter((item) => item !== key),
    off: Object.assign({}, prefs.off || {}),
  };
  delete next.off[key];
  const target = list === "always" ? next.always : next.demand;
  if (!beforeKey) target.push(key);
  else {
    const idx = target.indexOf(beforeKey);
    if (idx < 0) target.push(key);
    else target.splice(idx, 0, key);
  }
  return next;
}

function vendorSlug(entryId) {
  return String(entryId || "").split("@")[0].toLowerCase();
}

const ICON_ALIAS = { supergrok: "grok" };

/** OpenUsage-style Status / Dashboard / Usage links. Cap three; only http(s). */
const PROVIDER_LINKS = {
  anthropic: [
    ["Status", "https://status.anthropic.com/", "status"],
    ["Dashboard", "https://claude.ai/settings/usage", "account"],
  ],
  openai: [
    ["Status", "https://status.openai.com/", "status"],
    ["Dashboard", "https://chatgpt.com/codex/settings/usage", "account"],
  ],
  cursor: [
    ["Status", "https://status.cursor.com/", "status"],
    ["Dashboard", "https://www.cursor.com/dashboard", "account"],
  ],
  copilot: [
    ["Status", "https://www.githubstatus.com/", "status"],
    ["Dashboard", "https://github.com/settings/billing", "account"],
  ],
  openrouter: [
    ["Activity", "https://openrouter.ai/activity", "account"],
    ["Credits", "https://openrouter.ai/settings/credits", "extra"],
  ],
  zai: [
    ["Dashboard", "https://z.ai/manage-apikey/coding-plan/personal/my-plan", "account"],
    ["API Keys", "https://z.ai/manage-apikey/apikey-list", "extra"],
  ],
  grok: [["Usage", "https://grok.com/?_s=usage", "account"]],
  supergrok: [["Usage", "https://grok.com/?_s=usage", "account"]],
  anthropic_api: [["Dashboard", "https://console.anthropic.com/settings/usage", "account"]],
  deepseek: [["Usage", "https://platform.deepseek.com/usage", "account"]],
  kimi: [["Dashboard", "https://platform.moonshot.cn/console", "account"]],
  moonshot: [["Dashboard", "https://platform.moonshot.cn/console", "account"]],
};

/** @returns {{ label: string, url: string, role: "status" | "account" | "extra" }[]} */
export function providerLinks(entryId) {
  const rows = PROVIDER_LINKS[vendorSlug(entryId)] || [];
  const out = [];
  for (let i = 0; i < rows.length && out.length < 3; i++) {
    const label = String(rows[i][0] || "").trim();
    const url = String(rows[i][1] || "").trim();
    if (!label || !isHttpUrl(url)) continue;
    out.push({ label, url, role: rows[i][2] });
  }
  return out;
}

/**
 * Where a provider's pages sit in its unified header: the name opens the status
 * page, the plan label opens the account page, and any remaining page becomes
 * an icon button on the header line.
 * @returns {{ status: ReturnType<typeof providerLinks>[number] | null, account: ReturnType<typeof providerLinks>[number] | null, icons: ReturnType<typeof providerLinks> }}
 */
export function providerHeaderLinks(entryId, plan) {
  const links = providerLinks(entryId);
  const status = links.find((link) => link.role === "status") || null;
  const account = plan ? links.find((link) => link.role === "account") || null : null;
  const icons = links.filter((link) => link !== status && link !== account);
  return { status, account, icons };
}

export function isHttpUrl(value) {
  const url = String(value || "").trim();
  if (url.length < 8 || url.length > 2048) return false;
  if (/[\s\u0000-\u001f\u007f]/.test(url)) return false;
  return url.indexOf("https://") === 0 || url.indexOf("http://") === 0;
}

// Icon slug for a card: the vendor half of "vendor@account", with product
// aliases folded onto the shared icon.
export function providerIconId(entryId) {
  const slug = vendorSlug(entryId).trim();
  return ICON_ALIAS[slug] || slug;
}

// Two-letter avatar fallback when no icon exists for the provider.
export function initialsGlyph(title) {
  const text = String(title || "?").trim();
  return (text.length >= 2 ? text.slice(0, 2) : text.charAt(0) || "?").toUpperCase();
}

// The host attaches `sign_in` per entry from VendorId::sign_in_hint, so this
// file keeps no provider table: one that lived here disagreed with Rust for
// five of eight providers before it shipped, and a JS object cannot fail to
// compile when a provider is added.
function signInHint(entry) {
  const hint = entry && typeof entry === "object" ? entry.signIn : undefined;
  return (typeof hint === "string" && hint.trim()) || "Open TUI → Settings to sign in.";
}

function joinError(explained) {
  if (!explained || !explained.title) return "";
  if (!explained.hint) return explained.title;
  return explained.title + ". " + explained.hint;
}

// A path in a diagnostic is the actionable part ("not found at <path>"), so it
// stays; only the home prefix becomes `~`, which keeps the account name off the
// card. Rewriting the prefix instead of cutting the path to the next space
// matters: `Application Support` has one, and cutting there left
// "Support/Cursor/…" behind on macOS and dropped the whole path on Windows.
const HOME_PREFIX = /(?:[A-Za-z]:\\Users\\[^\\\s]+|\/(?:Users|home)\/[^/\s]+|\/root)(?=[\\/]|$|\s)/g;

function shortenDiagnostic(raw, locale) {
  let text = String(raw || "")
    .replace(/credentials error:\s*/ig, "")
    .replace(/network transport error:\s*/ig, "")
    .replace(/schema mismatch:\s*/ig, "")
    .replace(/HTTP \d+:\s*/g, "")
    .replace(HOME_PREFIX, "~")
    .replace(/\s{2,}/g, " ")
    .trim();
  text = text.replace(/^[A-Za-z0-9. _-]+:\s+/, "");
  // A bare path says where, never what went wrong: it is no diagnosis.
  if (/^~[\\/]\S*$/.test(text)) text = "";
  if (text === "") return m.no_details_given({}, { locale: lang(locale) });
  // The card wraps long hints, so keep the whole diagnosis; only a runaway
  // body (an HTML error page pasted into the message) is cut.
  if (text.length <= 400) return text;
  return text.slice(0, 399) + "…";
}

// Title + one-line hint for a raw vendor error, plus the one action the popover
// can offer (a host command) when there is one. Errors whose fix is a terminal
// command (sign-in) or waiting (429 backoff) carry no action.
/** @returns {ExplainedError} */
export function explainError(text, entry, locale, device) {
  const raw = clean(text, 1200);
  const options = { locale: lang(locale) };
  const refresh = { cmd: "refresh", label: m.refresh({}, options) };
  if (raw === "") return { title: "", hint: "" };
  // A device-code provider signs in from here: the card that has no login, or
  // whose login the provider refused, offers the sheet instead of a terminal.
  if (device && device.id && (!device.configured || SIGN_IN_TROUBLE.test(raw))) {
    return {
      title: device.configured ? m.sign_in_expired({}, options) : m.not_signed_in({}, options),
      hint: m.sign_in_to_track_usage({ account: device.account }, options),
      action: { cmd: "sign-in", id: device.id, label: m.provider_sign_in({}, options) },
    };
  }
  if (/no vendors enabled/i.test(raw)) {
    return { title: m.no_providers_enabled({}, options), hint: m.turn_one_on_in_customize({}, options), action: { cmd: "customize", label: m.customize({}, options) } };
  }
  if (/no API key/i.test(raw)) {
    // The popover takes the key itself (the key dialog); a host-wide error
    // names no provider, so it points at Customize, where the rows are.
    const id = typeof entry === "string" ? providerOf(entry) : entry && entry.id ? providerOf(entry.id) : "";
    return {
      title: m.no_api_key({}, options),
      hint: m.add_one_to_track_usage({}, options),
      action: id ? { cmd: "add-key", id, label: m.provider_add_key({}, options) } : { cmd: "customize", label: m.customize({}, options) },
    };
  }
  if (/no local server found|Antigravity must be running|no local language server/i.test(raw)) {
    return {
      title: m.antigravity_not_running({}, options),
      hint: m.antigravity_start_hint({}, options),
      action: refresh,
    };
  }
  if (/HTTP 429|rate limited|too many requests/i.test(raw)) {
    // The cache backs off after a 429 and says when it will retry; surface
    // that instead of inviting a manual Refresh the backoff would ignore.
    const retry = /next attempt in ([0-9]+[a-z]+(?: [0-9]+[a-z]+)?)/i.exec(raw);
    return {
      title: m.too_many_requests({}, options),
      hint: retry ? m.retrying_automatically_in({ duration: retry[1] }, options) : m.try_refresh_in_a_minute({}, options),
    };
  }
  if (/HTTP 401|HTTP 403|authentication rejected|not signed in|token refresh failed|re-auth|run `claude`|run `codex/i.test(raw)) {
    const hint = signInHint(entry);
    return {
      title: m.sign_in_expired({}, options),
      hint: hint === "Open TUI → Settings to sign in." ? m.open_tui_settings_to_sign_in({}, options) : hint,
    };
  }
  if (/HTTP 5\d\d|schema mismatch/i.test(raw)) {
    return { title: m.provider_is_unavailable({}, options), hint: m.try_refresh_in_a_bit({}, options), action: refresh };
  }
  if (/network transport|timed out|timeout|connection refused|dns|connect/i.test(raw)) {
    return { title: m.can_t_reach_the_server({}, options), hint: m.connection_retry_hint({}, options), action: refresh };
  }
  if (/io error/i.test(raw)) {
    return { title: m.couldn_t_read_local_files({}, options), hint: shortenDiagnostic(raw, locale), action: refresh };
  }
  if (/did not contain valid JSON/i.test(raw)) {
    return { title: m.couldn_t_read_usage_data({}, options), hint: m.error_recovery_hint({}, options), action: refresh };
  }
  return { title: m.couldn_t_update({}, options), hint: shortenDiagnostic(raw, locale) };
}

// A vendor's "Warning" text section (the cached-data note built from
// last_error in the Rust panels; Kimi labels its schema warning itself).
/**
 * The TUI panels append a "Resets" text section because their meter footnote
 * shows something else. Each popover meter already prints its own countdown
 * from `resetAt`, so that section only repeats a value on screen. It stays when
 * no meter in the card carries a reset stamp (a prepaid balance with an expiry).
 * @param {Row[]} rows
 */
function dropRedundantResetRows(rows) {
  const meterHasReset = rows.some((row) => row.kind === "metric" && row.resetAt);
  if (!meterHasReset) return;
  for (let i = rows.length - 1; i >= 0; i -= 1) {
    const row = rows[i];
    if (row.kind === "text" && row.label === "Resets") rows.splice(i, 1);
  }
}

function isWarningSection(section) {
  return section.type === "text" && (section.label === "Warning" || /schema drift/i.test(section.label));
}

// A login the provider refused, or one that is gone: what a sign-in fixes.
const SIGN_IN_TROUBLE = /HTTP 401|HTTP 403|authentication rejected|not signed in|no credentials|token refresh failed|re-auth|log in again|login is required|run `claude`|run `codex|run `kimi|auth nous login/i;

export function friendlyError(text, entry, locale) {
  return joinError(explainError(text, entry, locale));
}

// The key dialog's line for a key the provider refused. A rejection names the
// key: the error card's "sign-in expired" would send the user to a sign-in
// that a key-only provider does not have. Anything else reads as the card does.
export function keyCheckError(text, provider, locale) {
  const raw = clean(text, 300);
  if (raw === "") return "";
  if (/HTTP 401|HTTP 403|authentication rejected|unauthori[sz]ed|invalid[^.]*key/i.test(raw)) {
    return m.api_key_rejected({ provider }, { locale: lang(locale) });
  }
  return friendlyError(raw, null, locale);
}

export function nextUpdateLabel(payload, nowMs, locale) {
  const remaining = (Number(payload.nextRefreshAt) || 0) - (Number(nowMs) || 0);
  const options = { locale: lang(locale) };
  if (!(remaining > 0)) return m.updating({}, options);
  return m.next_update_in({ duration: formatDuration(remaining, locale) }, options);
}

// "just now", "5m ago", "2h ago", "3d ago".
export function formatAgo(milliseconds, locale) {
  const ms = Number(milliseconds) || 0;
  const options = { locale: lang(locale) };
  if (ms < 60_000) return m.just_now({}, options);
  const minutes = Math.floor(ms / 60_000);
  if (minutes < 60) return m.minutes_ago({ minutes }, options);
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return m.hours_ago({ hours }, options);
  return m.days_ago({ days: Math.floor(hours / 24) }, options);
}

// The Settings row under the update-mode picker.
export function updateStatusLabel(payload, nowMs, locale) {
  const update = payload && payload.update;
  const options = { locale: lang(locale) };
  if (!update) {
    const checkedAt = finiteNumber(payload && payload.updateCheckedAt);
    if (checkedAt === 0) return m.not_checked_yet({}, options);
    return m.up_to_date_checked({ ago: formatAgo((Number(nowMs) || 0) - checkedAt, locale) }, options);
  }
  const version = update.version ? "v" + String(update.version).replace(/^v/i, "") : "";
  switch (update.state) {
    case "checking":
      return m.checking({}, options);
    case "downloading":
      return m.downloading_update({ version: version || m.update_word({}, options) }, options);
    case "installing":
      return m.installing({}, options);
    case "failed":
      return update.error ? m.update_failed_with_error({ what: m.couldn_t_update({}, options), error: update.error }, options) : m.couldn_t_update({}, options);
    default:
      return m.update_available_status({ version: version || m.new_update({}, options) }, options);
  }
}

// What the dashboard banner and the update dialog offer for the host's update
// state: one table, so the two never disagree about what a click does. A
// release the host cannot install here (no build for this OS, read-only
// install directory) links its release page instead of a dead Install.
/** @returns {import("./lib/types").UpdateAction} */
export function updateAction(update, repository, locale) {
  const options = { locale: lang(locale) };
  switch (update && update.state) {
    case "checking":
      return { busy: true, cmd: "", label: m.checking({}, options), url: "" };
    case "downloading":
      return { busy: true, cmd: "", label: m.downloading({}, options), url: "" };
    case "installing":
      return { busy: true, cmd: "", label: m.installing({}, options), url: "" };
    case "failed":
      // The host reinstalls what it found, or checks again when it found nothing.
      return { busy: false, cmd: "install-update", label: m.try_again({}, options), url: "" };
    case "available":
      if (update.installable) return { busy: false, cmd: "install-update", label: m.install_update({}, options), url: "" };
      return { busy: false, cmd: "open-url", label: m.view_release_action({}, options), url: update.url || releasesPage(repository) };
    default:
      return { busy: false, cmd: "check-update", label: m.check_now({}, options), url: "" };
  }
}

function releasesPage(repository) {
  return repository ? repository + "/releases/latest" : "";
}

// The sentence under an update's title, in the banner and the dialog.
export function updateMessage(update, locale) {
  if (!update) return "";
  const options = { locale: lang(locale) };
  // Without a version the sentence names "the new version"; each language words that itself.
  const version = update.version ? "v" + String(update.version).replace(/^v/i, "") : "";
  switch (update.state) {
    case "checking":
      return m.looking_for_newer_release({}, options);
    case "downloading":
      return version ? m.downloading_update({ version }, options) : m.downloading_new_version({}, options);
    case "installing":
      return version ? m.installing_version({ version }, options) : m.installing_new_version({}, options);
    case "failed": {
      // With a version the install failed; without one, the check itself did.
      const what = update.version ? m.couldn_t_update({}, options) : m.couldnt_check({}, options);
      return update.error ? m.update_failed_with_error({ what, error: update.error }, options) : what + ".";
    }
    default:
      if (update.homebrew) return "brew upgrade --cask ai-usagebar";
      if (update.installable) return version ? m.ready_to_install({ version }, options) : m.new_version_ready({}, options);
      return version ? m.update_available_uninstallable({ version }, options) : m.new_version_uninstallable({}, options);
  }
}

// The banner's sentence. Progress (checking, downloading, installing, or the
// click that starts it) is the button's to say; repeating it in the sentence
// put the same "Updating…" twice on one card. While busy the sentence keeps
// naming the release, and a failure still explains itself here.
export function bannerMessage(update, locale) {
  if (!update) return "";
  const busy = update.state === "checking" || update.state === "downloading" || update.state === "installing";
  return updateMessage(busy ? Object.assign({}, update, { state: "available" }) : update, locale);
}

// The dashboard shows an update banner while the host has a release in hand.
// A check in flight, or a check that failed before finding one, belongs to the
// update dialog: neither is something to install.
export function updateBannerPending(payload) {
  const update = payload && payload.update;
  return !!update && update.state !== "checking" && !!update.version;
}

export function updateModeLabel(mode, locale) {
  const options = { locale: lang(locale) };
  switch (normalizeUpdateMode(mode)) {
    case "auto":
      return m.automatic({}, options);
    case "off":
      return m.off({}, options);
    default:
      return m.notify_me({}, options);
  }
}

// Labels for the native tray menu, in the popover's current language, so the host
// can draw its right-click menu matching the popover's Options items.
export function optionsMenuLabels(locale) {
  const options = { locale: lang(locale) };
  return {
    customize: m.customize({}, options),
    settings: m.settings({}, options),
    refresh: m.refresh({}, options),
    detect: m.detect_providers({}, options),
    openTui: m.open_tui({}, options),
    startAtLogin: m.start_at_login({}, options),
    checkForUpdates: m.check_for_updates({}, options),
    about: m.about({}, options),
    quit: m.quit({}, options),
  };
}

// Whitelist of the actions the native tray menu may trigger. A case or spacing
// variant, a non-string, or the empty string is not an action.
export function menuAction(action) {
  const allowed = ["customize", "settings", "about", "check-updates"];
  return typeof action === "string" && allowed.includes(action) ? action : "";
}

// Physical-key names for the shortcut recorder, keyed by `KeyboardEvent.code`.
const SHORTCUT_CODES = {
  Space: "Space",
  Enter: "Enter",
  Tab: "Tab",
  Backspace: "Backspace",
  Delete: "Delete",
  Insert: "Insert",
  Home: "Home",
  End: "End",
  PageUp: "PageUp",
  PageDown: "PageDown",
  ArrowUp: "Up",
  ArrowDown: "Down",
  ArrowLeft: "Left",
  ArrowRight: "Right",
  Minus: "-",
  Equal: "=",
  BracketLeft: "[",
  BracketRight: "]",
  Backslash: "\\",
  Semicolon: ";",
  Quote: "'",
  Comma: ",",
  Period: ".",
  Slash: "/",
  Backquote: "`",
};

function shortcutKeyName(code) {
  const text = String(code || "");
  let match = /^Key([A-Z])$/.exec(text);
  if (match) return match[1];
  match = /^Digit([0-9])$/.exec(text);
  if (match) return match[1];
  match = /^F([1-9]|1[0-9]|2[0-4])$/.exec(text);
  if (match) return "F" + match[1];
  return Object.prototype.hasOwnProperty.call(SHORTCUT_CODES, text) ? SHORTCUT_CODES[text] : null;
}

// Turns a keydown into the canonical "Ctrl+Shift+U" form the host registers,
// or null when the press is not a usable global shortcut: a modifier on its
// own, Escape, a key with no Ctrl/Alt/Win, or a key the host has no name for.
export function shortcutFromKeyEvent(event) {
  if (!event || typeof event !== "object") return null;
  if (!(event.ctrlKey || event.altKey || event.metaKey)) return null;
  if (event.key === "Escape" || event.code === "Escape") return null;
  const key = shortcutKeyName(event.code);
  if (!key) return null;
  const parts = [];
  if (event.ctrlKey) parts.push("Ctrl");
  if (event.altKey) parts.push("Alt");
  if (event.shiftKey) parts.push("Shift");
  if (event.metaKey) parts.push("Win");
  parts.push(key);
  return parts.join("+");
}

// Display-only spelling of a stored shortcut. macOS names the canonical `Win`
// and `Alt` modifiers "Cmd" and "Option"; the value itself stays "Win+U" so the
// host still registers it.
export function displayShortcut(value, os) {
  const text = String(value || "");
  if (os !== "macos") return text;
  return text
    .split("+")
    .map((part) => (part === "Win" ? "Cmd" : part === "Alt" ? "Option" : part))
    .join("+");
}

// The macOS popover's own chords: Cmd+, opens Settings and Cmd+1..9 pick a tab
// (a zero-based index). Command alone, so Ctrl, Option or Shift is a different
// chord. Digits match `code` so they survive other layouts (AZERTY's `&` is
// Digit1); the comma matches `key`, because its position moves between layouts.
export function popoverShortcut(event, os) {
  if (os !== "macos" || !event) return null;
  if (!event.metaKey || event.ctrlKey || event.altKey || event.shiftKey) return null;
  if (event.isComposing || event.repeat) return null;
  // Navigating away from a focused editor can discard an unsaved value.
  const active = event.target;
  if (active?.isContentEditable ||
      active?.closest?.('input, textarea, select, [role="textbox"], [role="combobox"]')) return null;
  if (event.key === ",") return "settings";
  const digit = /^Digit([1-9])$/.exec(event.code || "");
  return digit ? Number(digit[1]) - 1 : null;
}

// The digit that selects the tab at `index`; only ⌘1 to ⌘9 exist, and only on macOS.
export function tabShortcutDigit(index, os) {
  return os === "macos" && index >= 0 && index <= 8 ? String(index + 1) : "";
}

// Open Radix surfaces (and the shortcut recorder) own the keyboard; a hover
// tooltip is deliberately absent, since it never takes keys.
export const SHORTCUT_BLOCKERS = [
  '[data-slot="popover-content"][data-state="open"]',
  '[data-slot="dropdown-menu-content"][data-state="open"]',
  '[data-slot="dropdown-menu-sub-content"][data-state="open"]',
  '[data-slot="select-content"][data-state="open"]',
  '[data-slot="dialog-content"][data-state="open"]',
  "[data-recording]",
].join(", ");

export function shortcutBlocked(root) {
  return !!root.querySelector(SHORTCUT_BLOCKERS);
}

// What Escape does in the popover: go back a screen, or close it from the
// dashboard. Outside the dashboard a listbox or menu keeps its own Escape.
// During a drag, leave navigation alone and let the sensor cancel the drag.
// A key it acts on is consumed: on macOS WKWebView hands an Escape the page
// didn't cancel back to AppKit, which nothing in the host handles, so it beeps.
export function escapeAction(event, { screen, inMenu, inDrag = false }) {
  if (event?.key !== "Escape") return null;
  if (inDrag) {
    // Prevent the host's default action, without stopping the drag sensor's
    // keydown listener on the same document.
    event.preventDefault();
    return null;
  }
  if (inMenu && screen !== "dashboard") return null;
  event.preventDefault();
  return screen === "dashboard" ? "close" : "back";
}

// Collapses "system" into the scheme the OS currently prefers.
export function resolvedTheme(theme) {
  const value = normalizeTheme(theme);
  if (value !== "system") return value;
  const dark =
    typeof window !== "undefined" &&
    typeof window.matchMedia === "function" &&
    window.matchMedia("(prefers-color-scheme: dark)").matches;
  return dark ? "dark" : "light";
}

// The theme fields of a resize command. `system` lets the macOS host unpin its
// window: WKWebView reads prefers-color-scheme from that window, so pinning the
// resolved scheme would freeze System on the last explicit choice.
export function themeCommand(theme) {
  return { theme: resolvedTheme(theme), system: normalizeTheme(theme) === "system" };
}

export function applyTheme(theme) {
  if (typeof document === "undefined") return;
  const value = normalizeTheme(theme);
  document.documentElement.setAttribute("data-theme", value);
  document.documentElement.classList.toggle("dark", resolvedTheme(value) === "dark");
}



function isPlainObject(value) {
  return !!value && typeof value === "object" && !Array.isArray(value);
}

// `extra` fields ride along after `cmd`, e.g. {cmd:"resize", height: 512}.
export function sendCommand(cmd, extra) {
  const message = { cmd: String(cmd || "") };
  if (isPlainObject(extra)) {
    for (const key of Object.keys(extra)) {
      if (key !== "cmd") message[key] = extra[key];
    }
  }
  const msg = JSON.stringify(message);
  if (typeof window !== "undefined" && window.ipc && typeof window.ipc.postMessage === "function") {
    window.ipc.postMessage(msg);
  }
}
