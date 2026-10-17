import { describe, expect, it } from 'vitest'
import type { BoardState } from '@tahtapilot/protocol'
import { initialState, reduce, settleTimer, type ReduceContext } from './reduce.ts'

const NOW = 1_800_000_000_000
const ctx = (over: Partial<ReduceContext> = {}): ReduceContext => ({
  now: NOW,
  origin: 'controller',
  defaultAttentionMessage: 'Bana bakın',
  ...over,
})

function ok(r: ReturnType<typeof reduce>): BoardState {
  if (!r.ok) throw new Error(`expected ok, got ${r.code}: ${r.message}`)
  return r.state
}

function code(r: ReturnType<typeof reduce>): string {
  if (r.ok) throw new Error('expected rejection')
  return r.code
}

const running = (s: BoardState) => ok(reduce(s, 'timer.start', { durationMs: 300_000 }, ctx()))

describe('reduce: general', () => {
  it('rejects unknown types without throwing', () => {
    expect(code(reduce(initialState(), 'scoreboard.open', {}, ctx()))).toBe('unknown_type')
  })
  it('rejects non-object args', () => {
    expect(code(reduce(initialState(), 'scene.idle', [] as unknown, ctx()))).toBe('bad_args')
  })
  it('does not mutate the input state', () => {
    const s = initialState()
    const frozen = JSON.stringify(s)
    reduce(s, 'attention.show', {}, ctx())
    expect(JSON.stringify(s)).toBe(frozen)
  })
})

describe('scene.idle', () => {
  it('returns to idle', () => {
    const s = ok(reduce(initialState(), 'attention.show', {}, ctx()))
    expect(ok(reduce(s, 'scene.idle', {}, ctx())).scene).toEqual({ kind: 'idle' })
  })
  it('rejects args', () => {
    expect(code(reduce(initialState(), 'scene.idle', { x: 1 }, ctx()))).toBe('bad_args')
  })
})

describe('attention.show / attention.hide', () => {
  it('uses the theme default message', () => {
    expect(ok(reduce(initialState(), 'attention.show', {}, ctx())).scene).toEqual({ kind: 'attention', message: 'Bana bakın' })
  })
  it('accepts a custom message and trims it', () => {
    const s = ok(reduce(initialState(), 'attention.show', { message: '  Sessiz çalışma  ' }, ctx()))
    expect(s.scene).toEqual({ kind: 'attention', message: 'Sessiz çalışma' })
  })
  it('rejects a too long message', () => {
    expect(code(reduce(initialState(), 'attention.show', { message: 'x'.repeat(121) }, ctx()))).toBe('bad_args')
  })
  it('hide requires attention', () => {
    expect(code(reduce(initialState(), 'attention.hide', {}, ctx()))).toBe('invalid_state')
    const s = ok(reduce(initialState(), 'attention.show', {}, ctx()))
    expect(ok(reduce(s, 'attention.hide', {}, ctx())).scene.kind).toBe('idle')
  })
})

describe('timer', () => {
  it('start sets endsAt from board time', () => {
    expect(running(initialState()).overlays.timer).toEqual({ status: 'running', durationMs: 300_000, endsAt: NOW + 300_000 })
  })
  it('start rejects out-of-range durations', () => {
    for (const d of [0, 999, 7_200_001, 1.5, '300000']) {
      expect(code(reduce(initialState(), 'timer.start', { durationMs: d }, ctx()))).toBe('bad_args')
    }
  })
  it('pause and resume keep remaining time', () => {
    const s = running(initialState())
    const paused = ok(reduce(s, 'timer.pause', {}, ctx({ now: NOW + 60_000 })))
    expect(paused.overlays.timer).toEqual({ status: 'paused', durationMs: 300_000, remainingMs: 240_000 })
    const resumed = ok(reduce(paused, 'timer.resume', {}, ctx({ now: NOW + 100_000 })))
    expect(resumed.overlays.timer).toEqual({ status: 'running', durationMs: 300_000, endsAt: NOW + 340_000 })
  })
  it('pause requires a running timer, resume a paused one', () => {
    expect(code(reduce(initialState(), 'timer.pause', {}, ctx()))).toBe('invalid_state')
    expect(code(reduce(running(initialState()), 'timer.resume', {}, ctx()))).toBe('invalid_state')
  })
  it('adjust extends a running timer', () => {
    const s = ok(reduce(running(initialState()), 'timer.adjust', { deltaMs: 60_000 }, ctx()))
    expect(s.overlays.timer).toEqual({ status: 'running', durationMs: 360_000, endsAt: NOW + 360_000 })
  })
  it('adjust below zero finishes the timer', () => {
    const s = ok(reduce(running(initialState()), 'timer.adjust', { deltaMs: -600_000 }, ctx()))
    expect(s.overlays.timer?.status).toBe('done')
  })
  it('adjust rejects zero and missing timer', () => {
    expect(code(reduce(running(initialState()), 'timer.adjust', { deltaMs: 0 }, ctx()))).toBe('bad_args')
    expect(code(reduce(initialState(), 'timer.adjust', { deltaMs: 1000 }, ctx()))).toBe('invalid_state')
  })
  it('clear removes the timer', () => {
    expect(ok(reduce(running(initialState()), 'timer.clear', {}, ctx())).overlays.timer).toBeNull()
    expect(code(reduce(initialState(), 'timer.clear', {}, ctx()))).toBe('invalid_state')
  })
  it('settleTimer marks an expired timer as done', () => {
    const s = running(initialState())
    expect(settleTimer(s, NOW + 299_999)).toBeNull()
    expect(settleTimer(s, NOW + 300_000)?.overlays.timer).toEqual({ status: 'done', durationMs: 300_000 })
  })
})

describe('controller badge', () => {
  const set = { name: "Taylan'ın telefonu", since: '2026-10-17T08:30:00Z' }
  it('system.controller is system-only', () => {
    expect(code(reduce(initialState(), 'system.controller', set, ctx()))).toBe('forbidden')
    expect(code(reduce(initialState(), 'system.controller', set, ctx({ origin: 'board' })))).toBe('forbidden')
  })
  it('system sets and clears the badge', () => {
    const s = ok(reduce(initialState(), 'system.controller', set, ctx({ origin: 'system' })))
    expect(s.controller).toEqual(set)
    expect(ok(reduce(s, 'system.controller', { name: null }, ctx({ origin: 'system' }))).controller).toBeNull()
  })
  it('system.controller validates args', () => {
    expect(code(reduce(initialState(), 'system.controller', { name: 'x', since: 'dün' }, ctx({ origin: 'system' })))).toBe('bad_args')
  })
  it('lease.end clears the badge', () => {
    const s = ok(reduce(initialState(), 'system.controller', set, ctx({ origin: 'system' })))
    expect(ok(reduce(s, 'lease.end', {}, ctx())).controller).toBeNull()
    expect(code(reduce(s, 'lease.end', { now: true }, ctx()))).toBe('bad_args')
  })
})
