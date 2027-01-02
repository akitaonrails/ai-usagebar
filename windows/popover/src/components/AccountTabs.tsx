import { m } from "@/paraglide/messages.js";
import { useI18n } from "@/lib/i18n";
import { SegmentedTabs } from "@/components/SegmentedTabs";
import { wheelScrollRef } from "@/lib/wheelScroll";
import { accountLabel } from "../model.js";

interface AccountTabsProps {
  /** The provider's accounts, in the dashboard's order. */
  cards: Array<{ id: string; title: string; email?: string }>;
  /** The provider's display name; an "… · label" title loses its prefix. */
  providerName: string;
  /** The tab currently shown; a value no account holds falls back to the first one. */
  selected: string;
  onSelect: (id: string) => void;
}

/**
 * The account selector for a provider with several accounts: the host's tab control
 * ([`SegmentedTabs`]) under the card's header, one tab per account — the default account
 * reads the catalog's "Default", an "openai@work" account reads "work" (#454).
 * With one account the caller doesn't draw it at all, so the single-account
 * screen is the old one.
 */
export function AccountTabs({ cards, providerName, selected, onSelect }: AccountTabsProps) {
  const { language } = useI18n();
  const tabs = cards
    .map((card) => ({
      id: String(card.id),
      label: accountLabel(card, providerName, language),
      ...(card.email?.trim() ? { hint: card.email.trim() } : {}),
    }))
    .filter((tab) => tab.id);
  return (
    <SegmentedTabs
      tabs={tabs}
      selected={selected}
      onSelect={onSelect}
      label={m.accounts()}
      className="account-tabs"
      tabClassName="account-tab"
      stripRef={wheelScrollRef}
    />
  );
}
