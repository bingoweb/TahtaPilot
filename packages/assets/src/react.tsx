// React wrappers. The ONLY way to put an icon or illustration on screen
// (docs/VISUAL.md §2-3). SVGs are local, trusted build inputs, so inlining is safe;
// inlining is required so illustrations pick up the theme's CSS variables.

import type { CSSProperties } from 'react'
import type { IconName, IllustrationName } from './index.ts'

const iconFiles = import.meta.glob<string>('../icons/*.svg', { query: '?raw', import: 'default', eager: true })
const illustrationFiles = import.meta.glob<string>('../illustrations/*.svg', { query: '?raw', import: 'default', eager: true })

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

export type IllustrationProps = {
  name: IllustrationName
  className?: string
  style?: CSSProperties
}

export function Illustration({ name, className, style }: IllustrationProps) {
  return (
    <div
      className={['tp-illustration', className].filter(Boolean).join(' ')}
      style={{ width: '100%', maxWidth: 320, ...style }}
      dangerouslySetInnerHTML={{ __html: lookup(illustrationFiles, 'illustrations', name) }}
    />
  )
}
