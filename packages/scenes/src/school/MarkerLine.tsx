import type { CSSProperties } from 'react'

export type MarkerLineProps = {
  d: string
  color: string
  width: number
  viewBox: string
  w: number | string
  h: number | string
  delayMs?: number
  loop?: boolean
  className?: string
  style?: CSSProperties
}

/** A line drawn by a pen or marker: underline, tick, circle, arrow (docs/DESIGN.md §5–§6). */
export function MarkerLine({ d, color, width, viewBox, w, h, delayMs = 0, loop = false, className, style }: MarkerLineProps) {
  return (
    <svg className={className} width={w} height={h} viewBox={viewBox} aria-hidden="true" style={style}>
      <path
        className={loop ? 'tp-circle-wait' : 'tp-marker-draw'}
        pathLength={1}
        d={d}
        fill="none"
        stroke={color}
        strokeWidth={width}
        strokeLinecap="round"
        strokeLinejoin="round"
        style={{ '--tp-delay': `${delayMs}ms` } as CSSProperties}
      />
    </svg>
  )
}
