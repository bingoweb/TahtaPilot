// Enforces docs/VISUAL.md on every asset file. Do not weaken these checks to
// let a new asset in; fix the asset.
import { readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { ICON_NAMES, ILLUSTRATION_NAMES } from './index.ts'

const root = join(import.meta.dirname, '..')
const svgs = (dir: string) => readdirSync(join(root, dir)).filter((f) => f.endsWith('.svg')).map((f) => f.slice(0, -4)).sort()
const read = (dir: string, name: string) => readFileSync(join(root, dir, `${name}.svg`), 'utf8')
const HEX = /#[0-9a-fA-F]{3,8}\b/

describe('icons', () => {
  it('registry matches files', () => {
    expect([...ICON_NAMES].sort()).toEqual(svgs('icons'))
  })
  it.each([...ICON_NAMES])('%s follows the icon rules', (name) => {
    const svg = read('icons', name)
    expect(svg).toContain('viewBox="0 0 24 24"')
    expect(svg).toContain('stroke="currentColor"')
    expect(svg).toContain('stroke-width="2"')
    expect(svg).toContain('stroke-linecap="round"')
    expect(svg).not.toMatch(HEX)
    expect(svg).not.toMatch(/<(script|image|foreignObject|style)\b/i)
  })
})

describe('illustrations', () => {
  it('registry matches files', () => {
    expect([...ILLUSTRATION_NAMES].sort()).toEqual(svgs('illustrations'))
  })
  it.each([...ILLUSTRATION_NAMES])('%s follows the illustration rules', (name) => {
    const svg = read('illustrations', name)
    expect(svg).toContain('viewBox="0 0 320 240"')
    expect(svg).toMatch(/aria-label="[^"]+"/)
    expect(svg).not.toMatch(HEX) // colours only through --tp-* variables
    expect(svg).not.toMatch(/<(script|image|foreignObject|style)\b/i)
    const colours = new Set(svg.match(/var\(--tp-[a-z-]+\)/g))
    expect(colours.size).toBeLessThanOrEqual(5)
  })
})

describe('animations', () => {
  const css = readFileSync(join(root, 'animations', 'index.css'), 'utf8')
  it('only .tp-spin, .tp-laser and the two waiting loops run forever', () => {
    const loops = [...css.matchAll(/^\.([a-z-]+)\s*\{[^}]*\binfinite\b/gm)].map((m) => m[1])
    expect(loops.sort()).toEqual(['tp-circle-wait', 'tp-laser', 'tp-ruler-scan', 'tp-spin'])
  })
  it('respects reduced motion centrally', () => {
    expect(css).toContain('@media (prefers-reduced-motion: reduce)')
  })
  it.each(['tp-marker-draw', 'tp-highlight-in', 'tp-tear-off', 'tp-magnet-in', 'tp-magnet-snap', 'tp-stamp-in', 'tp-sticker', 'tp-rewrite', 'tp-bell', 'tp-ruler-scan', 'tp-circle-wait'])('%s exists and stops under reduced motion', (name) => {
    expect(css).toMatch(new RegExp(`^\\.${name}\\s*\\{`, 'm'))
    const reduced = css.slice(css.indexOf('@media (prefers-reduced-motion: reduce)'))
    expect(reduced).toContain(`.${name}`)
  })
})
