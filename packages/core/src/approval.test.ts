import { describe, expect, it } from 'vitest'
import { initialState, reduce, type ReduceContext } from './reduce.ts'

const pairingId = 'Qm9hcmRQYWlyaW5nMDAwMQ'
const deviceName = 'Ayşe'
const ctx = (origin: ReduceContext['origin']): ReduceContext => ({
  now: 1_800_000_000_000,
  origin,
  defaultAttentionMessage: 'Bana bakın',
})

describe('approval intents', () => {
  it('system.approval opens and clears the card, system origin only', () => {
    const pending = { pairingId, deviceName }
    const opened = reduce(initialState(), 'system.approval', pending, ctx('system'))
    expect(opened).toEqual({ ok: true, state: { ...initialState(), approval: pending } })
    if (!opened.ok) throw new Error('expected pending approval')

    expect(reduce(opened.state, 'system.approval', { pairingId: null }, ctx('system')))
      .toEqual({ ok: true, state: initialState() })

    for (const origin of ['board', 'controller'] as const) {
      expect(reduce(initialState(), 'system.approval', pending, ctx(origin)))
        .toEqual({ ok: false, code: 'forbidden', message: 'system.approval is system-only' })
    }

    for (const args of [
      { pairingId: 'short', deviceName },
      { pairingId, deviceName: '' },
      { pairingId, deviceName: 'x'.repeat(41) },
      { pairingId },
      { pairingId: null, deviceName: 'A' },
    ]) {
      expect(reduce(initialState(), 'system.approval', args, ctx('system')))
        .toMatchObject({ ok: false, code: 'bad_args' })
    }
  })

  it('approval.decide closes the matching card, board origin only', () => {
    const pending = { pairingId, deviceName }
    const state = { ...initialState(), approval: pending }
    for (const accept of [true, false]) {
      expect(reduce(state, 'approval.decide', { pairingId, accept }, ctx('board')))
        .toEqual({ ok: true, state: initialState() })
    }

    for (const origin of ['controller', 'system'] as const) {
      expect(reduce(state, 'approval.decide', { pairingId, accept: true }, ctx(origin)))
        .toEqual({ ok: false, code: 'forbidden', message: 'approval.decide is board-only' })
    }

    for (const s of [initialState(), state]) {
      const wrongId = s.approval === null ? pairingId : 'Qm9hcmRQYWlyaW5nMDAwMg'
      expect(reduce(s, 'approval.decide', { pairingId: wrongId, accept: true }, ctx('board')))
        .toEqual({ ok: false, code: 'invalid_state', message: 'no such pending approval' })
    }

    for (const args of [
      { pairingId },
      { pairingId, accept: 'yes' },
      { pairingId, accept: true, extra: 1 },
    ]) {
      expect(reduce(state, 'approval.decide', args, ctx('board')))
        .toMatchObject({ ok: false, code: 'bad_args' })
    }
  })
})
