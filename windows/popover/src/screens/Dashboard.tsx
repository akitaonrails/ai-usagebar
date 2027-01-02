import type { ComponentProps } from "react";
import MdiTune from "~icons/mdi/tune-variant";
import { AccountGaugeGrid } from "@/components/AccountGaugeGrid";
import { HintCard } from "@/components/HintCard";
import { ErrorRow, ProviderSection } from "@/components/ProviderSection";
import type { RowAction } from "@/components/RowMenu";
import { UpdateBanner } from "@/components/UpdateBanner";
import { GridDnd, SortableItem, VerticalDnd } from "@/components/dnd";
import type { Card, Layout, Payload } from "@/lib/types";
import { m } from "@/paraglide/messages.js";
import { useI18n } from "@/lib/i18n";
import { activeAccountTab, accountSwitchFor, layoutMenuActive, condensedGauges, dashboardGroups, expandGroupOrder, explainError, groupDisplayName, reorderGroupAccounts, updateBannerPending } from "../model.js";
import { activeLayoutPreset } from "../layoutPresets.js";
import { Hint } from "@/components/Hint";

interface DashboardProps {
  cards: Card[];
  hint: boolean;
  layout: Layout;
  nowMs: number;
  payload: Payload;
  visible: Card[];
  onCustomizeProvider: (id: string) => void;
  onCopyImage: (id: string) => void;
  onDismissHint: () => void;
  onOpenCustomize: () => void;
  onReorder: (ids: string[]) => void;
  onRowAction: (providerId: string, rowKey: string, action: RowAction) => void;
  onRowMenuOpenChange: (open: boolean) => void;
  /** The provider's tab changed accounts; remembers the choice per provider. */
  onSelectAccount: (providerId: string, cardId: string) => void;
  onSwitchAccount: (vendor: string, label: string) => void;
  onToggleCollapse: (id: string) => void;
  onToggleShowAs: () => void;
}

interface DashboardBannersProps {
  compact?: boolean;
  hint: boolean;
  payload: Payload;
  onDismissHint: () => void;
  onOpenCustomize: () => void;
}

/** The shared update and first-run banners shown above either dashboard layout. */
export function DashboardBanners({ compact, hint, payload, onDismissHint, onOpenCustomize }: DashboardBannersProps) {
  if (payload.hostError) return null;
  const spacing = compact ? undefined : "mb-[var(--section-gap)]";
  return (
    <>
      {hint ? (
        <div className={spacing}>
          <HintCard
            buttonTitle={m.open_customize()}
            icon={<MdiTune />}
            message={m.welcome_hint()}
            title={m.welcome_to_ai_usage()}
            onAction={onOpenCustomize}
            onDismiss={onDismissHint}
          />
        </div>
      ) : null}
      {payload.update && updateBannerPending(payload) ? (
        <div className={spacing}>
          <UpdateBanner repository={payload.repository} update={payload.update} />
        </div>
      ) : null}
    </>
  );
}

/** DashboardContentView: provider sections stacked with the section gap. A provider with several
 * accounts is one draggable group with a tab per account; the card shows the tab's account. */
