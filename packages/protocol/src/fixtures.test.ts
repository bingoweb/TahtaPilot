import { describe, expect, it } from 'vitest'
import { parseEnvelopeText } from './envelope.ts'
import { load } from './testing/fixtures.ts'

// Cross-language conformance: the same files are tested by board/crates/tp-protocol (Rust).

describe('contracts/fixtures', () => {
  it.each(load('valid'))('accepts valid/%s', (_name, text) => {
    const r = parseEnvelopeText(text)
    expect(r, r.ok ? '' : r.error).toMatchObject({ ok: true })
  })

  it.each(load('invalid'))('rejects invalid/%s', (_name, text) => {
    expect(parseEnvelopeText(text).ok).toBe(false)
  })
})
