// Auto-discovered dashboard layouts from `./layouts/*.js`.
// Each file declares an `id`, display label (`labelKey` for Paraglide or inline `labels`),
// and a `styles` map keyed by popover style (`classic`, `native`). A layout appears only in
// the selector for the styles that exist in its `styles` map.
import { GAUGE_DENSITIES, layoutMenuActive, normalizeGaugeDensity } from "./model.js";

/**
 * @typedef {{
 *   groupAccounts: boolean,
 *   gaugeMeters: boolean,
 *   gaugeNumbers: boolean,
 *   gaugeDensity: import("./lib/types").GaugeDensity,
 *   compactHeader: boolean,
 *   compactResets: boolean,
 *   textCells: boolean,
 * }} LayoutStyleConfig
 */

/**
 * @typedef {{
 *   id: string,
 *   default?: boolean,
 *   labelKey?: string,
 *   labels?: Record<string, string>,
 *   styles: Partial<Record<"classic" | "native", LayoutStyleConfig>>,
 * }} LayoutDefinition
 */

/**
 * @typedef {LayoutStyleConfig & {
 *   id: string,
 *   default?: boolean,
 *   labelKey?: string,
 *   labels?: Record<string, string>,
 * }} LayoutPreset
 */

const VALID_STYLES = ["classic", "native"];
const BOOLEAN_FIELDS = [
  "groupAccounts",
  "gaugeMeters",
  "gaugeNumbers",
  "compactHeader",
  "compactResets",
  "textCells",
];
const ID_PATTERN = /^[a-z0-9][a-z0-9-]*$/;

function isPlainObject(value) {
  return Boolean(value) && typeof value === "object" && !Array.isArray(value);
}

/**
 * Validate a single layout definition module. Never throws; returns `{ ok: false, error }`
 * so invalid drop-in files are skipped safely instead of crashing the popover.
 * @param {unknown} raw
 * @param {string} sourceName
 * @param {Set<string>} [seenIds]
 * @returns {{ ok: true, layout: LayoutDefinition } | { ok: false, error: string }}
 */
export function validateLayoutDefinition(raw, sourceName, seenIds) {
  if (!isPlainObject(raw)) {
    return { ok: false, error: `${sourceName}: default export must be an object` };
  }
  if (typeof raw.id !== "string" || !ID_PATTERN.test(raw.id)) {
    return { ok: false, error: `${sourceName}: invalid id ${JSON.stringify(raw.id)}` };
  }
  if (seenIds && seenIds.has(raw.id)) {
    return { ok: false, error: `${sourceName}: duplicate layout id ${JSON.stringify(raw.id)}` };
  }
  const hasLabelKey = typeof raw.labelKey === "string" && raw.labelKey.trim().length > 0;
  const hasLabels =
    isPlainObject(raw.labels) &&
    typeof raw.labels.en === "string" &&
    raw.labels.en.trim().length > 0 &&
    Object.values(raw.labels).every((value) => typeof value === "string");
  if (!hasLabelKey && !hasLabels) {
    return { ok: false, error: `${sourceName} (${raw.id}): must define non-empty labelKey or labels.en` };
  }
  if (!isPlainObject(raw.styles)) {
    return { ok: false, error: `${sourceName} (${raw.id}): styles must be an object` };
  }
  const styleKeys = Object.keys(raw.styles);
  if (styleKeys.length === 0) {
    return { ok: false, error: `${sourceName} (${raw.id}): styles must define at least one of ${VALID_STYLES.join(", ")}` };
  }
  /** @type {Partial<Record<"classic" | "native", LayoutStyleConfig>>} */
  const styles = {};
  for (const styleKey of styleKeys) {
    if (!VALID_STYLES.includes(styleKey)) {
      return { ok: false, error: `${sourceName} (${raw.id}): unknown popover style ${JSON.stringify(styleKey)}` };
    }
    const section = raw.styles[styleKey];
    if (!isPlainObject(section)) {
      return { ok: false, error: `${sourceName} (${raw.id}): styles.${styleKey} must be an object` };
    }
    for (const field of BOOLEAN_FIELDS) {
      if (typeof section[field] !== "boolean") {
        return { ok: false, error: `${sourceName} (${raw.id}): styles.${styleKey}.${field} must be boolean` };
      }
    }
    if (!GAUGE_DENSITIES.includes(section.gaugeDensity)) {
      return {
        ok: false,
        error: `${sourceName} (${raw.id}): styles.${styleKey}.gaugeDensity must be one of ${GAUGE_DENSITIES.join(", ")}`,
      };
    }
    if (section.gaugeNumbers && !section.gaugeMeters) {
      return { ok: false, error: `${sourceName} (${raw.id}): styles.${styleKey}.gaugeNumbers requires gaugeMeters: true` };
    }
    if (!section.gaugeMeters && section.gaugeDensity !== "normal") {
      return { ok: false, error: `${sourceName} (${raw.id}): styles.${styleKey}.gaugeDensity must be "normal" when gaugeMeters is false` };
    }
    styles[styleKey] = {
      groupAccounts: section.groupAccounts,
      gaugeMeters: section.gaugeMeters,
      gaugeNumbers: section.gaugeNumbers,
      gaugeDensity: section.gaugeDensity,
      compactHeader: section.compactHeader,
      compactResets: section.compactResets,
      textCells: section.textCells,
    };
  }
  /** @type {LayoutDefinition} */
  const layout = {
    id: raw.id,
    ...(raw.default === true ? { default: true } : {}),
    ...(hasLabelKey ? { labelKey: raw.labelKey.trim() } : {}),
    ...(hasLabels ? { labels: { ...raw.labels } } : {}),
    styles,
  };
  return { ok: true, layout };
}

