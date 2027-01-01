/**
 * Lets a plain vertical mouse wheel scroll a horizontal strip (the Native tab rows) while it
 * overflows. The wheel is heard on `area`, the strip's wrapper, which also holds the arrows beside
 * the strip: over an arrow the wheel scrolls the strip, not the page. Trackpads are left alone:
 * their vertical swipe keeps scrolling the page. A sideways scroll (a trackpad swipe, a tilting
 * wheel) scrolls the strip natively over its tabs; over an arrow it is passed to the strip. The
 * listener is native and non-passive because React's `onWheel` cannot `preventDefault`, and the
 * page must not scroll vertically under a strip that consumed the wheel. Called from the strip's
 * callback ref, which returns this cleanup: React 19 runs it when the strip unmounts, so a strip
 * that mounts later is still covered.
 *
 * Example: `wheelScrollRef(strip, strip.parentElement)`
 */
export function wheelScrollRef(strip: HTMLElement | null, area: HTMLElement | null = strip) {
  if (!strip || !area) return;
  // The browser scrolls sideways only the element under the pointer: over a tab, the strip itself,
  // and it must not move twice; over an arrow, beside the strip, nothing, so it is done here.
  function scrollSideways(event: WheelEvent) {
    if (!strip || strip.contains(event.target as Node | null)) return;
    event.preventDefault();
    strip.scrollLeft += event.deltaX;
  }
  function onWheel(event: WheelEvent) {
    if (!strip || strip.scrollWidth <= strip.clientWidth) return;
    if (Math.abs(event.deltaY) <= Math.abs(event.deltaX)) {
      scrollSideways(event);
      return;
    }
    // A mouse wheel reports whole notches (WebKit and Chromium both expose them as multiples of
    // 120 in `wheelDeltaY`); a trackpad's vertical swipe does not, and must scroll the page.
    const notches = (event as WheelEvent & { wheelDeltaY?: number }).wheelDeltaY;
    const mouseWheel = notches === undefined ? event.deltaMode !== WheelEvent.DOM_DELTA_PIXEL : notches !== 0 && notches % 120 === 0;
    if (!mouseWheel) return;
    event.preventDefault();
    strip.scrollLeft += event.deltaY;
  }
  area.addEventListener("wheel", onWheel, { passive: false });
  return () => area.removeEventListener("wheel", onWheel);
}

/** Whether a horizontal strip needs its arrows, and which of its ends still hide content. */
export interface StripOverflow {
  overflows: boolean;
  start: boolean;
  end: boolean;
}

export const NO_OVERFLOW: StripOverflow = { overflows: false, start: false, end: false };

/**
 * Whether a horizontal strip overflows the room it has without arrows, and which of its ends can
 * still be scrolled to, from its scroll position, its visible and total widths, and that room.
 * The arrows sit beside the strip and take room from it, so the room decides: content that fits
 * it once the arrows are gone must not keep them. One pixel of slack on each end: `scrollLeft` is
 * fractional at scale factors other than 100%, so a strip scrolled all the way can stop a fraction
 * short. `keepArrows` holds the arrows the strip already shows while the pointer is on it: content
 * that comes to fit under the pointer keeps them, dimmed where nothing more is hidden, because
 * their going would put a tab where an arrow was.
 *
 * Example: `stripOverflow(0, 300, 520, 340)` is `{ overflows: true, start: false, end: true }`.
 */
export function stripOverflow(scrollLeft: number, clientWidth: number, scrollWidth: number, roomWidth: number, keepArrows = false): StripOverflow {
  if (scrollWidth <= roomWidth + 1 && !keepArrows) return NO_OVERFLOW;
  return { overflows: true, start: scrollLeft > 1, end: scrollLeft + clientWidth < scrollWidth - 1 };
}

/**
 * Brings a tab focused from the keyboard wholly into view, clear of the strip's fades: the strip's
 * `scroll-padding-inline` is the fade's width, and `scrollIntoView` keeps to it. The browser's own
 * focus scroll does not: in Chromium a tab with 40 of its 68 px in view stays where it is, cut at
 * the edge and under the fade. A tab focused by a click (no `:focus-visible`) is left alone: the
 * strip must not move under the pointer, where the second click of a double-click would land on
 * the next tab. Listens to the strip's `focusin`.
 *
 * Example: `strip.addEventListener("focusin", revealKeyboardFocus)`
 */
export function revealKeyboardFocus(event: FocusEvent): void {
  const tab = event.target as Element | null;
  if (!tab?.matches(":focus-visible")) return;
  tab.scrollIntoView({ block: "nearest", inline: "nearest" });
}
