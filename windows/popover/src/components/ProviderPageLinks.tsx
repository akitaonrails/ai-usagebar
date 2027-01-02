import type { ComponentPropsWithoutRef, KeyboardEvent, PointerEvent, ReactNode } from "react";
import MdiArrowTopRight from "~icons/mdi/arrow-top-right";
import MdiChartBoxOutline from "~icons/mdi/chart-box-outline";
import MdiCreditCardOutline from "~icons/mdi/credit-card-outline";
import MdiKeyOutline from "~icons/mdi/key-outline";
import MdiOpenInNew from "~icons/mdi/open-in-new";
import MdiViewDashboardOutline from "~icons/mdi/view-dashboard-outline";
import { IconButton } from "@/components/IconButton";
import { useI18n } from "@/lib/i18n";
import { cn } from "@/lib/utils";
import { providerHeaderLinks, sendCommand } from "../model.js";

export type HeaderPages = ReturnType<typeof providerHeaderLinks>;
export type ProviderPage = HeaderPages["icons"][number];

const NO_ICONS: ProviderPage[] = [];

/**
 * The provider pages one unified header carries. A gauge-grid column keeps only
 * its own account page; from the mega density on, extra page icons are hidden.
 */
export function headerPagesFor(
  cardId: string,
  plan: string,
  { gridColumn, alwaysVisibleOnly }: { gridColumn: boolean; alwaysVisibleOnly: boolean },
): HeaderPages {
  const pages = providerHeaderLinks(cardId, plan);
  if (gridColumn) return { status: null, account: pages.account, icons: NO_ICONS };
  if (alwaysVisibleOnly) return { ...pages, icons: NO_ICONS };
  return pages;
}

/** The pages a gauge grid's heading carries: status on the name and extra icons once per group. */
export function gridHeadingPages(cardId: string, alwaysVisibleOnly: boolean): HeaderPages {
  const pages = providerHeaderLinks(cardId, "");
  const icons = alwaysVisibleOnly ? NO_ICONS : pages.icons.filter((page) => page.role !== "account");
  return { status: pages.status, account: null, icons };
}

function openProviderPage(page: ProviderPage) {
  sendCommand("open-url", { url: page.url });
}

// The header is the card's drag handle: clicks on its links must not start a drag,
// while Escape still bubbles up to close/navigate back (v1.59.0).
const stopDrag = {
  onKeyDown: (event: KeyboardEvent) => { if (event.key !== "Escape") event.stopPropagation(); },
  onPointerDown: (event: PointerEvent) => event.stopPropagation(),
};

interface ProviderPageButtonProps extends Omit<ComponentPropsWithoutRef<"button">, "role"> {
  children: ReactNode;
  className?: string;
  label: string;
  page: ProviderPage;
  role: "status" | "account";
}

/** Header text (provider name or plan label) that opens one of the provider's pages. */
export function ProviderPageButton({
  children,
  className,
  label,
  page,
  role,
  onClick,
  onKeyDown,
  onPointerDown,
  ...rest
}: ProviderPageButtonProps) {
  const { metricLabel } = useI18n();
  return (
    <button
      type="button"
      aria-label={`${label} · ${metricLabel(page.label)}`}
      className={cn("provider-page-link plain-btn flex min-w-0 items-center gap-[var(--space-px)]", className)}
      data-provider-page={role}
      {...rest}
      onClick={(event) => {
        onClick?.(event);
        openProviderPage(page);
      }}
      onKeyDown={(event) => {
        onKeyDown?.(event);
        if (event.key !== "Escape") event.stopPropagation();
      }}
      onPointerDown={(event) => {
        onPointerDown?.(event);
        event.stopPropagation();
      }}
    >
      {children}
      <MdiArrowTopRight className="provider-page-arrow size-[var(--icon-mark)] shrink-0 text-label-2" />
    </button>
  );
}

const PAGE_ICONS: Record<string, () => ReactNode> = {
  "API Keys": () => <MdiKeyOutline />,
  Activity: () => <MdiChartBoxOutline />,
  Credits: () => <MdiCreditCardOutline />,
  Dashboard: () => <MdiViewDashboardOutline />,
  Usage: () => <MdiChartBoxOutline />,
};

/** Extra provider pages rendered as compact icon buttons on the header line. */
export function ProviderPageIcons({ pages }: { pages: ProviderPage[] }) {
  const { metricLabel } = useI18n();
  return (
    <>
      {pages.map((page) => (
        <IconButton
          key={page.url}
          className="header-action provider-page-icon"
          label={metricLabel(page.label)}
          onClick={() => openProviderPage(page)}
          {...stopDrag}
        >
          {(PAGE_ICONS[page.label] ?? (() => <MdiOpenInNew />))()}
        </IconButton>
      ))}
    </>
  );
}
