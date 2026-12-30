import type { AckEnvelope, BoardStateV2, PhoneIntentV2 } from '@tahtapilot/protocol'

/** Shown to the teacher as the connection indicator (docs/UX.md §3). */
// Phone and board are never on the same network (AGENTS.md D9): there is no "local" status.
export type LinkStatus = 'connecting' | 'board-online' | 'board-waiting' | 'offline' | 'standby' | 'demo'

export type UploadMeta = {
  ext: string
  size: number
  sha256: string
  /** Only of a video that can play while it is being sent. */
  durationMs?: number
  /** The board keeps the file for later instead of opening it. */
  open?: false
}
/** A video the phone makes smaller while it sends it (ADR 0058). */
export type FilmMeta = {
  /** A guess. */
  size: number
  durationMs: number
  open?: false
}
/** `open`: said of a file that will wait on the board; one from before 0.70.3 opens every file. */
export type UploadOffer =
  | { kind: 'ticket'; url: string; materialId: string; open?: false }
  | { kind: 'dedup'; materialId: string; open?: false }
  | { kind: 'error'; code: string }

/** The board's real screen (ADR 0020 §7): a JPEG the phone shows as an object URL. */
export type ScreenFrame = { seq: number; url: string; at: number }

/**
 * The phone's only way to talk to a board. The UI never knows which transport
 * is behind it. Implementations:
 *  - DemoLink  (DEV only): a pretend Pardus board for UI work without one.
 *  - CloudLink:            WebSocket to server/tahtapilot-sunucu, state model 2.
 */
export interface BoardLink {
  send(type: PhoneIntentV2, args?: Record<string, unknown>): Promise<AckEnvelope>
  requestUpload(meta: UploadMeta): Promise<UploadOffer>
  /** `unsupported`: this board takes the file only as it is. */
  requestFilm(meta: FilmMeta): Promise<UploadOffer>
  subscribe(onState: (state: BoardStateV2) => void, onStatus: (status: LinkStatus) => void): () => void
  /** The newest screen frame now and whenever one arrives. */
  subscribeFrames(onFrame: (frame: ScreenFrame) => void): () => void
  /** Estimated board clock minus local clock, ms (used by useNow). */
  clockOffsetMs(): number
  /** Name from the server's ready frame, if available. */
  boardName?(): string | null
  onReplaced?(cb: () => void): void
  onEnded?(cb: () => void): void
  onForgotten?(cb: () => void): void
  reconnect(): void
}
