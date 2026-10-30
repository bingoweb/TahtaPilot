import type { CSSProperties } from 'react'

export type DoodleKind = 'star' | 'sun' | 'wave'

const PATHS: Record<DoodleKind, string> = {
  star: 'M30 4 L37 22 L56 23 L41 35 L46 54 L30 43 L14 54 L19 35 L4 23 L23 22 Z',
  sun: 'M30 18 a12 12 0 1 0 0.1 0 M30 2 V10 M30 50 V58 M2 30 H10 M50 30 H58 M10 10 L16 16 M44 44 L50 50 M50 10 L44 16 M16 44 L10 50',
  wave: 'M6 40 C 16 20, 26 20, 30 34 C 34 48, 46 48, 54 26',
}

/** A small marker doodle for empty board areas (docs/DESIGN.md §5). */
export function Doodle({ kind, color, size = 60, delayMs = 0, style }: { kind: DoodleKind; color: string; size?: number | string; delayMs?: number; style?: CSSProperties }) {
  return (
    <svg className="tp-doodle" width={size} height={size} viewBox="0 0 60 60" aria-hidden="true" style={style}>
      <path className="tp-marker-draw" pathLength={1} d={PATHS[kind]} fill="none" stroke={color} strokeWidth={4} strokeLinecap="round" strokeLinejoin="round" style={{ '--tp-delay': `${delayMs}ms` } as CSSProperties} />
    </svg>
  )
}
