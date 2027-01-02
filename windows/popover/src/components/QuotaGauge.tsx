import { useId, type ReactNode } from "react";

interface ArcProps {
  used: number;
  tick: number | null;
  children?: ReactNode;
}

/**
 * The gauge's arc alone: the track, the consumed share and the pace tick. Its
 * size and colour come from the element around it, so the full-size gauge and
 * the condensed cells draw the same arc.
 */
export function GaugeArc({ used, tick, children }: ArcProps) {
  const gradient = useId();
  const radius = 52;
  const circumference = 2 * Math.PI * radius;
  const arc = circumference * (210 / 360);
  const fill = Number.isFinite(used) ? Math.min(100, Math.max(0, used)) : 0;
  const angle = tick === null ? 0 : (165 + Math.min(100, Math.max(0, tick)) * 2.1) * Math.PI / 180;
  return (
    <svg viewBox="0 0 160 94" aria-hidden="true">
      <defs><linearGradient id={gradient} x1="0" y1="1" x2="1" y2="0">
        <stop offset="0%" stopColor="var(--quota-gauge-color)" stopOpacity=".6" />
        <stop offset="100%" stopColor="var(--quota-gauge-color)" />
      </linearGradient></defs>
      <circle cx="80" cy="62" r={radius} className="quota-gauge-track" strokeDasharray={`${arc} ${circumference}`} transform="rotate(165 80 62)" />
      {fill > 0 ? <circle cx="80" cy="62" r={radius} className="quota-gauge-fill" stroke={`url(#${gradient})`}
        strokeDasharray={`${arc * fill / 100} ${circumference}`} transform="rotate(165 80 62)" /> : null}
      {tick !== null ? <line className="quota-gauge-tick" x1={80 + 46 * Math.cos(angle)} y1={62 + 46 * Math.sin(angle)}
        x2={80 + 58 * Math.cos(angle)} y2={62 + 58 * Math.sin(angle)} /> : null}
      {children}
    </svg>
  );
}

/** A gauge's figure as text; a reading that is not a number shows as a dash. */
export function gaugeFigure(shown: number): string {
  return Number.isFinite(shown) ? `${Math.round(shown)}%` : "—";
}

interface NumberProps {
  shown: number;
  color: string;
}

/** The gauge's reading without its arc: the figure alone, in the colour the arc would have. */
export function QuotaNumber({ shown, color }: NumberProps) {
  return <span className="quota-number" data-color={color}>{gaugeFigure(shown)}</span>;
}

interface Props {
  used: number;
  shown: number;
  caption: string;
  color: string;
  tick: number | null;
}

/** The arc always represents consumption, matching the linear meter's semantics. */
export function QuotaGauge({ used, shown, caption, color, tick }: Props) {
  return (
    <div className="quota-gauge" data-color={color}>
      <GaugeArc used={used} tick={tick}>
        <g className="quota-gauge-readout" textAnchor="middle">
          <text className="quota-gauge-value" x="80" y="59">{gaugeFigure(shown)}</text>
          <text className="quota-gauge-caption" x="80" y="77">{caption}</text>
        </g>
      </GaugeArc>
    </div>
  );
}