/**
 * Filter and flatten validated layout definitions for one popover style.
 * @param {string | undefined} popoverStyle
 * @param {LayoutDefinition[]} [definitions]
 * @returns {LayoutPreset[]}
 */
export function layoutsForStyle(popoverStyle, definitions = LAYOUT_DEFINITIONS) {
  const style = popoverStyle === "native" ? "native" : "classic";
  /** @type {LayoutPreset[]} */
  const result = [];
  for (const def of definitions) {
    const section = def.styles[style];
    if (!section) continue;
    result.push({
      id: def.id,
      ...(def.default ? { default: true } : {}),
      ...(def.labelKey ? { labelKey: def.labelKey } : {}),
      ...(def.labels ? { labels: def.labels } : {}),
      ...section,
    });
  }
  return result;
}

/**
 * Resolve a layout preset's display label in the selected language.
 * Uses Paraglide `messages[labelKey]()` when configured, else inline `labels`.
 * @param {LayoutPreset} preset
 * @param {string} language
 * @param {Record<string, () => string>} messages
 * @returns {string}
 */
export function resolveLayoutLabel(preset, language, messages) {
  if (preset.labelKey && messages && typeof messages[preset.labelKey] === "function") {
    return messages[preset.labelKey]();
  }
  if (preset.labels) {
    return preset.labels[language] || preset.labels.en || preset.id;
  }
  return preset.id;
}

const rawModules = import.meta.glob("./layouts/*.js", { eager: true });
const seenIds = new Set();
/** @type {string[]} */
export const LAYOUT_VALIDATION_ERRORS = [];
/** @type {LayoutDefinition[]} */
export const LAYOUT_DEFINITIONS = [];

for (const path of Object.keys(rawModules).sort()) {
  const mod = rawModules[path];
  const candidate = mod && typeof mod === "object" && "default" in mod ? mod.default : mod;
  const checked = validateLayoutDefinition(candidate, path, seenIds);
  if (!checked.ok) {
    LAYOUT_VALIDATION_ERRORS.push(checked.error);
    continue;
  }
  seenIds.add(checked.layout.id);
  LAYOUT_DEFINITIONS.push(checked.layout);
}

/** @type {LayoutPreset[]} Classic presets (the first entry is the unmodified upstream default). */
export const LAYOUT_PRESETS = layoutsForStyle("classic");

