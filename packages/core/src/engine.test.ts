import { describe, expect, it } from 'vitest'
import type { IntentEnvelope, StateEnvelope } from '@tahtapilot/protocol'
import { SceneEngine } from './engine.ts'
import { IntentLedger } from './ledger.ts'
import { applyPatch } from './patch.ts'
import { initialState } from './reduce.ts'

const NOW = 1_800_000_000_000
let seq = 0
const intent = (type: string, args: Record<string, unknown> = {}, id?: string): IntentEnvelope => ({
  v: 1,
  kind: 'intent',
  id: id ?? `test-intent-${String(++seq).padStart(8, '0')}`,
  baseRev: 0,
  type,
  args,
})

const newEngine = () => new SceneEngine({ defaultAttentionMessage: 'Bana bakın' })

describe('SceneEngine', () => {
  it('increments rev and emits a patch on success', () => {
    const e = newEngine()
    const out = e.handle(intent('attention.show'), 'controller', NOW)
    expect(out.ack).toEqual({ v: 1, kind: 'ack', id: expect.any(String), ok: true, rev: 1 })
    expect(out.state).toEqual({
      v: 1,
      kind: 'state',
      rev: 1,
      patch: [{ op: 'replace', path: '/scene', value: { kind: 'attention', message: 'Bana bakın' } }],
    })
  })

  it('never applies the same intent id twice', () => {
    const e = newEngine()
    const env = intent('timer.start', { durationMs: 60_000 }, 'same-id-0000000001')
    const first = e.handle(env, 'controller', NOW)
    const second = e.handle(env, 'controller', NOW + 5_000)
    expect(second.ack).toEqual(first.ack)
    expect(second.state).toBeNull()
    expect(e.state.rev).toBe(1)
  })

  it('does not bump rev on rejection', () => {
    const e = newEngine()
    const out = e.handle(intent('timer.pause'), 'controller', NOW)
    expect(out.ack).toMatchObject({ ok: false, code: 'invalid_state' })
    expect(out.state).toBeNull()
    expect(e.state.rev).toBe(0)
  })

  it('receiver reconstructs the same state from patches', () => {
    const e = newEngine()
    let mirror = initialState()
    const apply = (s: StateEnvelope | null) => {
      if (s && 'patch' in s) mirror = applyPatch(mirror, s.patch, s.rev)
    }
    apply(e.handle(intent('attention.show', { message: 'Sessiz çalışma' }), 'controller', NOW).state)
    apply(e.handle(intent('timer.start', { durationMs: 120_000 }), 'board', NOW).state)
    apply(e.handle(intent('timer.adjust', { deltaMs: 60_000 }), 'controller', NOW + 1_000).state)
    apply(e.tick(NOW + 500_000))
    expect(mirror).toEqual(e.state)
    expect(mirror.overlays.timer?.status).toBe('done')
  })

  it('snapshot is a deep copy', () => {
    const e = newEngine()
    const snap = e.snapshot()
    if (!('snapshot' in snap)) throw new Error('expected snapshot')
    snap.snapshot.scene = { kind: 'attention', message: 'x' }
    expect(e.state.scene.kind).toBe('idle')
  })
})

describe('IntentLedger', () => {
  it('evicts beyond capacity', () => {
    const l = new IntentLedger()
    for (let i = 0; i < IntentLedger.CAPACITY + 10; i++) {
      l.remember({ v: 1, kind: 'ack', id: `id-${String(i).padStart(14, '0')}`, ok: true, rev: i })
    }
    expect(l.size).toBe(IntentLedger.CAPACITY)
    expect(l.get(`id-${String(0).padStart(14, '0')}`)).toBeUndefined()
  })
})
