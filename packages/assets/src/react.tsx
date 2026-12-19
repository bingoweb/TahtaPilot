// The management screen's icon (computer/tahta-ekran/ui), the last React page.
// It goes when that page moves to Rust (ADR 0026).

import type { CSSProperties } from 'react'
import type { IconName } from './index.ts'
import { iconMarkup } from './svg.ts'

export type IconProps = {
  name: IconName
  /** px; phone 24, board >= 40 (docs/VISUAL.md §2) */
  size?: number
  className?: string
  /** Accessible label. Omit for decorative icons next to visible text. */
  label?: string
  style?: CSSProperties
}

export function Icon({ name, size = 24, className, label, style }: IconProps) {
  return (
    <span
      className={['tp-icon', className].filter(Boolean).join(' ')}
      role={label ? 'img' : undefined}
      aria-label={label}
      aria-hidden={label ? undefined : true}
      style={{ display: 'inline-flex', width: size, height: size, lineHeight: 0, ...style }}
      dangerouslySetInnerHTML={{ __html: iconMarkup(name) }}
    />
  )
}
