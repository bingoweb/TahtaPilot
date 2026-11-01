import { SceneEngine } from '@tahtapilot/core'
import { newIntentId, type AckEnvelope, type BoardState, type IntentType } from '@tahtapilot/protocol'
import type { BoardLink, LinkStatus, UploadMeta, UploadOffer } from './BoardLink.ts'

/**
 * DEV ONLY. Simulates a board in the browser so the phone UI can be built
 * before Faz 1 networking exists. Must never ship in a production bundle
 * (main.tsx only imports it behind import.meta.env.DEV).
 */
export class DemoLink implements BoardLink {
  private readonly engine: SceneEngine
  private readonly listeners = new Set<(s: BoardState) => void>()
  private timer: ReturnType<typeof setInterval> | undefined

  constructor(defaultAttentionMessage: string) {
    this.engine = new SceneEngine({ defaultAttentionMessage })
  }

  async send(type: IntentType, args: Record<string, unknown> = {}): Promise<AckEnvelope> {
    const out = this.engine.handle(
      { v: 1, kind: 'intent', id: newIntentId(), baseRev: this.engine.state.rev, type, args },
      'controller',
      Date.now(),
    )
    if (out.state) this.emit()
    return out.ack
  }

  async requestUpload(_meta: UploadMeta): Promise<UploadOffer> {
    return { kind: 'dedup', materialId: 'A'.repeat(22) }
  }

  subscribe(onState: (s: BoardState) => void, onStatus: (s: LinkStatus) => void): () => void {
    this.listeners.add(onState)
    onStatus('demo')
    onState(this.engine.state)
    this.timer ??= setInterval(() => {
      if (this.engine.tick(Date.now())) this.emit()
    }, 1000)
    return () => {
      this.listeners.delete(onState)
      if (this.listeners.size === 0 && this.timer) {
        clearInterval(this.timer)
        this.timer = undefined
      }
    }
  }

  clockOffsetMs(): number {
    return 0
  }

  reconnect(): void {}

  private emit() {
    for (const l of this.listeners) l(this.engine.state)
  }
}
