import { Fragment, useRef, useState, type ComponentProps } from "react";
import MdiCogOutline from "~icons/mdi/cog-outline";
import MdiRefresh from "~icons/mdi/refresh";
import { AccountGaugeGrid } from "@/components/AccountGaugeGrid";
import { Hint } from "@/components/Hint";
import { IconButton } from "@/components/IconButton";
import { ProviderIcon } from "@/components/ProviderIcon";
import { ProviderSection } from "@/components/ProviderSection";
import type { RowAction } from "@/components/RowMenu";
import { accountLabel, accountSwitchFor, activeAccountTab, condensedGauges, groupDisplayName, hiddenMetricKeys, incidentTone, layoutMenuActive, nextUpdateLabel, providerGroups, reorderGroupAccounts, rowKey, sendCommand, tabShortcutDigit } from "../model.js";
import { activeLayoutPreset } from "../layoutPresets.js";
import { DashboardBanners } from "./Dashboard";
import type { Card, Layout, MetricRow, Payload } from "@/lib/types";
import { m } from "@/paraglide/messages.js";
import { useI18n } from "@/lib/i18n";
import { usePopoverShortcut } from "@/lib/popoverShortcut";
import { wheelScrollRef } from "@/lib/wheelScroll";

interface NativeDashboardProps {
  cards: Card[];
  hint: boolean;
  layout: Layout;
  nowMs: number;
  payload: Payload;
  onCustomizeProvider: (id: string) => void;
  onCopyImage: (id: string) => void;
  onDismissHint: () => void;
  onOpenCustomize: () => void;
  onOpenSettings: () => void;
  onReorder?: (ids: string[]) => void;
  onRowAction: (providerId: string, rowKey: string, action: RowAction) => void;
  onRowMenuOpenChange: (open: boolean) => void;
  /** The provider's tab changed accounts; remembers the choice per provider. */
  onSelectAccount: (providerId: string, cardId: string) => void;
  onSwitchAccount: (vendor: string, label: string) => void;
  onToggleCollapse: (id: string) => void;
  onToggleShowAs: () => void;
  /** Whether ⌘1 to ⌘9 may select a tab; false while the popover is locked. */
  shortcutsEnabled?: boolean;
}

function primaryMetric(card: Card): MetricRow | undefined {
  return card.rows.find((row): row is MetricRow => row.kind === "metric" && row.headline === "percent")
    ?? card.rows.find((row): row is MetricRow => row.kind === "metric");
}

/**
 * The tab's number: the highest-percent quota window, like the Quattro bar's
 * default `auto` window (`maxPercent` in `omarchy/Model.js`), so a spent weekly
 * limit is not hidden behind an idle 5h session reading 0%. Grouped rows stand
 * in only when the card has no other percentage, and a per-model pool only
 * when nothing the provider shares is left: an exhausted Gemini 4 Argon is one
 * model's limit, not the provider's (#453). A metric hidden in Customize
 * never counts, so the tab cannot show a number the card below leaves out.
 */
function previewMetric(card: Card, layout: Layout): MetricRow | undefined {
  const hidden = new Set(hiddenMetricKeys(card, layout));
  const shown = { ...card, rows: card.rows.filter((row) => !hidden.has(rowKey(row))) };
  const percents = shown.rows.filter((row): row is MetricRow => row.kind === "metric" && row.headline === "percent");
  const shared = percents.filter((row) => !row.modelPool);
  const ranked = shared.length ? shared : percents;
  const windows = ranked.filter((row) => !row.grouped);
  const candidates = windows.length ? windows : ranked;
  if (!candidates.length) return primaryMetric(shown);
  return candidates.reduce((best, row) => (row.usedPercent > best.usedPercent ? row : best));
}

/** The tab's text in the layout's Used/Left reading, like the meters below it. */
function providerPreview(card: Card, layout: Layout): string {
  const metric = previewMetric(card, layout);
  if (metric) {
    if (metric.headline === "value") return metric.value;
    return `${layout.showAs === "used" ? metric.usedPercent : metric.leftPercent}%`;
  }
  if (card.error) return "—";
  const balance = card.rows.find((row) => row.kind === "text" && /balance|credit/i.test(row.label));
  return balance?.kind === "text" ? balance.value : "—";
}

/** Native dashboard tabs with the selected provider's shared dashboard section. A provider with
 * several accounts is one tab; the section below shows the tab's active account, and the account
 * tabs sit under the section header. */
