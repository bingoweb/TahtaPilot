// Mirrors contracts/schema/state.schema.json. The schema is the source of truth.

export type Scene = { kind: 'idle' } | { kind: 'attention'; message: string }

export type TimerState =
  | { status: 'running'; durationMs: number; endsAt: number }
  | { status: 'paused'; durationMs: number; remainingMs: number }
  | { status: 'done'; durationMs: number }

export type Controller = { name: string; since: string }

export type Approval = { pairingId: string; deviceName: string }

export type BoardState = {
  rev: number
  scene: Scene
  overlays: { timer: TimerState | null }
  controller: Controller | null
  approval: Approval | null
}