export function Dashboard({
  cards,
  hint,
  layout,
  nowMs,
  payload,
  visible,
  onCustomizeProvider,
  onCopyImage,
  onDismissHint,
  onOpenCustomize,
  onReorder,
  onRowAction,
  onRowMenuOpenChange,
  onSelectAccount,
  onSwitchAccount,
  onToggleCollapse,
  onToggleShowAs,
}: DashboardProps) {
  const { language } = useI18n();
  if (payload.hostError) {
    return (
      <Hint align="start" content={payload.hostError}>
        <div className="card-surface py-[var(--card-gutter)]">
          <ErrorRow explained={explainError(payload.hostError, undefined, language)} />
        </div>
      </Hint>
    );
  }
  if (visible.length === 0) {
    return (
      <>
        <DashboardBanners hint={hint} payload={payload} onDismissHint={onDismissHint} onOpenCustomize={onOpenCustomize} />
        <p className="m-0 px-[var(--space-2xl)] py-[var(--space-3xl)] text-center text-[length:var(--sz-support)] text-label-2">
          {cards.length
            ? m.customize_prompt_hint()
            : m.no_providers_enabled_hint()}
        </p>
      </>
    );
  }
  const customLayout = layoutMenuActive(layout);
  const preset = activeLayoutPreset(layout);
  const OuterDnd = preset.id === "numbers-condensed" ? GridDnd : VerticalDnd;
  const groups = dashboardGroups(visible, layout, payload.providers, language);
  // Decision 2: the group names itself with the catalog's name; a card without
  // a catalog row (a custom provider) keeps the card's title.
  const nameOf = (group: { id: string; cards: Card[] }) =>
    groups.find((item) => item.id === group.id)?.name ?? groupDisplayName(group, payload.providers);
  const activeCardOf = (group: { id: string; cards: Card[] }) => {
    const id = activeAccountTab(group.cards, layout, group.id, payload.primary);
    return group.cards.find((card) => card.id === id) ?? group.cards[0];
  };
  return (
    <>
    <DashboardBanners hint={hint} payload={payload} onDismissHint={onDismissHint} onOpenCustomize={onOpenCustomize} />
    <OuterDnd
      items={groups.map((group) => group.id)}
      onReorder={(groupIds) => onReorder(expandGroupOrder(groups, groupIds))}
      overlay={(id) => {
        const group = groups.find((item) => item.id === id);
        if (!group) return null;
        const card = activeCardOf(group);
        return (
          <ProviderSection
            card={card}
            group={{ name: nameOf(group), cards: group.cards.map((item) => ({ id: item.id, title: item.title })), activeId: card.id, onSelect: () => {} }}
            layout={layout}
            lifted
            nowMs={nowMs}
          />
        );
      }}
    >
      <div className="flex flex-col gap-[var(--section-gap)]" data-gauge-density={condensedGauges(layout)} data-layout-preset={preset.id}>
        {groups.map((group) => {
          const card = activeCardOf(group);
          const multi = group.cards.length > 1;
          const name = nameOf(group);
          return (
            <SortableItem key={group.id} id={group.id}>
              {({ attributes, listeners }) => {
                const renderCard = (item: Card, title?: string, inGrid = false, cardHandle?: ComponentProps<typeof ProviderSection>["handle"]) => (
                  <ProviderSection
                    account={accountSwitchFor(item.id, payload.accounts)}
                    card={item}
                    title={title || (customLayout && layout.groupAccounts === false ? name : undefined)}
                    gridColumn={inGrid}
                    group={!inGrid
                      ? { name, cards: group.cards.map((entry) => ({ id: entry.id, title: entry.title })), activeId: item.id, onSelect: (cardId) => onSelectAccount(group.id, cardId) }
                      : undefined}
                    handle={inGrid ? cardHandle : { attributes, listeners }}
                    layout={layout}
                    nowMs={nowMs}
                    onCustomize={() => onCustomizeProvider(item.id)}
                    onCopyImage={() => onCopyImage(item.id)}
                    onRowAction={(key, action) => onRowAction(item.id, key, action)}
                    onRowMenuOpenChange={onRowMenuOpenChange}
                    onSwitchAccount={() => {
                      const account = accountSwitchFor(item.id, payload.accounts);
                      if (account) onSwitchAccount(account.vendor, account.label);
                    }}
                    onToggleCollapse={() => onToggleCollapse(item.id)}
                    onToggleShowAs={onToggleShowAs}
                  />
                );
                if (customLayout && layout.gaugeMeters && layout.groupAccounts !== false && multi) {
                  return (
                    <AccountGaugeGrid
                      name={name}
                      cards={group.cards}
                      layout={layout}
                      nowMs={nowMs}
                      handle={{ attributes, listeners }}
                      onReorderAccounts={(cardIds) => onReorder(reorderGroupAccounts(groups, group.id, cardIds))}
                    >
                      {(item, title, cardHandle) => renderCard(item, title, true, cardHandle)}
                    </AccountGaugeGrid>
                  );
                }
                return renderCard(card);
              }}
            </SortableItem>
          );
        })}
      </div>
    </OuterDnd>
    </>
  );
}