export function NativeDashboard({
  cards,
  hint,
  layout,
  nowMs,
  payload,
  onCustomizeProvider,
  onCopyImage,
  onDismissHint,
  onOpenCustomize,
  onOpenSettings,
  onReorder,
  onRowAction,
  onRowMenuOpenChange,
  onSelectAccount,
  onSwitchAccount,
  onToggleCollapse,
  onToggleShowAs,
  shortcutsEnabled = false,
}: NativeDashboardProps) {
  const { language } = useI18n();
  const groups = providerGroups(cards);
  const [selectedId, setSelectedId] = useState("");
  // The group names itself with the catalog's name; a card without a catalog row
  // (a custom provider) keeps the card's title.
  const nameOf = (group: { id: string; cards: Card[] }) =>
    groupDisplayName(group, payload.providers);
  const activeCardOf = (group: { id: string; cards: Card[] }) => {
    const id = activeAccountTab(group.cards, layout, group.id, payload.primary);
    return group.cards.find((card) => card.id === id) ?? group.cards[0];
  };
  const selected = groups.find((group) => group.id === selectedId)
    ?? groups.find((group) => group.cards.some((card) => card.id === payload.primary))
    ?? groups.find((group) => primaryMetric(activeCardOf(group)))
    ?? groups[0];
  const selectedCard = selected ? activeCardOf(selected) : null;
  // The macOS menu bar's Quattro look draws the provider selected here, the way the
  // Quattro bar follows its selected entry. Only macOS has that look. The chip resolves
  // a real entry, so it takes the group's active account card, not the provider id.
  function selectProvider(id: string) {
    setSelectedId(id);
    if (payload.os === "macos") {
      const group = groups.find((item) => item.id === id);
      if (group) sendCommand("select-provider", { id: activeCardOf(group).id });
    }
  }
  // Keyed by provider id so a shortcut reaches the button without a selector built from the id.
  const tabRefs = useRef(new Map<string, HTMLButtonElement>());
  usePopoverShortcut(payload.os, shortcutsEnabled, (target) => {
    if (target === "settings") return false;
    const group = groups[target];
    // Claimed even past the last tab: an unclaimed Cmd chord goes back to macOS, which can beep.
    if (group) {
      selectProvider(group.id);
      tabRefs.current.get(group.id)?.scrollIntoView({ block: "nearest", inline: "nearest" });
    }
    return true;
  });
  const customLayout = layoutMenuActive(layout);
  const density = condensedGauges(layout);
  const presetId = activeLayoutPreset(layout).id;
  const updated = payload.generatedAt > 0
    ? Math.max(0, Math.floor((nowMs - payload.generatedAt) / 60_000))
    : null;

  function renderSection(item: Card, title?: string, inGrid = false, cardHandle?: ComponentProps<typeof ProviderSection>["handle"]) {
    if (!selected) return null;
    const itemAccount = accountSwitchFor(item.id, payload.accounts);
    return (
      <ProviderSection
        account={itemAccount}
        card={item}
        gridColumn={inGrid}
        handle={inGrid ? cardHandle : undefined}
        title={title}
        group={!inGrid && !(customLayout && layout.groupAccounts === false) ? {
          name: nameOf(selected),
          cards: selected.cards.map((entry) => ({ id: entry.id, title: entry.title })),
          activeId: item.id,
          onSelect: (cardId) => {
            onSelectAccount(selected.id, cardId);
            // The tab switched is the selected provider's card: keep the menu-bar chip on the
            // new account with the same command the provider's click sends, so the layout,
            // the visible card and the chip move together.
            if (payload.os === "macos") sendCommand("select-provider", { id: cardId });
          },
        } : undefined}
        layout={layout}
        nowMs={nowMs}
        onCustomize={() => onCustomizeProvider(item.id)}
        onCopyImage={() => onCopyImage(item.id)}
        onRowAction={(key, action) => onRowAction(item.id, key, action)}
        onRowMenuOpenChange={onRowMenuOpenChange}
        onSwitchAccount={() => {
          if (itemAccount) onSwitchAccount(itemAccount.vendor, itemAccount.label);
        }}
        onToggleCollapse={() => onToggleCollapse(item.id)}
        onToggleShowAs={onToggleShowAs}
      />
    );
  }

  return (
    <div className="native-dashboard">
      <header className="native-dashboard-header">
        <div>
          <h1>AI Usage</h1>
          <p>{m.usage_and_balance_subtitle()}</p>
        </div>
        <div className="native-dashboard-actions">
          <IconButton className="native-header-action" label={m.refresh()} onClick={() => sendCommand("refresh")}>
            <MdiRefresh aria-hidden />
          </IconButton>
          <IconButton className="native-header-action" label={m.settings()} onClick={onOpenSettings}>
            <MdiCogOutline aria-hidden />
          </IconButton>
        </div>
      </header>

      <DashboardBanners
        compact
        hint={hint}
        payload={payload}
        onDismissHint={onDismissHint}
        onOpenCustomize={onOpenCustomize}
      />

      {cards.length ? (
        <>
          <div ref={wheelScrollRef} className="native-tabs native-provider-tabs" role="group" aria-label={m.providers()}>
            {groups.map((group, index) => {
              const active = selected?.id === group.id;
              const card = activeCardOf(group);
              const name = nameOf(group);
              const preview = providerPreview(card, layout);
              const incident = group.cards.map((item) => item.incident).find(Boolean) || null;
              const hintText = incident ? `${name} — ${incident.title}` : name;
              const shortcutDigit = tabShortcutDigit(index, payload.os);
              const tabLabel = preview ? `${name} ${preview}` : name;
              // Logo and value only, to fit more tabs: the name is in the hint, the label and the card below.
              return (
                <Hint key={group.id} content={shortcutDigit ? `${hintText} (⌘${shortcutDigit})` : hintText}>
                  <button
                    type="button"
                    aria-label={incident ? `${tabLabel}, ${m.incident_active({ title: incident.title })}` : tabLabel}
                    aria-keyshortcuts={shortcutDigit ? `Meta+${shortcutDigit}` : undefined}
                    aria-pressed={active}
                    ref={(node) => {
                      if (node) tabRefs.current.set(group.id, node);
                      else tabRefs.current.delete(group.id);
                    }}
                    className="native-tab"
                    data-active={active}
                    data-incident={incident?.severity}
                    onClick={() => selectProvider(group.id)}
                  >
                    <ProviderIcon
                      className={incidentTone(incident) || "text-label-2"}
                      slug={group.id}
                      tint={incidentTone(incident) ? "" : group.cards[0]?.brandColor}
                      title={name}
                      size={17}
                    />
                    <span className="native-tab-value" data-text={preview}>{preview}</span>
                  </button>
                </Hint>
              );
            })}
          </div>

          {selected && selectedCard ? (
            customLayout && layout.gaugeMeters && layout.groupAccounts !== false && selected.cards.length > 1 ? (
              <div data-gauge-density={density} data-layout-preset={presetId}>
                <AccountGaugeGrid
                  name={nameOf(selected)}
                  cards={selected.cards}
                  layout={layout}
                  nowMs={nowMs}
                  onReorderAccounts={onReorder ? (cardIds) => onReorder(reorderGroupAccounts(groups, selected.id, cardIds)) : undefined}
                >
                  {(item, title, cardHandle) => renderSection(item, title, true, cardHandle)}
                </AccountGaugeGrid>
              </div>
            ) : customLayout && layout.groupAccounts === false && selected.cards.length > 1 ? (
              <div className="flex flex-col gap-[var(--section-gap)]" data-gauge-density={density} data-layout-preset={presetId}>
                {selected.cards.map((item) => (
                  <Fragment key={item.id}>
                    {renderSection(item, `${nameOf(selected)} · ${accountLabel(item, nameOf(selected), language)}`)}
                  </Fragment>
                ))}
              </div>
            ) : density ? (
              <div data-gauge-density={density} data-layout-preset={presetId}>{renderSection(selectedCard)}</div>
            ) : renderSection(selectedCard)
          ) : null}
        </>
      ) : (
        <div className="native-empty-state">
          <strong>{payload.hostError ? m.couldn_t_load_usage() : payload.entries.length ? m.no_providers_shown() : m.no_providers_detected()}</strong>
          <p>{payload.hostError || (payload.entries.length ? m.turn_on_a_provider_in_customize() : m.refresh_to_detect_hint())}</p>
          <button type="button" className="native-retry-button" onClick={payload.entries.length ? onOpenCustomize : () => sendCommand("detect")}>
            {payload.entries.length ? m.customize_providers() : m.detect_providers()}
          </button>
        </div>
      )}

      <div className="native-dashboard-status">
        <span>{updated === null ? m.waiting_for_update() : updated < 1 ? m.updated_just_now() : m.updated_minutes_ago({ minutes: updated })}</span>
        <span>{nextUpdateLabel(payload, nowMs, language)}</span>
      </div>
    </div>
  );
}
