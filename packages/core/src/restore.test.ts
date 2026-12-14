import { describe, expect, it } from 'vitest'
import type { BoardState } from '@tahtapilot/protocol'
import { SceneEngine } from './engine.ts'

const NOW = 1_800_000_000_000
const saved: BoardState = {
  rev: 5,
  scene: { kind: 'attention', message: 'Bana bakın' },
  overlays: { timer: null },
  controller: null,
  approval: null,
  incoming: null,
}

describe('SceneEngine.restore', () => {
  it('adopts only a newer revision and keeps counting from it', () => {
    const e = new SceneEngine({ defaultAttentionMessage: 'Bana bakın' })
    expect(e.restore(saved)).toBe(true)
    expect(e.state).toEqual({ ...saved, overlays: { ...saved.overlays, screen: null } })
    expect(e.state.overlays.screen).toBeNull()
    expect(e.state).not.toBe(saved)
    expect(e.restore({ ...saved, scene: { kind: 'idle' } })).toBe(false)
    const out = e.handle({ v: 1, kind: 'intent', id: 'restore-test-0001', baseRev: 5, type: 'scene.idle', args: {} }, 'controller', NOW)
    expect(out.ack).toEqual({ v: 1, kind: 'ack', id: 'restore-test-0001', ok: true, rev: 6 })
  })

  it('keeps the intent ledger across a restore', () => {
    const e = new SceneEngine({ defaultAttentionMessage: 'Bana bakın' })
    const env = { v: 1, kind: 'intent', id: 'restore-test-0002', baseRev: 0, type: 'attention.show', args: {} } as const
    const first = e.handle(env, 'controller', NOW)
    expect(e.restore({ ...saved, rev: 9 })).toBe(true)
    expect(e.handle(env, 'controller', NOW)).toEqual({ ack: first.ack, state: null })
  })
})
