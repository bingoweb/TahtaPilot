import type { AckEnvelope, BoardState, IntentType } from '@tahtapilot/protocol'
import type { BoardLink, LinkStatus } from './BoardLink.ts'

/**
 * TODO(faz-1): WebSocket to `${origin}/v1/controller/ws`.
 * Requirements (docs/PROTOCOL.md, docs/SECURITY.md §2):
 *  - device key: WebCrypto P-256, non-extractable, stored in IndexedDB
 *  - signed challenge on connect; lease from the server
 *  - resend unacked intents with the SAME id after reconnect
 *  - on rev gap send { v:1, kind:"sync" } and wait for a snapshot
 *  - UI changes only from received state (optimistic only for docs/PROTOCOL.md §6)
 */
export class CloudLink implements BoardLink {
  async send(_type: IntentType, _args?: Record<string, unknown>): Promise<AckEnvelope> {
    throw new Error('CloudLink is implemented in Faz 1')
  }

  subscribe(_onState: (s: BoardState) => void, onStatus: (s: LinkStatus) => void): () => void {
    onStatus('offline')
    return () => {}
  }

  clockOffsetMs(): number {
    return 0
  }
}
