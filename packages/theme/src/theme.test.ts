import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { defaultTheme, themeById } from './index.ts'
import { applyTheme, parseTheme } from './theme.ts'

const dir = join(import.meta.dirname, '..', 'themes')
const sahinSevin = JSON.parse(readFileSync(join(dir, 'sahin-sevin.json'), 'utf8')) as Record<string, unknown>

describe('theme packs', () => {
  it.each(readdirSync(dir).filter((f) => f.endsWith('.json')))('%s is valid', (file) => {
    const r = parseTheme(JSON.parse(readFileSync(join(dir, file), 'utf8')))
    expect(r, r.ok ? '' : r.error).toMatchObject({ ok: true })
  })

  it('rejects a non-hex colour', () => {
    const r = parseTheme({
      id: 'x', schoolName: 'X', shortMark: 'X', attentionMessage: 'Bana bakın',
      colors: { accent: 'blue', accentInk: '#ffffff', surface: '#000000', ink: '#ffffff' },
    })
    expect(r.ok).toBe(false)
  })

  it('parseTheme accepts optional png logo', () => {
    expect(parseTheme({ ...sahinSevin, logo: 'sahin-sevin-logo.png' })).toMatchObject({
      ok: true, theme: { logo: 'sahin-sevin-logo.png' },
    })
    expect(parseTheme(sahinSevin)).toMatchObject({ ok: true })
  })

  it('parseTheme accepts optional webp logo', () => {
    expect(parseTheme({ ...sahinSevin, logo: 'sahin-sevin-logo.webp' })).toMatchObject({
      ok: true, theme: { logo: 'sahin-sevin-logo.webp' },
    })
    expect(parseTheme({ ...sahinSevin, logo: '../sahin-sevin-logo.webp' })).toEqual({ ok: false, error: 'logo invalid' })
  })

  it('parseTheme rejects logo with a path or another extension', () => {
    for (const logo of ['../sahin-sevin-logo.png', 'sahin-sevin-logo.gif']) {
      expect(parseTheme({ ...sahinSevin, logo })).toEqual({ ok: false, error: 'logo invalid' })
    }
  })

  it('parseTheme drops unknown fields and logoUrl', () => {
    const result = parseTheme({ ...sahinSevin, logo: 'sahin-sevin-logo.png', logoUrl: '/bad.png', extra: true })
    expect(result.ok).toBe(true)
    if (!result.ok) return
    expect(result.theme).toEqual({ ...sahinSevin, logo: 'sahin-sevin-logo.png' })
  })

  it('themeById returns sahin-sevin with a logo url', () => {
    const theme = themeById('sahin-sevin')
    expect(theme.logo).toBe('sahin-sevin-logo.webp')
    expect(theme.logoUrl).toMatch(/\.webp$/)
  })

  it('themeById falls back to default for unknown id', () => {
    expect(themeById('unknown')).toBe(defaultTheme)
    expect(themeById(undefined)).toBe(defaultTheme)
  })
})

describe('applyTheme', () => {
  it('applyTheme sets only the school accent', () => {
    const set: [string, string][] = []
    const el = { style: { setProperty: (name: string, value: string) => { set.push([name, value]) } } } as unknown as HTMLElement
    applyTheme(el, themeById('sahin-sevin'))
    expect(set).toEqual([['--tp-school-accent', '#2D8CFF']])
  })
})
