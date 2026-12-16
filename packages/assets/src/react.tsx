// React wrapper. The ONLY way to put an icon on screen (docs/VISUAL.md §2).
// SVGs are local, trusted build inputs, so inlining is safe; inlining lets the
// icon take currentColor and the stroke width from CSS.

import type { CSSProperties } from 'react'
import type { IconName } from './index.ts'

const iconFiles = import.meta.glob<string>('../icons/*.svg', { query: '?raw', import: 'default', eager: true })

function lookup(files: Record<string, string>, dir: string, name: string): string {
  const svg = files[`../${dir}/${name}.svg`]
  if (svg === undefined) throw new Error(`missing asset ${dir}/${name}.svg`)
  return svg
}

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
      dangerouslySetInnerHTML={{ __html: lookup(iconFiles, 'icons', name).replace('<svg ', '<svg width="100%" height="100%" ') }}
    />
  )
}

