// Mirrors contracts/schema/state.schema.json. The schema is the source of truth.

import type { Media, ZoomLevel } from './intents.ts'

export type Scene =
  | { kind: 'idle' }
  | { kind: 'attention'; message: string }
  | { kind: 'content'; materialId: string; media: Media; page: number; pageCount: number; zoom: ZoomLevel; playing: boolean }

export type TimerState =
  | { status: 'running'; durationMs: number; endsAt: number }
  | { status: 'paused'; durationMs: number; remainingMs: number }
  | { status: 'done'; durationMs: number }

export type Controller = { name: string; since: string }

export type ScreenOverlay = { mode: 'blank' } | { mode: 'freeze'; scene: Scene }

export type Approval = { pairingId: string; deviceName: string }

export type Incoming =
  | { materialId: string; status: 'downloading' | 'converting' }
  | { materialId: string; status: 'failed'; reason: 'download' | 'checksum' | 'convert' | 'unsupported' }

export type BoardState = {
  rev: number
  scene: Scene
  overlays: { timer: TimerState | null; screen?: ScreenOverlay | null }
  controller: Controller | null
  approval: Approval | null
  incoming: Incoming | null
}
