import type { ReactNode } from 'react'

/** A highlighter stroke behind the key words (docs/DESIGN.md §5). */
export function Highlight({ children, animate = true }: { children?: ReactNode; animate?: boolean }) {
  return <span className={animate ? 'tp-highlight tp-highlight-in' : 'tp-highlight'}>{children}</span>
}
