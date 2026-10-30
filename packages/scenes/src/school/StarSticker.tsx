import type { CSSProperties } from 'react'

/** A gold star sticker, pressed on after approval (docs/DESIGN.md §5). */
export function StarSticker({ size = 76, style }: { size?: number; style?: CSSProperties }) {
  return (
    <svg className="tp-sticker" width={size} height={size} viewBox="0 0 60 60" aria-hidden="true" style={{ transform: 'rotate(12deg)', ...style }}>
      <path d="M30 3 L38 21 L57 22 L42 35 L47 55 L30 44 L13 55 L18 35 L3 22 L22 21 Z" fill="var(--tp-star)" stroke="#D99A12" strokeWidth={2.5} strokeLinejoin="round" />
      <path d="M22 18 L26 12" stroke="#FFF3C4" strokeWidth={3} strokeLinecap="round" />
    </svg>
  )
}
