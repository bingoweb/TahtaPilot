import { describe, expect, it } from 'vitest'
import type { BoardState, Origin } from '@tahtapilot/protocol'
import { initialState, reduce } from './reduce.ts'

function apply(state: BoardState, type: string, args: unknown = {}, origin: Origin = 'controller'): BoardState {
  const result = reduce(state, type, args, { origin, now: 0, defaultAttentionMessage: 'Attention' })
  if (!result.ok) throw Error(result.code)
  return result.state
}

describe('screen overlays', () => {
  it('starts shown and accepts blank, freeze and show from board and controller', () => {
    expect(initialState().overlays.screen).toBeNull()
    for (const origin of ['board', 'controller'] as const) {
      const blank = apply(initialState(), 'screen.blank', {}, origin)
      expect(blank.overlays.screen).toEqual({ mode: 'blank' })
      const freeze = apply(blank, 'screen.freeze', {}, origin)
      expect(freeze.overlays.screen).toEqual({ mode: 'freeze', scene: { kind: 'idle' } })
      expect(apply(freeze, 'screen.show', {}, origin).overlays.screen).toBeNull()
    }
  })

  it.each(['screen.blank', 'screen.freeze', 'screen.show'])('rejects args for %s', (type) => {
    expect(reduce(initialState(), type, { extra: 1 }, { origin: 'controller', now: 0, defaultAttentionMessage: 'Attention' }))
      .toMatchObject({ ok: false, code: 'bad_args' })
  })

  it('freezes a playing content scene as a paused copy and preserves it while the live scene changes', () => {
    const playing = apply(apply(initialState(), 'content.open', { materialId: 'AAAAAAAAAAAAAAAAAAAAAA', media: 'video' }), 'content.play')
    const frozen = apply(playing, 'screen.freeze')
    expect(frozen.overlays.screen).toEqual({ mode: 'freeze', scene: { ...playing.scene, playing: false } })
    expect(frozen.scene).toEqual(playing.scene)
    const next = apply(frozen, 'content.open', { materialId: 'BBBBBBBBBBBBBBBBBBBBBB', media: 'image' })
    expect(next.scene).not.toEqual(playing.scene)
    expect(next.overlays.screen).toEqual(frozen.overlays.screen)
    expect(apply(next, 'screen.freeze').overlays.screen).toEqual(frozen.overlays.screen)
    expect(apply(next, 'screen.show').scene).toEqual(next.scene)
  })

  it('preserves blank during content and system updates but clears both modes when control ends', () => {
    for (const type of ['screen.blank', 'screen.freeze']) {
      const hidden = apply(initialState(), type)
      const ready = apply(hidden, 'system.material', { materialId: 'AAAAAAAAAAAAAAAAAAAAAA', status: 'ready', media: 'pdf' }, 'system')
      const controlled = apply(ready, 'system.controller', { name: 'Teacher', since: '2026-12-14T00:00:00Z' }, 'system')
      expect(controlled.overlays.screen).toEqual(hidden.overlays.screen)
      expect(apply(controlled, 'lease.end').overlays.screen).toBeNull()
      expect(apply(controlled, 'system.controller', { name: null }, 'system').overlays.screen).toBeNull()
    }
  })
})
