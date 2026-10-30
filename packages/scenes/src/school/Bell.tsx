import type { CSSProperties } from 'react'

/** The school bell that rings when a timer ends (docs/DESIGN.md §5, §7.7). */
export function Bell({ ringing, size = 80, style }: { ringing: boolean; size?: number | string; style?: CSSProperties }) {
  return (
    <svg className={ringing ? 'tp-bell' : undefined} width={size} viewBox="0 0 80 90" aria-hidden="true" style={style}>
      <path d="M40 8 C 18 8, 14 30, 14 48 L 8 64 H 72 L 66 48 C 66 30, 62 8, 40 8 Z" fill="var(--tp-yellow)" stroke="var(--tp-ink)" strokeWidth={3} />
      <circle cx={40} cy={74} r={8} fill="var(--tp-ink)" />
      <rect x={36} y={0} width={8} height={10} rx={3} fill="var(--tp-ink)" />
    </svg>
  )
}
