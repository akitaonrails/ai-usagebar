import type { ComponentProps, PointerEvent as ReactPointerEvent, ReactNode } from "react";
import { ProviderSection, ProviderSectionHeader } from "./ProviderSection";
import { gridHeadingPages } from "./ProviderPageLinks";
import { GridDnd, SortableItem, VerticalDnd } from "./dnd";
import type { Card, Layout } from "@/lib/types";
import { useI18n } from "@/lib/i18n";
import { wheelScrollRef } from "@/lib/wheelScroll";
import { accountLabel, condensedGauges } from "../model.js";
import { activeLayoutPreset } from "../layoutPresets.js";

type SectionHandle = ComponentProps<typeof ProviderSection>["handle"];

interface Props {
  name: string;
  cards: Card[];
  layout: Layout;
  nowMs: number;
  handle?: SectionHandle;
  onReorderAccounts?: (cardIds: string[]) => void;
  children: (card: Card, title: string, handle?: SectionHandle) => ReactNode;
}

function isolateHandle(handle: SectionHandle): SectionHandle {
  if (!handle?.listeners) return handle;
  const { onPointerDown, ...rest } = handle.listeners;
  return {
    attributes: handle.attributes,
    listeners: {
      ...rest,
      onPointerDown: (event: ReactPointerEvent<HTMLElement>) => {
        event.stopPropagation();
        onPointerDown?.(event);
      },
    },
  };
}

/**
 * One provider's accounts under a single heading, each keeping its own metrics. At the normal
 * gauge size they sit side by side and scroll instead of shrinking beyond readability; at a
 * condensed density they stack. The heading carries the provider's status and extra pages once;
 * each account's plan label opens its own account page.
 */
export function AccountGaugeGrid({ name, cards, layout, nowMs, handle, onReorderAccounts, children }: Props) {
  const { language } = useI18n();
  const density = condensedGauges(layout);
  const preset = activeLayoutPreset(layout);
  const pages = gridHeadingPages(cards[0].id, density === "mega" || density === "giga" || density === "tera");
  // Plans, errors and freshness belong to each account, never to the whole group.
  const incident = cards.map((card) => card.incident).find(Boolean) || null;
  const heading = { ...cards[0], plan: "", stale: false, errorTitle: "", errorDetail: "", warning: null, incident };
  const canReorder = Boolean(onReorderAccounts && cards.length > 1 && density && density !== "tera");
  const Dnd = preset.id === "numbers-condensed" ? GridDnd : VerticalDnd;

  return (
    <section
      className="account-gauge-group"
      data-account-group={name}
      data-gauge-density={density}
      data-layout-preset={preset.id}
    >
      <ProviderSectionHeader card={heading} compactHeader title={name} handle={handle} nowMs={nowMs} pages={pages} />
      {canReorder && onReorderAccounts ? (
        <Dnd
          items={cards.map((card) => card.id)}
          onReorder={onReorderAccounts}
          overlay={(id) => {
            const card = cards.find((item) => item.id === id);
            return card ? <div className="account-gauge-column">{children(card, accountLabel(card, name, language))}</div> : null;
          }}
        >
          <div className="account-gauge-grid" ref={wheelScrollRef} role="group" aria-label={name} tabIndex={0}>
            {cards.map((card) => (
              <SortableItem key={card.id} id={card.id} className="account-gauge-column">
                {({ attributes, listeners }) =>
                  children(card, accountLabel(card, name, language), isolateHandle({ attributes, listeners }))
                }
              </SortableItem>
            ))}
          </div>
        </Dnd>
      ) : (
        <div className="account-gauge-grid" ref={wheelScrollRef} role="group" aria-label={name} tabIndex={0}>
          {cards.map((card) => (
            <div key={card.id} className="account-gauge-column">
              {children(card, accountLabel(card, name, language))}
            </div>
          ))}
        </div>
      )}
    </section>
  );
}
