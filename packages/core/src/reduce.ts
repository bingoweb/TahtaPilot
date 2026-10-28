// The ONLY place where BoardState changes (ADR 0003).
//
// Rules:
//  - Pure: no Date.now(), no randomness, no I/O. Time arrives in ctx.now.
//  - Never throws for bad input; returns { ok: false, code }.
//  - Does not touch `rev`; the engine owns versioning.
//  - Every intent type has at least one success and one rejection test.

import {
  BOARD_ONLY,
  LIMITS,
  PAIRING_ID_PATTERN,
  SYSTEM_ONLY,
  isIntentType,
  type BoardState,
  type ErrorCode,
  type IntentType,
  type Origin,
} from '@tahtapilot/protocol'

export type ReduceContext = {
  /** Board clock, epoch milliseconds. */
  now: number
  origin: Origin
  /** Theme default for attention.show without a message. */
  defaultAttentionMessage: string
}

export type ReduceResult =
  | { ok: true; state: BoardState }
  | { ok: false; code: ErrorCode; message: string }

export function initialState(): BoardState {
  return { rev: 0, scene: { kind: 'idle' }, overlays: { timer: null }, controller: null, approval: null }
}

const reject = (code: ErrorCode, message: string): ReduceResult => ({ ok: false, code, message })

const isObj = (x: unknown): x is Record<string, unknown> =>
  typeof x === 'object' && x !== null && !Array.isArray(x)

function onlyKeys(args: Record<string, unknown>, keys: readonly string[]): boolean {
  return Object.keys(args).every((k) => keys.includes(k))
}

function isInt(x: unknown): x is number {
  return typeof x === 'number' && Number.isInteger(x)
}

export function reduce(state: BoardState, type: string, args: unknown, ctx: ReduceContext): ReduceResult {
  if (!isIntentType(type)) return reject('unknown_type', `unknown intent type ${type}`)
  if (!isObj(args)) return reject('bad_args', 'args must be an object')
  if (SYSTEM_ONLY.has(type) && ctx.origin !== 'system') return reject('forbidden', `${type} is system-only`)
  if (BOARD_ONLY.has(type) && ctx.origin !== 'board') return reject('forbidden', `${type} is board-only`)
  return apply(state, type, args, ctx)
}

