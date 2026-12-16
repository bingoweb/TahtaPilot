/** Largest frame the server forwards (PROTOCOL §12: 200 KiB JPEG plus the 8-byte sequence). */
export const MAX_FRAME_BYTES = 8 + 200 * 1024

/**
 * A binary WebSocket message from the server: 8-byte big-endian sequence,
 * then a JPEG (ADR 0020 §7). Anything else is dropped.
 */
export function parseFrame(data: ArrayBuffer): { seq: number; jpeg: Uint8Array<ArrayBuffer> } | null {
  if (data.byteLength <= 11 || data.byteLength > MAX_FRAME_BYTES) return null
  const view = new DataView(data)
  const seq = view.getBigUint64(0)
  if (seq < 1n || seq > BigInt(Number.MAX_SAFE_INTEGER)) return null
  const jpeg = new Uint8Array(data, 8)
  if (jpeg[0] !== 0xff || jpeg[1] !== 0xd8 || jpeg[2] !== 0xff) return null
  return { seq: Number(seq), jpeg }
}
