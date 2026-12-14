import type {
  AckEnvelope,
  BoardState,
  IntentEnvelope,
  Origin,
  StateEnvelope,
} from '@tahtapilot/protocol'
import { IntentLedger } from './ledger.ts'
import { clone, diffState } from './patch.ts'
import { initialState, reduce, settleTimer } from './reduce.ts'

export type EngineOptions = {
  defaultAttentionMessage: string
  initial?: BoardState
}

export type EngineOutput = { ack: AckEnvelope; state: StateEnvelope | null }

/**
 * The state owner that runs inside the Sahne shell (ADR 0003).
 * intent -> ledger (dedupe) -> reduce -> rev++ -> ack + state patch.
 * Deterministic: time is always passed in.
 */
export class SceneEngine {
  private current: BoardState
  private readonly ledger = new IntentLedger()
  private readonly defaultAttentionMessage: string

  constructor(opts: EngineOptions) {
    this.current = opts.initial ?? initialState()
    this.defaultAttentionMessage = opts.defaultAttentionMessage
  }

  get state(): BoardState {
    return this.current
  }

  /**
   * Adopts the daemon's persisted state after a shell restart (IPC welcome).
   * Only a newer revision replaces the current state; the intent ledger stays.
   */
  restore(saved: BoardState): boolean {
    if (saved.rev <= this.current.rev) return false
    this.current = clone({ ...saved, overlays: { ...initialState().overlays, ...saved.overlays } })
    return true
  }

  snapshot(): StateEnvelope {
    return { v: 1, kind: 'state', rev: this.current.rev, snapshot: clone(this.current) }
  }

  handle(env: IntentEnvelope, origin: Origin, now: number): EngineOutput {
    const seen = this.ledger.get(env.id)
    if (seen) return { ack: seen, state: null }

    const result = reduce(this.current, env.type, env.args, {
      now,
      origin,
      defaultAttentionMessage: this.defaultAttentionMessage,
    })

    if (!result.ok) {
      const ack: AckEnvelope = { v: 1, kind: 'ack', id: env.id, ok: false, code: result.code, message: result.message }
      this.ledger.remember(ack)
      return { ack, state: null }
    }

    const state = this.commit(result.state)
    const ack: AckEnvelope = { v: 1, kind: 'ack', id: env.id, ok: true, rev: this.current.rev }
    this.ledger.remember(ack)
    return { ack, state }
  }

  /** Call about once per second; emits a patch when a running timer reaches zero. */
  tick(now: number): StateEnvelope | null {
    const settled = settleTimer(this.current, now)
    return settled ? this.commit(settled) : null
  }

  private commit(next: BoardState): StateEnvelope | null {
    const patch = diffState(this.current, next)
    if (patch.length === 0) return null
    this.current = { ...next, rev: this.current.rev + 1 }
    return { v: 1, kind: 'state', rev: this.current.rev, patch }
  }
}
