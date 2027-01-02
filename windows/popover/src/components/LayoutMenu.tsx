import { Fragment } from "react";
import MdiChevronDown from "~icons/mdi/chevron-down";
import MdiSwapHorizontal from "~icons/mdi/swap-horizontal";
import MdiViewDashboardVariantOutline from "~icons/mdi/view-dashboard-variant-outline";
import { Hint } from "@/components/Hint";
import { PopoverWidthControl } from "@/components/PopoverWidthControl";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { useI18n } from "@/lib/i18n";
import type { Payload, PopoverStyle } from "@/lib/types";
import { m } from "@/paraglide/messages.js";
import { layoutsForStyle, resolveLayoutLabel } from "../layoutPresets.js";
import { sendCommand } from "../model.js";

const messages = m as unknown as Record<string, () => string>;

/** True when the Layout menu should include the quick popover width control. */
export function showLayoutMenuWidth(popoverStyle?: PopoverStyle, payload?: Pick<Payload, "os">): boolean {
  return Boolean(popoverStyle && payload && payload.os !== "linux");
}

interface LayoutMenuProps {
  /** Host payload, used to read and update popover width on hosts that support resizing. */
  payload?: Payload;
  /** The active popover style, used to filter style-valid layouts and offer a one-click switch. */
  popoverStyle?: PopoverStyle;
  /** The preset the dashboard draws now. */
  selected: string;
  onSelect: (id: string) => void;
  onSelectPopoverStyle?: (style: PopoverStyle) => void;
}

/**
 * The opt-in footer Layout button: a menu of named dashboard layouts valid for
 * the active popover style, the active one marked. Rendered only when the Layout
 * menu setting is enabled in Settings → Appearance (Classic and Native).
 */
export function LayoutMenu({ payload, popoverStyle, selected, onSelect, onSelectPopoverStyle }: LayoutMenuProps) {
  const { language } = useI18n();
  const presets = layoutsForStyle(popoverStyle);
  const current = presets.find((preset) => preset.id === selected) ?? presets[0];
  const currentName = current ? resolveLayoutLabel(current, language, messages) : selected;
  const label = m.layout_preset({ name: currentName });
  const nextStyle: PopoverStyle = popoverStyle === "native" ? "classic" : "native";
  const nextStyleLabel = m.switch_to_style({ style: nextStyle === "native" ? m.native() : m.classic() });
  const showStyleSwitch = Boolean(popoverStyle && onSelectPopoverStyle);
  const showWidthControl = showLayoutMenuWidth(popoverStyle, payload);
  return (
    <DropdownMenu modal={false}>
      <Hint content={label}>
        <DropdownMenuTrigger asChild>
          <button type="button" aria-label={label} className="capsule-btn footer-layout-button">
            <MdiViewDashboardVariantOutline aria-hidden="true" />
            <MdiChevronDown aria-hidden="true" className="size-[var(--icon-inline)]" />
          </button>
        </DropdownMenuTrigger>
      </Hint>
      <DropdownMenuContent align="end" collisionPadding={12} side="top" sideOffset={6}>
        {showStyleSwitch ? (
          <DropdownMenuItem onSelect={() => onSelectPopoverStyle?.(nextStyle)}>
            <MdiSwapHorizontal aria-hidden="true" />
            <span>{nextStyleLabel}</span>
          </DropdownMenuItem>
        ) : null}
        {showWidthControl && popoverStyle && payload ? (
          <div
            className="footer-layout-width flex items-center justify-between gap-[var(--gap-controls)] px-[var(--menu-item-px)] py-[var(--menu-item-py)]"
            onKeyDown={(event) => { if (event.key !== "Escape") event.stopPropagation(); }}
          >
            <span className="text-[length:var(--sz-control)] text-label-2">{m.popover_width()}</span>
            <PopoverWidthControl
              value={payload.popoverWidth}
              original={payload.popoverWidthDefaults[popoverStyle]}
              error={payload.popoverWidthError}
              onChange={(width) => sendCommand("set-popover-width", { width })}
            />
          </div>
        ) : null}
        {showStyleSwitch || showWidthControl ? <DropdownMenuSeparator /> : null}
        <DropdownMenuRadioGroup value={selected} onValueChange={onSelect}>
          {presets.map((preset, index) => (
            <Fragment key={preset.id}>
              <DropdownMenuRadioItem value={preset.id}>
                {resolveLayoutLabel(preset, language, messages)}
              </DropdownMenuRadioItem>
              {index === 0 ? <DropdownMenuSeparator /> : null}
            </Fragment>
          ))}
        </DropdownMenuRadioGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
