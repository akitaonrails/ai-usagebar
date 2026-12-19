import type { ComponentType, SVGProps } from "react";

import AnthropicMark from "~icons/aiub/anthropic";
import AnthropicApiMark from "~icons/aiub/anthropic_api";
import AntigravityMark from "~icons/aiub/antigravity";
import CopilotMark from "~icons/aiub/copilot";
import CursorMark from "~icons/aiub/cursor";
import DeepseekMark from "~icons/aiub/deepseek";
import GrokMark from "~icons/aiub/grok";
import GrokbotMark from "~icons/aiub/grokbot";
import DevinMark from "~icons/aiub/devin";
import KiloMark from "~icons/aiub/kilo";
import KiroMark from "~icons/aiub/kiro";
import MuseCodeMark from "~icons/aiub/muse-code";
import NousMark from "~icons/aiub/nous";
import NovitaMark from "~icons/aiub/novita";
import OllamaMark from "~icons/aiub/ollama";
import KimiMark from "~icons/aiub/kimi";
import MinimaxMark from "~icons/aiub/minimax";
import MoonshotMark from "~icons/aiub/moonshot";
import OpenaiMark from "~icons/aiub/openai";
import OpencodeGoMark from "~icons/aiub/opencode-go";
import OpenkodoMark from "~icons/aiub/openkodo";
import OpenrouterMark from "~icons/aiub/openrouter";
import ZaiMark from "~icons/aiub/zai";

import { cn } from "@/lib/utils";

type Mark = ComponentType<SVGProps<SVGSVGElement>>;

const MARKS: Record<string, Mark> = {
  anthropic: AnthropicMark,
  anthropic_api: AnthropicApiMark,
  antigravity: AntigravityMark,
  copilot: CopilotMark,
  cursor: CursorMark,
  deepseek: DeepseekMark,
  grok: GrokMark,
  grokbot: GrokbotMark,
  devin: DevinMark,
  kilo: KiloMark,
  kiro: KiroMark,
  "muse-code": MuseCodeMark,
  nous: NousMark,
  novita: NovitaMark,
  ollama: OllamaMark,
  kimi: KimiMark,
  minimax: MinimaxMark,
  moonshot: MoonshotMark,
  openai: OpenaiMark,
  "opencode-go": OpencodeGoMark,
  openkodo: OpenkodoMark,
  openrouter: OpenrouterMark,
  // SuperGrok is xAI's Grok plan: same mark (the menu bar's `tray/marks.rs` agrees).
  supergrok: GrokMark,
  zai: ZaiMark,
};

interface ProviderIconProps {
  className?: string;
  /** Pixel size, or a CSS length such as `var(--sz-icon)`. */
  size?: number | string;
  slug: string;
  /** The brand's `#rrggbb` (validated by `hexColor`), or "" to keep the class's tint. */
  tint?: string;
  title: string;
}

/**
 * ProviderIcon: the provider's mark filled with the gray icon tint, or two-letter initials.
 * With a `tint`, the mark takes the brand color a fifth of the way toward the label color:
 * darker on a light panel, lighter on a dark one, and muted enough that an orange brand
 * never reads as an orange warning.
 */
export function ProviderIcon({ className, size = "var(--icon-card)", slug, tint = "", title }: ProviderIconProps) {
  const Mark = MARKS[slug];
  const length = typeof size === "number" ? `${size}px` : size;

  if (Mark) {
    const color = tint ? `color-mix(in oklab, ${tint} 80%, var(--label-1))` : undefined;
    return <Mark aria-hidden className={cn("shrink-0", className)} style={{ color, height: length, width: length }} />;
  }

  const initials = title.trim().slice(0, 2).toUpperCase() || "?";

  return (
    <span
      aria-hidden
      className={cn(
        "grid shrink-0 place-items-center rounded-[var(--radius-xs)] bg-[var(--fill-quaternary)] font-bold text-[var(--label-2)]",
        className,
      )}
      style={{ fontSize: `calc(${length} * 0.5)`, height: length, width: length }}
    >
      {initials}
    </span>
  );
}
