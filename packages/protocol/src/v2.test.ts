import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { parseEnvelopeText } from './envelope.ts'
import { MATERIAL_EXTENSIONS } from './materials.ts'
import { load } from './testing/fixtures.ts'
import { ACTIONS, LAUNCHABLE_APPS, MAX_MATERIAL_BYTES, PHONE_INTENTS_V2, PROGRAM_KINDS, SYSTEM_ONLY_V2, checkIntentV2, checkStateV2 } from './v2.ts'

function check(text: string): string | null {
  const r = parseEnvelopeText(text)
  if (!r.ok) return r.error
  const env = r.env
  if (env.kind === 'intent') {
    const c = checkIntentV2(env.type, env.args)
    return c.ok ? null : c.error
  }
  if (env.kind === 'state' && 'snapshot' in env) {
    const c = checkStateV2(env.snapshot)
    return c.ok ? null : c.error
  }
  return null
}

describe('contracts/fixtures/v2', () => {
  it.each(['constructor', 'toString', '__proto__'])('refuses the kind %s without falling over', (kind) => {
    expect(check(JSON.stringify({ v: 1, id: 'a', ts: 1, kind }))).toContain('unknown kind')
  })

  // Same files as board/crates/tp-protocol (Rust) and tools/tp-arac (JSON Schema).
  it.each(load('v2/valid'))('accepts valid/%s', (_name, text) => {
    expect(check(text)).toBeNull()
  })

  it.each(load('v2/invalid'))('rejects invalid/%s', (_name, text) => {
    expect(check(text)).not.toBeNull()
  })
})

describe('lists copied from contracts/schema/v2', () => {
  const schemaDir = join(import.meta.dirname, '..', '..', '..', 'contracts', 'schema', 'v2')
  const intents = JSON.parse(readFileSync(join(schemaDir, 'intents.schema.json'), 'utf8'))
  const state = JSON.parse(readFileSync(join(schemaDir, 'state.schema.json'), 'utf8'))

  it('match the schema exactly', () => {
    expect(intents.$defs.app.enum).toEqual([...LAUNCHABLE_APPS])
    expect(intents.$defs.action.enum).toEqual([...ACTIONS])
    expect(state.$defs.programKind.enum).toEqual([...PROGRAM_KINDS])
    const ext = intents.properties['system.incoming'].properties
    expect(ext.ext.enum).toEqual(Object.values(MATERIAL_EXTENSIONS).flat())
    expect(ext.size.maximum).toBe(MAX_MATERIAL_BYTES)
  })

  it('know every intent type', () => {
    for (const type of Object.keys(intents.properties)) {
      const r = checkIntentV2(type, {})
      expect(r.ok || !r.error.startsWith('unknown intent type'), type).toBe(true)
    }
  })

  it('list every phone intent once', () => {
    const phone = Object.keys(intents.properties).filter((type) => !SYSTEM_ONLY_V2.has(type))
    expect([...PHONE_INTENTS_V2].sort()).toEqual(phone.sort())
  })
})

describe('checkIntentV2', () => {
  it.each([
    ['audio.set', { volume: null }],
    ['audio.set', { volume: -1 }],
    ['window.close', { id: '4A0000C' }],
    ['window.close', { id: '123456789' }],
    ['link.open', { url: 'file:///etc/passwd' }],
    ['screen.view', { live: 1 }],
    ['desktop.show', []],
    ['system.controller', { name: null, since: 'x' }],
    ['system.approval', { pairingId: null }],
    ['system.approval', { pairingId: 'Qm9hcmRQYWlyaW5nMDAwMQ', outcome: 'approved', code: '1234' }],
    ['scene.idle', {}],
  ])('refuses %s %j', (type, args) => {
    expect(checkIntentV2(type, args).ok).toBe(false)
  })

  it('counts characters, not UTF-16 units, in URLs', () => {
    expect(checkIntentV2('link.open', { url: `https://${'ş'.repeat(2040)}` }).ok).toBe(true)
    expect(checkIntentV2('link.open', { url: `https://${'😀'.repeat(2040)}` }).ok).toBe(true)
    expect(checkIntentV2('link.open', { url: `https://${'ş'.repeat(2041)}` }).ok).toBe(false)
  })
})
