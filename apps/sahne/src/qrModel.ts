import { encode } from 'uqr'

/** 1.7c: request a fresh invite this often while the QR view is visible. */
export const QR_REFRESH_MS = 55_000
/** 1.7c: an invite request without an answer counts as an error after this long. */
export const QR_ANSWER_TIMEOUT_MS = 10_000
/** 1.7c: "Telefonla bağlan" from the handle menu keeps the QR view this long. */
export const QR_MANUAL_MS = 180_000
/** Same as the server's PairingTTL: an unanswered card closes itself. */
export const APPROVAL_TIMEOUT_MS = 300_000

export type QrVisibilityInput = {
  paired: boolean | null
  sceneKind: string
  approval: unknown
  manualUntil: number | null
  now: number
}

/** The QR view shows on an idle board without an owner, or after the handle menu asked for it. */
export function qrVisible({ paired, sceneKind, approval, manualUntil, now }: QrVisibilityInput): boolean {
  if (approval) return false
  if (manualUntil !== null && now < manualUntil) return true
  return paired === false && sceneKind === 'idle'
}

/** Time left until the next invite request, as m:ss (55 s → "0:55"); never negative. */
export function nextRefreshLabel(lastRequestAt: number | null, now: number): string {
  const left = lastRequestAt === null ? QR_REFRESH_MS : Math.max(0, lastRequestAt + QR_REFRESH_MS - now)
  const seconds = Math.ceil(left / 1000)
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`
}

export type QrMatrix = { size: number; cells: [number, number][] }

/** Dark modules of the invite address (ECC M, 2-module border). */
export function qrMatrix(url: string): QrMatrix {
  const qr = encode(url, { ecc: 'M', border: 2 })
  const cells: [number, number][] = []
  qr.data.forEach((row, y) => row.forEach((dark, x) => { if (dark) cells.push([x, y]) }))
  return { size: qr.size, cells }
}
