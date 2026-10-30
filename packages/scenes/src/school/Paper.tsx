import type { ReactNode } from 'react'

const HOLES = Array.from({ length: 14 }, (_, i) => i)

/** The teacher's squared notebook page (docs/DESIGN.md §5, §7.1). */
export function Paper({ children }: { children?: ReactNode }) {
  return (
    <div className="tp-paper" style={{ position: 'relative', minHeight: '100%' }}>
      <span className="tp-paper__margin" aria-hidden="true" />
      <div className="tp-paper__spiral" aria-hidden="true">{HOLES.map((i) => <span key={i} />)}</div>
      {children}
    </div>
  )
}
