import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { createServer } from "vite";

const server = await createServer({
  server: { middlewareMode: true, hmr: false, ws: false },
  appType: "custom",
});

try {
  const { Dashboard } = await server.ssrLoadModule("/src/screens/Dashboard.tsx");
  const { NativeDashboard } = await server.ssrLoadModule("/src/screens/NativeDashboard.tsx");
  const { Settings } = await server.ssrLoadModule("/src/screens/Settings.tsx");
  const { Footer } = await server.ssrLoadModule("/src/components/Chrome.tsx");
  const { QuotaGauge } = await server.ssrLoadModule("/src/components/QuotaGauge.tsx");
  const { TooltipProvider } = await server.ssrLoadModule("/src/components/ui/tooltip.tsx");
  const { LanguageProvider } = await server.ssrLoadModule("/src/lib/i18n.tsx");
  const {
    GAUGE_DENSITIES,
    absorbPayload,
    condensedGauges,
    dashboardGroups,
    emptyLayout,
    emptyPayload,
    layoutMenuActive,
    normalizeLayout,
    providerHeaderLinks,
    quotaView,
    resetShort,
    resetText,
    textIndicatorCell,
  } = await server.ssrLoadModule("/src/model.js");
  const {
    LAYOUT_DEFINITIONS,
    LAYOUT_PRESETS,
    LAYOUT_VALIDATION_ERRORS,
    activeLayoutPreset,
    applyLayoutPreset,
    layoutPresetOf,
    layoutsForStyle,
    resolveLayoutLabel,
    snapToLayoutPreset,
    validateLayoutDefinition,
  } = await server.ssrLoadModule("/src/layoutPresets.js");

  const nowMs = Date.parse("2026-12-29T12:00:00Z");
  const noop = () => {};
  const wrap = (child, language = "en") =>
    renderToStaticMarkup(
      React.createElement(
        TooltipProvider,
        {},
        React.createElement(LanguageProvider, { language }, child),
      ),
    );

  const cards = ["personal", "work"].map((account, index) => ({
    id: `anthropic@${account}`,
    title: `Claude · ${account}`,
    icon: "anthropic",
    brandColor: "#d97757",
    plan: "Claude Max",
    stale: false,
    fetchedAt: nowMs,
    error: "",
    errorDetail: "",
    errorHint: "",
    errorTitle: "",
    warning: null,
    resetCredits: { available: 2, credits: [{ expiresAt: "2027-01-05T12:00:00Z", title: "Reset" }] },
    rows: [
      {
        kind: "metric",
        key: "weekly",
        label: "Weekly",
        headline: "percent",
        usedPercent: index ? 10 : 95,
        leftPercent: index ? 90 : 5,
        resetAt: "2026-12-30T12:00:00Z",
        detail: "",
        severity: index ? "low" : "high",
        value: "",
        window: 604800,
      },
      { kind: "resetCredits", label: "Rate Limit Resets", available: 2, credits: [{ expiresAt: "2027-01-05T12:00:00Z", title: "Reset" }] },
      { kind: "block", label: "Credits", body: ["0"] },
      { kind: "block", label: "Unavailable", body: ["gpt-x — back 0h 17m", "gpt-y — back 1d 2h"] },
      { kind: "text", label: "Updated", value: "2026-12-29 12:00 UTC" },
    ],
  }));

  const payload = {
    ...emptyPayload(""),
    os: "windows",
    primary: cards[0].id,
    generatedAt: nowMs,
    providers: [{ id: "anthropic", name: "Claude" }],
  };

  const renderDash = (layout) =>
    wrap(
      React.createElement(layout.popoverStyle === "native" ? NativeDashboard : Dashboard, {
        cards,
        visible: cards,
        layout,
        payload,
        nowMs,
        hint: false,
        onCustomizeProvider: noop,
        onCopyImage: noop,
        onDismissHint: noop,
        onOpenCustomize: noop,
        onOpenSettings: noop,
        onReorder: noop,
        onRowAction: noop,
        onRowMenuOpenChange: noop,
        onSelectAccount: noop,
        onSwitchAccount: noop,
        onToggleCollapse: noop,
        onToggleShowAs: noop,
      }),
    );

  const renderSettings = (layout) =>
    wrap(
      React.createElement(Settings, {
        layout,
        nowMs,
        payload,
        cards,
        onAlwaysShowPace: noop,
        onLayoutMenu: noop,
        onUsageGoal: noop,
        onLanguage: noop,
        onCheckUpdates: noop,
        onOpenCustomize: noop,
        onOpenProvider: noop,
        onReorderProviders: noop,
        onToggleProvider: noop,
        onResetCustomization: noop,
        resetArmed: false,
        tab: "preferences",
        onTabChange: noop,
        onResetTimes: noop,
        onShowAs: noop,
        onTheme: noop,
        onTimeFormat: noop,
        onPopoverStyle: noop,
      }),
    );

  // 1. Defaults: Layout menu is OFF, works in Classic and Native, storage normalizes safely.
  assert.equal(emptyLayout().layoutMenu, false);
  assert.equal(normalizeLayout({}).layoutMenu, false);
  assert.equal(normalizeLayout({ layoutMenu: true }).layoutMenu, true);
  assert.equal(normalizeLayout({ classicLayoutMenu: true }).layoutMenu, true);
  assert.equal(layoutMenuActive(emptyLayout()), false);
  assert.equal(layoutMenuActive({ ...emptyLayout(), popoverStyle: "native", layoutMenu: true }), true);
  assert.equal(layoutMenuActive({ ...emptyLayout(), popoverStyle: "classic", layoutMenu: true }), true);

  // absorbPayload/syncLayout must preserve layoutMenu and all preset fields across host refreshes.
  const syncedPreset = absorbPayload(
    applyLayoutPreset({ ...emptyLayout(), layoutMenu: true }, "numbers-condensed-separate"),
    [{ id: cards[0].id }],
  );
  assert.equal(syncedPreset.layoutMenu, true);
  assert.equal(syncedPreset.groupAccounts, false);
  assert.equal(syncedPreset.gaugeMeters, true);
  assert.equal(syncedPreset.gaugeNumbers, true);
  assert.equal(syncedPreset.gaugeDensity, "condensed");
  assert.equal(layoutPresetOf(syncedPreset), "numbers-condensed-separate");

  // Even with non-default stored preset fields, turning the flag OFF stays 100% stock in both styles.
  const storedCustom = applyLayoutPreset({ ...emptyLayout(), layoutMenu: false }, "numbers-condensed-separate");
  assert.equal(activeLayoutPreset(storedCustom).id, "bars");
  assert.equal(quotaView(storedCustom), "bars");
  assert.equal(condensedGauges(storedCustom), undefined);
  assert.deepEqual(dashboardGroups(cards, storedCustom, payload.providers, "en").map((g) => g.id), ["anthropic"]);

  const stockClassicHtml = renderDash(storedCustom);
  assert.equal((stockClassicHtml.match(/data-card-id=/g) || []).length, 1);
  assert.doesNotMatch(stockClassicHtml, /data-provider-page=|reset-credits-button|data-gauge-density=|class="gauge-cell"|class="quota-gauge"/);
  assert.match(stockClassicHtml, /Rate Limit Resets/);
  assert.match(stockClassicHtml, /Status/); // bottom ProviderLinks chip still present

  const nativeStock = applyLayoutPreset({ ...emptyLayout(), popoverStyle: "native", layoutMenu: false }, "numbers-condensed-separate");
  assert.equal(activeLayoutPreset(nativeStock).id, "bars");
  const nativeStockHtml = renderDash(nativeStock);
  assert.equal((nativeStockHtml.match(/data-card-id=/g) || []).length, 1);
  assert.doesNotMatch(nativeStockHtml, /data-provider-page=|reset-credits-button|data-gauge-density=|class="gauge-cell"|class="quota-gauge"/);
  assert.match(nativeStockHtml, /Rate Limit Resets/);

  // 2. Settings shows the opt-in switch in both Classic and Native styles.
  const classicSettingsHtml = renderSettings({ ...emptyLayout(), popoverStyle: "classic" });
  const nativeSettingsHtml = renderSettings({ ...emptyLayout(), popoverStyle: "native" });
  assert.match(classicSettingsHtml, /Layout menu/);
  assert.match(nativeSettingsHtml, /Layout menu/);

  // 3. Footer shows LayoutMenu only when layoutPreset + handler are passed.
  const stockFooter = wrap(React.createElement(Footer, {
    nowMs, payload, popoverStyle: "classic", optionsOpen: false, updatePending: false,
    onOpenAbout: noop, onCheckUpdates: noop, onOpenCustomize: noop, onOpenSettings: noop, onOptionsOpenChange: noop,
  }));
  assert.doesNotMatch(stockFooter, /footer-layout-button/);

  // 4. All 6 presets render correctly when Layout menu is enabled.
  assert.deepEqual(LAYOUT_PRESETS.map((p) => p.id), [
    "bars",
    "bars-separate",
    "gauges-condensed",
    "numbers-condensed",
    "numbers-condensed-separate",
    "numbers-one-line",
  ]);
  const presetNames = {
    "bars": "Default (Bars)",
    "bars-separate": "Bars, separate accounts",
    "gauges-condensed": "Condensed gauges",
    "numbers-condensed": "Condensed numbers",
    "numbers-condensed-separate": "Condensed numbers, separate accounts",
    "numbers-one-line": "Numbers on one line",
  };
  for (const preset of LAYOUT_PRESETS) {
    const layout = applyLayoutPreset({ ...emptyLayout(), layoutMenu: true, theme: "dark", showAs: "used" }, preset.id);
    assert.equal(layoutPresetOf(layout), preset.id);
    assert.equal(layout.theme, "dark");
    assert.equal("compactHeader" in layout, false);
    assert.equal("compactResets" in layout, false);
    assert.equal("textCells" in layout, false);

    const footerHtml = wrap(React.createElement(Footer, {
      layoutPreset: preset.id,
      nowMs,
      payload,
      popoverStyle: "classic",
      optionsOpen: false,
      updatePending: false,
      onOpenAbout: noop,
      onCheckUpdates: noop,
      onOpenCustomize: noop,
      onOpenSettings: noop,
      onOptionsOpenChange: noop,
      onSelectLayoutPreset: noop,
    }));
    assert.match(footerHtml, new RegExp(`aria-label="Layout: ${presetNames[preset.id].replace(/[()]/g, "\\$&")}"`), preset.id);

    const html = renderDash(layout);
    const isBarsStock = preset.id === "bars";
    assert.equal(html.includes('data-provider-page="status"'), !isBarsStock, `${preset.id}: 1C header status`);
    assert.equal(html.includes('data-provider-page="account"'), !isBarsStock, `${preset.id}: 1C header account`);
    assert.equal(html.includes("reset-credits-button"), !isBarsStock && preset.id !== "numbers-one-line", `${preset.id}: 1D compact resets`);
    assert.equal(html.includes('class="gauge-cell" data-color="neutral" data-face="number"'), preset.id === "numbers-condensed" || preset.id === "numbers-condensed-separate", `${preset.id}: 1E textCells`);
    assert.equal(html.includes('data-row-set="always"'), preset.gaugeDensity !== "normal", `${preset.id}: 1F always strip`);
    assert.equal(html.includes('data-gauge-density="'), preset.gaugeDensity !== "normal", `${preset.id}: density attr`);
    assert.equal((html.match(/data-card-id=/g) || []).length, preset.id === "bars" ? 1 : 2, `${preset.id}: card count`);
    assert.doesNotMatch(html, /NaN|Infinity/, preset.id);
  }

  // NativeDashboard supports all 6 presets when layoutMenu is true.
  const nativeBarsHtml = renderDash(applyLayoutPreset({ ...emptyLayout(), popoverStyle: "native", layoutMenu: true }, "bars"));
  assert.equal((nativeBarsHtml.match(/data-card-id=/g) || []).length, 1);
  assert.doesNotMatch(nativeBarsHtml, /data-provider-page=|account-gauge-grid|class="gauge-cell"/);
  assert.match(nativeBarsHtml, /Rate Limit Resets/);

  const nativeBarsSeparateHtml = renderDash(applyLayoutPreset({ ...emptyLayout(), popoverStyle: "native", layoutMenu: true }, "bars-separate"));
  assert.equal((nativeBarsSeparateHtml.match(/data-card-id=/g) || []).length, 2);
  assert.match(nativeBarsSeparateHtml, /data-provider-page="status"/);

  for (const gridPreset of ["gauges-condensed", "numbers-condensed", "numbers-one-line"]) {
    const html = renderDash(applyLayoutPreset({ ...emptyLayout(), popoverStyle: "native", layoutMenu: true }, gridPreset));
    assert.match(html, /account-gauge-grid/, `${gridPreset}: native gauge grid`);
    assert.match(html, new RegExp(`data-layout-preset="${gridPreset}"`), `${gridPreset}: preset attr`);
    assert.equal((html.match(/data-card-id=/g) || []).length, 2, `${gridPreset}: native both accounts`);
  }

  const nativeNumbersSepHtml = renderDash(applyLayoutPreset({ ...emptyLayout(), popoverStyle: "native", layoutMenu: true }, "numbers-condensed-separate"));
  assert.equal((nativeNumbersSepHtml.match(/data-card-id=/g) || []).length, 2);
  assert.match(nativeNumbersSepHtml, /class="gauge-cell" data-color="neutral" data-face="number"/);

  // Verify 1F demand strip appears when a card has demand rows in condensed mode.
  const condensedWithDemand = applyLayoutPreset({
    ...emptyLayout(),
    layoutMenu: true,
    rows: { [cards[0].id]: { always: ["metric:Weekly"], demand: ["text:Updated"], off: {} } },
  }, "numbers-condensed-separate");
  const demandHtml = renderDash(condensedWithDemand);
  assert.match(demandHtml, /data-row-set="always"/);
  assert.match(demandHtml, /data-row-set="demand"/);

  // Verify Default (Bars) and pt-BR localization.
  const ptDefaultFooter = wrap(React.createElement(Footer, {
    layoutPreset: "bars",
    nowMs, payload, popoverStyle: "classic", optionsOpen: false, updatePending: false,
    onOpenAbout: noop, onCheckUpdates: noop, onOpenCustomize: noop, onOpenSettings: noop, onOptionsOpenChange: noop, onSelectLayoutPreset: noop,
  }), "pt-BR");
  assert.match(ptDefaultFooter, /aria-label="Layout: Padrão \(Barras\)"/);

  const ptFooter = wrap(React.createElement(Footer, {
    layoutPreset: "numbers-condensed-separate",
    nowMs, payload, popoverStyle: "classic", optionsOpen: false, updatePending: false,
    onOpenAbout: noop, onCheckUpdates: noop, onOpenCustomize: noop, onOpenSettings: noop, onOptionsOpenChange: noop, onSelectLayoutPreset: noop, onSelectPopoverStyle: noop,
  }), "pt-BR");
  assert.match(ptFooter, /aria-label="Layout: Números condensados, contas separadas"/);

  // Verify Classic/Native style toggle shortcut labels in en and pt-BR, and Native Footer rendering.
  const { m } = await server.ssrLoadModule("/src/paraglide/messages.js");
  assert.equal(m.switch_to_style({ style: m.native({}, { locale: "en" }) }, { locale: "en" }), "Switch to Native");
  assert.equal(m.switch_to_style({ style: m.classic({}, { locale: "en" }) }, { locale: "en" }), "Switch to Classic");
  assert.equal(m.switch_to_style({ style: m.native({}, { locale: "pt-BR" }) }, { locale: "pt-BR" }), "Alternar para Nativo");
  assert.equal(m.switch_to_style({ style: m.classic({}, { locale: "pt-BR" }) }, { locale: "pt-BR" }), "Alternar para Clássico");
  const nativeLayoutFooter = wrap(React.createElement(Footer, {
    layoutPreset: "bars",
    nowMs, payload, popoverStyle: "native", optionsOpen: false, updatePending: false,
    onOpenAbout: noop, onCheckUpdates: noop, onOpenCustomize: noop, onOpenSettings: noop, onOptionsOpenChange: noop, onSelectLayoutPreset: noop, onSelectPopoverStyle: noop,
  }));
  assert.match(nativeLayoutFooter, /footer-layout-button/);
  assert.match(nativeLayoutFooter, /aria-label="Layout: Default \(Bars\)"/);

  // 5. Model & helper edge cases.
  assert.deepEqual(GAUGE_DENSITIES, ["normal", "condensed", "mega", "giga", "tera"]);
  assert.equal(layoutPresetOf({ ...emptyLayout(), gaugeDensity: "tera" }), "bars");
  assert.equal(layoutPresetOf(snapToLayoutPreset({ ...emptyLayout(), gaugeMeters: true, gaugeDensity: "mega" })), "gauges-condensed");
  assert.equal(layoutPresetOf(snapToLayoutPreset({ ...emptyLayout(), groupAccounts: false, gaugeMeters: true })), "gauges-condensed");
  assert.equal(layoutPresetOf(snapToLayoutPreset({ ...emptyLayout(), gaugeMeters: true, gaugeDensity: "normal" })), "gauges-condensed");
  assert.equal(layoutPresetOf(snapToLayoutPreset({ ...emptyLayout(), gaugeMeters: true, gaugeNumbers: true, gaugeDensity: "giga" })), "numbers-one-line");
  assert.throws(() => applyLayoutPreset(emptyLayout(), "nope"), /"nope"/);

  const headerLinks = providerHeaderLinks("anthropic@personal", "Claude Max");
  assert.equal(headerLinks.status?.label, "Status");
  assert.equal(headerLinks.account?.label, "Dashboard");
  assert.deepEqual(headerLinks.icons, []);

  assert.equal(textIndicatorCell({ kind: "block", label: "Credits", body: ["0"] })?.figure, "0");
  assert.equal(textIndicatorCell({ kind: "block", label: "Unavailable", body: ["gpt-x — back 0h 17m", "gpt-y — back 1d 2h"] })?.note, "gpt-x +1");
  assert.deepEqual(textIndicatorCell({ kind: "text", label: "Codex weekly", value: "Not reported" }), {
    label: "Weekly",
    figure: "—",
    note: "Not reported",
    tone: "muted",
    lines: ["Not reported"],
  });
  assert.equal(textIndicatorCell({ kind: "text", label: "Updated", value: "now" }), null);

  // 6. Auto-discovered layout registry, validation, and style filtering.
  assert.deepEqual(LAYOUT_VALIDATION_ERRORS, []);
  assert.equal(LAYOUT_DEFINITIONS.length, 6);
  assert.equal(validateLayoutDefinition(null, "bad.js").ok, false);
  assert.equal(validateLayoutDefinition({ id: "Bad ID", labels: { en: "Bad" }, styles: {} }, "bad.js").ok, false);
  assert.equal(validateLayoutDefinition({ id: "dup", labels: { en: "Dup" }, styles: { classic: { groupAccounts: true, gaugeMeters: false, gaugeNumbers: false, gaugeDensity: "normal", compactHeader: false, compactResets: false, textCells: false } } }, "dup.js", new Set(["dup"])).ok, false);
  assert.equal(validateLayoutDefinition({ id: "bad-combo", labels: { en: "Bad" }, styles: { classic: { groupAccounts: true, gaugeMeters: false, gaugeNumbers: true, gaugeDensity: "normal", compactHeader: false, compactResets: false, textCells: false } } }, "bad.js").ok, false);
  assert.equal(validateLayoutDefinition({ id: "bad-style", labels: { en: "Bad" }, styles: { omarchy: { groupAccounts: true, gaugeMeters: false, gaugeNumbers: false, gaugeDensity: "normal", compactHeader: false, compactResets: false, textCells: false } } }, "bad.js").ok, false);
  assert.equal(validateLayoutDefinition({ id: "no-style", labels: { en: "Bad" }, styles: {} }, "bad.js").ok, false);

  const classicOnly = validateLayoutDefinition({
    id: "classic-only",
    labels: { en: "Classic only", "pt-BR": "Só clássico" },
    styles: {
      classic: { groupAccounts: false, gaugeMeters: false, gaugeNumbers: false, gaugeDensity: "normal", compactHeader: true, compactResets: true, textCells: false },
    },
  }, "classic-only.js");
  assert.equal(classicOnly.ok, true);
  if (classicOnly.ok) {
    assert.deepEqual(layoutsForStyle("classic", [classicOnly.layout]).map((p) => p.id), ["classic-only"]);
    assert.deepEqual(layoutsForStyle("native", [classicOnly.layout]), []);
    assert.equal(resolveLayoutLabel(classicOnly.layout, "pt-BR", {}), "Só clássico");
    assert.equal(resolveLayoutLabel(classicOnly.layout, "es", {}), "Classic only");
  }

  // 7. Credits cell keeps normal font size for short values ("0") and shrinks only long figures.
  const creditsCard = {
    ...cards[0],
    rows: [
      { kind: "block", label: "Credits", body: ["0"] },
      { kind: "text", label: "Codex weekly", value: "Not reported" },
    ],
  };
  const longCreditsCard = {
    ...cards[0],
    rows: [{ kind: "block", label: "Credits", body: ["$123.45"] }],
  };
  const { ProviderSection } = await server.ssrLoadModule("/src/components/ProviderSection.tsx");
  const { showLayoutMenuWidth } = await server.ssrLoadModule("/src/components/LayoutMenu.tsx");
  const compactLayout = applyLayoutPreset({ ...emptyLayout(), layoutMenu: true }, "numbers-condensed-separate");
  const creditsHtml = wrap(React.createElement(ProviderSection, { card: creditsCard, layout: compactLayout, nowMs }));
  assert.match(creditsHtml, /data-color="neutral" data-face="number" aria-label="Credits · 0"/);
  assert.doesNotMatch(creditsHtml, /data-long="true"/);
  assert.match(creditsHtml, /data-color="muted" data-face="number" aria-label="Weekly · Not reported"/);
  const longCreditsHtml = wrap(React.createElement(ProviderSection, { card: longCreditsCard, layout: compactLayout, nowMs }));
  assert.match(longCreditsHtml, /data-long="true"/);

  // 8. Layout menu width shortcut shows only on resizable hosts (Windows/macOS, hidden on Linux).
  assert.equal(showLayoutMenuWidth("classic", { os: "windows" }), true);
  assert.equal(showLayoutMenuWidth("native", { os: "macos" }), true);
  assert.equal(showLayoutMenuWidth("classic", { os: "linux" }), false);
  assert.equal(showLayoutMenuWidth(undefined, { os: "windows" }), false);
  assert.equal(showLayoutMenuWidth("classic", undefined), false);

  const timed = { resetAt: "2026-12-30T12:00:00Z" };
  assert.ok(resetText(timed, "countdown", nowMs, { locale: "en" }).endsWith(resetShort(timed, "countdown", nowMs, { locale: "en" })));
  assert.equal(resetShort({ reset: "Resets in 2h 10m" }, "countdown", nowMs, { locale: "en" }), "2h 10m");

  for (const shown of [0, 100, NaN]) {
    const svg = wrap(React.createElement(QuotaGauge, { used: shown, shown, caption: "Used", color: "green", tick: null }));
    assert.doesNotMatch(svg, /NaN|Infinity/);
    assert.equal(svg.includes("quota-gauge-fill"), shown === 100);
  }

  console.log("dashboard views (opt-in classic layout menu): ok");
} finally {
  await server.close();
}
