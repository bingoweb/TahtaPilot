import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { parseEnvelopeText } from './envelope.ts'

// Cross-language conformance: the same files are tested by board/crates/tp-protocol (Rust).
const root = join(import.meta.dirname, '..', '..', '..', 'contracts', 'fixtures')

function load(dir: 'valid' | 'invalid') {
  const files = readdirSync(join(root, dir)).filter((f) => f.endsWith('.json'))
  expect(files.length).toBeGreaterThan(0)
  return files.map((f) => [f, readFileSync(join(root, dir, f), 'utf8')] as const)
}

describe('contracts/fixtures', () => {
  it.each(load('valid'))('accepts valid/%s', (_name, text) => {
    const r = parseEnvelopeText(text)
    expect(r, r.ok ? '' : r.error).toMatchObject({ ok: true })
  })

  it.each(load('invalid'))('rejects invalid/%s', (_name, text) => {
    expect(parseEnvelopeText(text).ok).toBe(false)
  })
})
