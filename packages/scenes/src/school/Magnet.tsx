import type { CSSProperties } from 'react'

/** A round board magnet that clicks on (docs/DESIGN.md §5–§6). */
export function Magnet({ color, delayMs = 0, style }: { color: string; delayMs?: number; style?: CSSProperties }) {
  return <span className="tp-magnet tp-magnet-snap" aria-hidden="true" style={{ background: color, animationDelay: `${500 + delayMs}ms`, ...style }} />
}