function apply(state: BoardState, type: IntentType, args: Record<string, unknown>, ctx: ReduceContext): ReduceResult {
  const timer = state.overlays.timer

  switch (type) {
    case 'scene.idle': {
      if (!onlyKeys(args, [])) return reject('bad_args', 'scene.idle takes no args')
      return { ok: true, state: { ...state, scene: { kind: 'idle' } } }
    }

    case 'attention.show': {
      if (!onlyKeys(args, ['message'])) return reject('bad_args', 'unexpected args')
      let message = ctx.defaultAttentionMessage
      if (args.message !== undefined) {
        if (typeof args.message !== 'string') return reject('bad_args', 'message must be a string')
        const trimmed = args.message.trim()
        if (trimmed.length < 1 || trimmed.length > LIMITS.attentionMessageMax) {
          return reject('bad_args', 'message length out of range')
        }
        message = trimmed
      }
      return { ok: true, state: { ...state, scene: { kind: 'attention', message } } }
    }

    case 'attention.hide': {
      if (!onlyKeys(args, [])) return reject('bad_args', 'attention.hide takes no args')
      if (state.scene.kind !== 'attention') return reject('invalid_state', 'attention is not shown')
      return { ok: true, state: { ...state, scene: { kind: 'idle' } } }
    }

    case 'timer.start': {
      if (!onlyKeys(args, ['durationMs'])) return reject('bad_args', 'unexpected args')
      const d = args.durationMs
      if (!isInt(d) || d < LIMITS.timerMinMs || d > LIMITS.timerMaxMs) {
        return reject('bad_args', 'durationMs out of range')
      }
      return withTimer(state, { status: 'running', durationMs: d, endsAt: ctx.now + d })
    }

    case 'timer.pause': {
      if (!onlyKeys(args, [])) return reject('bad_args', 'timer.pause takes no args')
      if (timer?.status !== 'running') return reject('invalid_state', 'timer is not running')
      const remainingMs = Math.max(0, timer.endsAt - ctx.now)
      if (remainingMs === 0) return withTimer(state, { status: 'done', durationMs: timer.durationMs })
      return withTimer(state, { status: 'paused', durationMs: timer.durationMs, remainingMs })
    }

    case 'timer.resume': {
      if (!onlyKeys(args, [])) return reject('bad_args', 'timer.resume takes no args')
      if (timer?.status !== 'paused') return reject('invalid_state', 'timer is not paused')
      return withTimer(state, { status: 'running', durationMs: timer.durationMs, endsAt: ctx.now + timer.remainingMs })
    }

    case 'timer.adjust': {
      if (!onlyKeys(args, ['deltaMs'])) return reject('bad_args', 'unexpected args')
      const delta = args.deltaMs
      if (!isInt(delta) || delta === 0 || Math.abs(delta) > LIMITS.timerAdjustMaxMs) {
        return reject('bad_args', 'deltaMs out of range')
      }
      if (timer === null || timer.status === 'done') return reject('invalid_state', 'no active timer')
      const durationMs = clamp(timer.durationMs + delta, LIMITS.timerMinMs, LIMITS.timerMaxMs)
      if (timer.status === 'running') {
        const remaining = Math.max(0, timer.endsAt - ctx.now + delta)
        if (remaining === 0) return withTimer(state, { status: 'done', durationMs })
        return withTimer(state, { status: 'running', durationMs, endsAt: ctx.now + remaining })
      }
      const remainingMs = Math.max(0, timer.remainingMs + delta)
      if (remainingMs === 0) return withTimer(state, { status: 'done', durationMs })
      return withTimer(state, { status: 'paused', durationMs, remainingMs })
    }

    case 'timer.clear': {
      if (!onlyKeys(args, [])) return reject('bad_args', 'timer.clear takes no args')
      if (timer === null) return reject('invalid_state', 'no timer')
      return withTimer(state, null)
    }

    case 'lease.end': {
      if (!onlyKeys(args, [])) return reject('bad_args', 'lease.end takes no args')
      // The daemon performs the actual lease revocation; the reducer only
      // clears the badge so board and phone agree immediately.
      return { ok: true, state: { ...state, controller: null } }
    }

    case 'approval.decide': {
      if (!onlyKeys(args, ['pairingId', 'accept'])) return reject('bad_args', 'unexpected args')
      if (typeof args.pairingId !== 'string' || !PAIRING_ID_PATTERN.test(args.pairingId) ||
        typeof args.accept !== 'boolean') return reject('bad_args', 'unexpected args')
      if (state.approval?.pairingId !== args.pairingId) return reject('invalid_state', 'no such pending approval')
      return { ok: true, state: { ...state, approval: null } }
    }

    case 'system.controller': {
      if (args.name === null) {
        if (!onlyKeys(args, ['name'])) return reject('bad_args', 'unexpected args')
        return { ok: true, state: { ...state, controller: null } }
      }
      if (!onlyKeys(args, ['name', 'since'])) return reject('bad_args', 'unexpected args')
      const { name, since } = args
      if (typeof name !== 'string' || name.length < 1 || name.length > LIMITS.controllerNameMax) {
        return reject('bad_args', 'name out of range')
      }
      if (typeof since !== 'string' || Number.isNaN(Date.parse(since))) {
        return reject('bad_args', 'since must be an ISO-8601 date-time')
      }
      return { ok: true, state: { ...state, controller: { name, since } } }
    }

    case 'system.approval': {
      if (args.pairingId === null) {
        if (!onlyKeys(args, ['pairingId'])) return reject('bad_args', 'unexpected args')
        return { ok: true, state: { ...state, approval: null } }
      }
      if (!onlyKeys(args, ['pairingId', 'deviceName'])) return reject('bad_args', 'unexpected args')
      if (typeof args.pairingId !== 'string' || !PAIRING_ID_PATTERN.test(args.pairingId) ||
        typeof args.deviceName !== 'string' || args.deviceName.length < 1 ||
        args.deviceName.length > LIMITS.deviceNameMax) return reject('bad_args', 'unexpected args')
      return { ok: true, state: { ...state, approval: { pairingId: args.pairingId, deviceName: args.deviceName } } }
    }
  }
}

/** Timer that has reached zero becomes "done". Call on a clock tick, not per frame. */
export function settleTimer(state: BoardState, now: number): BoardState | null {
  const t = state.overlays.timer
  if (t?.status === 'running' && t.endsAt <= now) {
    return { ...state, overlays: { ...state.overlays, timer: { status: 'done', durationMs: t.durationMs } } }
  }
  return null
}

function withTimer(state: BoardState, timer: BoardState['overlays']['timer']): ReduceResult {
  return { ok: true, state: { ...state, overlays: { ...state.overlays, timer } } }
}

function clamp(n: number, lo: number, hi: number): number {
  return Math.min(hi, Math.max(lo, n))
}
