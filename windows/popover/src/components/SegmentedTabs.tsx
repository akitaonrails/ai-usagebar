import { useRef, type KeyboardEvent, type Ref } from "react";
import { ScrollStrip } from "@/components/ScrollStrip";
import { cn } from "@/lib/utils";

export interface SegmentedTab {
  id: string;
  label: string;
  /** DOM id of the tab, for a panel's `aria-labelledby`. */
  tabId?: string;
  /** DOM id of the panel the tab shows. */
  panelId?: string;
}

interface SegmentedTabsProps {
  tabs: SegmentedTab[];
  /** The tab shown; a value no tab holds falls back to the first one. */
  selected: string;
  onSelect: (id: string) => void;
  /** Accessible name of the tab list. */
  label: string;
  /** Names the row for its own layout rules (`settings-tabs`, `account-tabs`). */
  className?: string;
  /** Extra class on every tab. */
  tabClassName?: string;
  stripRef?: Ref<HTMLDivElement>;
  /** Show left/right pointer arrows when the strip overflows horizontally. */
  scrollArrows?: boolean;
}

/**
 * A row of text tabs drawn as the host's own tab control. Native styles this markup per OS
 * (`.native-panel .native-tabs`: the macOS segmented control, the Windows pivot, Omarchy's
 * flat row) and Classic draws it as a segmented control with the controls' radius, so every
 * tab row in the popover follows one look per host instead of carrying its own. Arrow keys and
 * Home/End move the selection, with the selected tab as the only tab stop.
 */
export function SegmentedTabs({ tabs, selected, onSelect, label, className, tabClassName, stripRef, scrollArrows = false }: SegmentedTabsProps) {
  const refs = useRef(new Map<string, HTMLButtonElement>());
  const ids = tabs.map((tab) => tab.id);
  const active = ids.includes(selected) ? selected : ids[0];

  function select(id: string) {
    const tab = refs.current.get(id);
    tab?.focus();
    tab?.scrollIntoView({ block: "nearest", inline: "nearest" });
    if (id !== active) onSelect(id);
  }

  function onKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    const index = ids.indexOf(active);
    if (index < 0) return;
    let next: number | null = null;
    if (event.key === "ArrowRight") next = (index + 1) % ids.length;
    else if (event.key === "ArrowLeft") next = (index - 1 + ids.length) % ids.length;
    else if (event.key === "Home") next = 0;
    else if (event.key === "End") next = ids.length - 1;
    if (next === null) return;
    event.preventDefault();
    select(ids[next]);
  }

  const items = tabs.map((tab) => {
    const isSelected = tab.id === active;
    return (
      <button
        key={tab.id}
        ref={(node) => {
          if (node) refs.current.set(tab.id, node);
          else refs.current.delete(tab.id);
        }}
        type="button"
        id={tab.tabId}
        className={cn("native-tab", tabClassName)}
        role="tab"
        aria-controls={tab.panelId}
        aria-selected={isSelected}
        tabIndex={isSelected ? 0 : -1}
        onClick={() => select(tab.id)}
      >
        <span className="native-tab-label" data-text={tab.label}>{tab.label}</span>
      </button>
    );
  });

  if (scrollArrows) {
    return (
      <ScrollStrip className={cn("native-tabs", className)} role="tablist" aria-label={label} onKeyDown={onKeyDown}>
        {items}
      </ScrollStrip>
    );
  }

  return (
    <div ref={stripRef} className={cn("native-tabs", className)} role="tablist" aria-label={label} onKeyDown={onKeyDown}>
      {items}
    </div>
  );
}
