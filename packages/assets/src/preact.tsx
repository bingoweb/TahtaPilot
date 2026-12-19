/** @jsxImportSource preact */
// The phone's icon: the ONLY way to put an icon on its screens (docs/VISUAL.md §2).

import type { IconName } from './index.ts'
import { iconMarkup } from './svg.ts'

export type IconProps = {
  name: IconName
  /** px; phone 24, board >= 40 (docs/VISUAL.md §2) */
  size?: number
  className?: string
  /** Accessible label. Omit for decorative icons next to visible text. */
  label?: string
}

export function Icon({ name, size = 24, className, label }: IconProps) {
  return (
    <span
      className={['tp-icon', className].filter(Boolean).join(' ')}
      role={label ? 'img' : undefined}
      aria-label={label}
      aria-hidden={label ? undefined : true}
      style={{ display: 'inline-flex', width: `${size}px`, height: `${size}px`, lineHeight: 0 }}
      dangerouslySetInnerHTML={{ __html: iconMarkup(name) }}
    />
  )
}