function defaultPresetFor(popoverStyle) {
  const list = layoutsForStyle(popoverStyle);
  return list.find((preset) => preset.default) || list[0] || {
    id: "bars",
    default: true,
    labelKey: "layout_bars",
    groupAccounts: true,
    gaugeMeters: false,
    gaugeNumbers: false,
    gaugeDensity: "normal",
    compactHeader: false,
    compactResets: false,
    textCells: false,
  };
}

function rawQuotaView(fields) {
  if (!fields || fields.gaugeMeters !== true) return "bars";
  return fields.gaugeNumbers === true ? "numbers" : "gauges";
}

/** What a layout stores/draws for preset matching: bars ignore any stored density. */
function drawnFields(fields) {
  const view = rawQuotaView(fields);
  return {
    grouped: fields.groupAccounts !== false,
    view,
    density: view === "bars" ? "normal" : normalizeGaugeDensity(fields.gaugeDensity),
  };
}

function drawsTheSame(left, right) {
  const a = drawnFields(left);
  const b = drawnFields(right);
  return a.grouped === b.grouped && a.view === b.view && a.density === b.density;
}

/**
 * The id of the preset matching these stored layout fields for the active popover style,
 * or null when the combination is not listed for that style.
 * @returns {string | null}
 */
export function layoutPresetOf(layout) {
  const list = layoutsForStyle(layout?.popoverStyle);
  const preset = list.find((candidate) => drawsTheSame(candidate, layout));
  return preset ? preset.id : null;
}

/**
 * The preset actually in effect for rendering. Returns the unmodified default
 * (`bars`) whenever the Layout menu is off.
 * @returns {LayoutPreset}
 */
export function activeLayoutPreset(layout) {
  const fallback = defaultPresetFor(layout?.popoverStyle);
  if (!layoutMenuActive(layout)) return fallback;
  const list = layoutsForStyle(layout?.popoverStyle);
  const matched = list.find((candidate) => drawsTheSame(candidate, layout));
  if (matched) return matched;
  const snapped = snapToLayoutPreset(layout);
  return list.find((candidate) => drawsTheSame(candidate, snapped)) || fallback;
}

/**
 * `layout` updated with only the stored fields of preset `id`; derived flags
 * (`compactHeader`, `compactResets`, `textCells`) stay out of localStorage.
 * @template {object & { popoverStyle?: string }} T
 * @param {T} layout
 * @param {string} id
 * @returns {T}
 */
export function applyLayoutPreset(layout, id) {
  const list = layoutsForStyle(layout?.popoverStyle);
  const preset = list.find((candidate) => candidate.id === id);
  if (!preset) {
    throw new Error(`unknown layout preset ${JSON.stringify(id)}; expected one of ${list.map((p) => p.id).join(", ")}`);
  }
  const { groupAccounts, gaugeMeters, gaugeNumbers, gaugeDensity } = preset;
  return { ...layout, groupAccounts, gaugeMeters, gaugeNumbers, gaugeDensity };
}

function densityDistance(preset, density) {
  return Math.abs(GAUGE_DENSITIES.indexOf(preset.gaugeDensity) - GAUGE_DENSITIES.indexOf(density));
}

function nearestByDensity(presets, density) {
  return presets.reduce((best, preset) => (densityDistance(preset, density) < densityDistance(best, density) ? preset : best));
}

/**
 * Move any unlisted saved combination to the nearest preset for the active style:
 * same view and grouping at the closest density, else same view, else default.
 * @template {object & { popoverStyle?: string }} T
 * @param {T} layout
 * @returns {T}
 */
export function snapToLayoutPreset(layout) {
  if (layoutPresetOf(layout) !== null) return layout;
  const list = layoutsForStyle(layout?.popoverStyle);
  const fallback = defaultPresetFor(layout?.popoverStyle);
  const drawn = drawnFields(layout);
  const sameView = list.filter((preset) => rawQuotaView(preset) === drawn.view);
  const sameViewAndGrouping = sameView.filter((preset) => preset.groupAccounts === drawn.grouped);
  const pool = sameViewAndGrouping.length ? sameViewAndGrouping : sameView;
  const target = pool.length ? nearestByDensity(pool, drawn.density) : fallback;
  return applyLayoutPreset(layout, target.id);
}
