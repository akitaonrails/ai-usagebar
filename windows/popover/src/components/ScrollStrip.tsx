import { useCallback, useLayoutEffect, useRef, useState, type ComponentProps } from "react";
import MdiChevronLeft from "~icons/mdi/chevron-left";
import MdiChevronRight from "~icons/mdi/chevron-right";
import { NO_OVERFLOW, revealKeyboardFocus, stripOverflow, wheelScrollRef } from "@/lib/wheelScroll";

/** Share of the strip's width one arrow click scrolls: short of a page, so a tab that was visible stays as a landmark. */
const ARROW_PAGE = 0.8;

/**
 * A horizontal strip (the Native tab rows) that scrolls sideways when its tabs do not fit, with a
 * small arrow beside each end while they do not. Clicking an arrow scrolls that way; the arrow of
 * an end with nothing more is dimmed and does nothing. The props go to the scrolling element; the
 * mouse wheel and a sideways scroll move it as before, over the arrows too (`wheelScrollRef`, on
 * the wrapper).
 * Side effects: listens to the strip's `scroll`, its size and the focus of its tabs, and to the
 * wheel and the pointer leaving on the wrapper, while mounted.
 *
 * Example: `<ScrollStrip className="native-tabs settings-tabs" role="tablist">…</ScrollStrip>`
 */
export function ScrollStrip({ children, ...strip }: ComponentProps<"div">) {
  const roomRef = useRef<HTMLDivElement | null>(null);
  const stripRef = useRef<HTMLDivElement | null>(null);
  const [overflow, setOverflow] = useState(NO_OVERFLOW);

  const measure = useCallback(() => {
    const node = stripRef.current;
    const room = roomRef.current;
    if (!node || !room) return;
    const { scrollLeft, clientWidth, scrollWidth } = node;
    const roomWidth = room.clientWidth;
    // Arrows already shown stay while the pointer is on the strip; it leaving measures again.
    const pointerOn = room.matches(":hover");
    setOverflow((prev) => {
      const next = stripOverflow(scrollLeft, clientWidth, scrollWidth, roomWidth, prev.overflows && pointerOn);
      return prev.overflows === next.overflows && prev.start === next.start && prev.end === next.end ? prev : next;
    });
  }, []);

  const attach = useCallback((node: HTMLDivElement | null) => {
    stripRef.current = node;
    if (!node) return;
    // The wheel is heard on the wrapper, so over an arrow it scrolls the strip as it did over the
    // tab that was there before the arrows, and not the panel. The parent, not `roomRef`: React
    // attaches a child's ref before its parent's, so `roomRef` is still empty here on mount.
    const area = node.parentElement;
    const detachWheel = wheelScrollRef(node, area);
    area?.addEventListener("mouseleave", measure);
    node.addEventListener("scroll", measure, { passive: true });
    node.addEventListener("focusin", revealKeyboardFocus);
    const resized = new ResizeObserver(measure);
    resized.observe(node);
    return () => {
      detachWheel?.();
      area?.removeEventListener("mouseleave", measure);
      node.removeEventListener("scroll", measure);
      node.removeEventListener("focusin", revealKeyboardFocus);
      resized.disconnect();
      stripRef.current = null;
    };
  }, [measure]);

  // The tabs' widths follow their text, which changes with every report, and no observer on the
  // strip sees its content grow. Measuring after each render covers it.
  useLayoutEffect(measure);

  function page(direction: -1 | 1) {
    const node = stripRef.current;
    node?.scrollBy({ left: direction * node.clientWidth * ARROW_PAGE, behavior: "smooth" });
  }

  // Both arrows stay while the strip overflows, beside it rather than over it: a click where an
  // arrow was must never land on a tab because that arrow went away at its end. Nor because the
  // strip came to fit under the pointer: its arrows then stay until the pointer leaves, dimmed
  // where nothing more is hidden.
  return (
    <div ref={roomRef} className="native-strip" data-more-start={overflow.start || undefined} data-more-end={overflow.end || undefined}>
      {overflow.overflows ? <StripArrow side="start" more={overflow.start} onClick={() => page(-1)} /> : null}
      <div ref={attach} {...strip}>{children}</div>
      {overflow.overflows ? <StripArrow side="end" more={overflow.end} onClick={() => page(1)} /> : null}
    </div>
  );
}

function StripArrow({ side, more, onClick }: { side: "start" | "end"; more: boolean; onClick: () => void }) {
  const Icon = side === "start" ? MdiChevronLeft : MdiChevronRight;
  // A pointer shortcut only: every tab is already reachable by keyboard and by a screen reader,
  // and a tab focused from the keyboard is scrolled wholly into view (`revealKeyboardFocus`). The
  // press must not take focus either, from a tab that has it. An end with nothing more keeps its
  // arrow, dimmed and doing nothing: marked with `data-disabled`, not `disabled`, because React
  // drops a disabled button's `onMouseDown` and focus would fall to the document on its press.
  // Not `inert` either: a click would go through.
  return (
    <button
      type="button"
      className="native-strip-arrow"
      data-side={side}
      data-disabled={more ? undefined : true}
      aria-hidden="true"
      tabIndex={-1}
      onMouseDown={(event) => event.preventDefault()}
      onClick={more ? onClick : undefined}
    >
      <Icon />
    </button>
  );
}
