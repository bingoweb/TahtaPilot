import type { AckEnvelope } from '@tahtapilot/protocol'

/**
 * Remembers the last N intent ids and their acks so a retried intent is never
 * applied twice (docs/PROTOCOL.md §6). Capacity is fixed by the protocol.
 */
export class IntentLedger {
  static readonly CAPACITY = 256
  private readonly acks = new Map<string, AckEnvelope>()

  get(id: string): AckEnvelope | undefined {
    return this.acks.get(id)
  }

  remember(ack: AckEnvelope): void {
    if (this.acks.has(ack.id)) this.acks.delete(ack.id)
    this.acks.set(ack.id, ack)
    while (this.acks.size > IntentLedger.CAPACITY) {
      const oldest = this.acks.keys().next().value
      if (oldest === undefined) break
      this.acks.delete(oldest)
    }
  }

  get size(): number {
    return this.acks.size
  }
}
