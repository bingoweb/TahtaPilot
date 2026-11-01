import type { AckEnvelope, BoardState, IntentType } from '@tahtapilot/protocol'

/** Shown to the teacher as the connection indicator (docs/UX.md §3). */
// Phone and board are never on the same network (AGENTS.md D9): there is no "local" status.
export type LinkStatus = 'connecting' | 'board-online' | 'board-waiting' | 'offline' | 'standby' | 'demo'

export type UploadMeta = { ext: string; size: number; sha256: string }
export type UploadOffer =
  | { kind: 'ticket'; url: string; materialId: string }
  | { kind: 'dedup'; materialId: string }
  | { kind: 'error'; code: string }

/**
 * The phone's only way to talk to a board. The UI never knows which transport
 * is behind it. Implementations:
 *  - DemoLink  (DEV only): runs SceneEngine in the browser for UI work without a board.
 *  - CloudLink (Faz 1):    WebSocket to cmd/tahtapilot-server.
 */
export interface BoardLink {
  send(type: IntentType, args?: Record<string, unknown>): Promise<AckEnvelope>
  requestUpload(meta: UploadMeta): Promise<UploadOffer>
  subscribe(onState: (state: BoardState) => void, onStatus: (status: LinkStatus) => void): () => void
  /** Estimated board clock minus local clock, ms (used by useNow). */
  clockOffsetMs(): number
  /** Name from the server's ready frame, if available. */
  boardName?(): string | null
  onReplaced?(cb: () => void): void
  onEnded?(cb: () => void): void
  onForgotten?(cb: () => void): void
  reconnect(): void
}
