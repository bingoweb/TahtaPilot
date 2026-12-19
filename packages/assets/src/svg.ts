// The icon files as markup. SVGs are local, trusted build inputs, so inlining is safe;
// inlining lets the icon take currentColor and the stroke width from CSS.
import type { IconName } from './index.ts'

const iconFiles = import.meta.glob<string>('../icons/*.svg', { query: '?raw', import: 'default', eager: true })

/** The icon's SVG, sized by the element around it. */
export function iconMarkup(name: IconName): string {
  const svg = iconFiles[`../icons/${name}.svg`]
  if (svg === undefined) throw new Error(`missing asset icons/${name}.svg`)
  return svg.replace('<svg ', '<svg width="100%" height="100%" ')
}
