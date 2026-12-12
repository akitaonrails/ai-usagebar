import { useLayoutEffect } from "react";
import { popoverShortcut, shortcutBlocked } from "../model.js";

/**
 * Calls `onShortcut` for the macOS popover chords (see `popoverShortcut`). It returns whether the
 * chord was its own; only then is the event swallowed, so a digit nobody claims still reaches the page.
 *
 * Capture phase, because buttons in ProviderSection stop keydown propagation before a bubbling
 * listener sees it. No dependency array: the listener is replaced in the same commit that changes
 * the tabs, so it never calls a stale `onShortcut`.
 */
export function usePopoverShortcut(
  os: string,
  enabled: boolean,
  onShortcut: (target: "settings" | number) => boolean,
): void {
  useLayoutEffect(() => {
    if (!enabled) return;
    function onKeyDown(event: KeyboardEvent) {
      // The shortcut recorder preventDefaults the chord it captures.
      if (event.defaultPrevented) return;
      const target = popoverShortcut(event, os);
      if (target === null || shortcutBlocked(document)) return;
      if (onShortcut(target)) {
        event.preventDefault();
        event.stopPropagation();
      }
    }
    document.addEventListener("keydown", onKeyDown, true);
    return () => document.removeEventListener("keydown", onKeyDown, true);
  });
}
