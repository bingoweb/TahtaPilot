import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { parseTheme } from './theme.ts'

const dir = join(import.meta.dirname, '..', 'themes')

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
})
