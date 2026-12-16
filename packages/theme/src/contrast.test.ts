import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'

// docs/DESIGN.md §2 and §8: every text colour stays readable on every surface it is used on (WCAG 2.1).
const css = readFileSync(join(import.meta.dirname, 'tokens.css'), 'utf8')

function token(name: string): string {
  const m = css.match(new RegExp(`${name}:\\s*(#[0-9A-Fa-f]{6})\\s*;`))
  if (!m?.[1]) throw new Error(`missing hex token ${name}`)
  return m[1]
}

function luminance(hex: string): number {
  const channel = (i: number) => {
    const c = Number.parseInt(hex.slice(i, i + 2), 16) / 255
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
  }
  return 0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5)
}

function contrast(a: string, b: string): number {
  const la = luminance(a)
  const lb = luminance(b)
  return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05)
}

// Text sits on the page, on panels, on panel heads and on the soft wells.
const lights = ['--tp-page', '--tp-panel', '--tp-panel-head', '--tp-navy-soft']

describe('token contrast', () => {
  it('body ink is at least 12:1 on every light surface', () => {
    for (const s of lights) expect(contrast(token('--tp-ink'), token(s)), s).toBeGreaterThanOrEqual(12)
  })

  it.each(['--tp-ink-muted', '--tp-navy', '--tp-red', '--tp-green', '--tp-amber'])('%s is at least 4.5:1 on every light surface', (ink) => {
    for (const s of lights) expect(contrast(token(ink), token(s)), `${ink} on ${s}`).toBeGreaterThanOrEqual(4.5)
  })

  it.each([['--tp-red', '--tp-red-soft'], ['--tp-green', '--tp-green-soft'], ['--tp-amber', '--tp-amber-soft']])('%s is at least 4.5:1 on its soft fill', (ink, fill) => {
    expect(contrast(token(ink), token(fill))).toBeGreaterThanOrEqual(4.5)
  })

  it.each(['--tp-navy', '--tp-navy-dark', '--tp-red', '--tp-green'])('white text is at least 4.5:1 on the %s fill', (fill) => {
    expect(contrast(token('--tp-on-navy'), token(fill))).toBeGreaterThanOrEqual(4.5)
  })

  it('the muted header text is at least 4.5:1 on the header band', () => {
    expect(contrast(token('--tp-on-navy-muted'), token('--tp-navy-dark'))).toBeGreaterThanOrEqual(4.5)
  })
})
