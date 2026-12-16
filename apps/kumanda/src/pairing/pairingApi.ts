import { PAIRING_ID_PATTERN } from '@tahtapilot/protocol'
import { publicKeyBase64 } from '../link/deviceKey.ts'

export type PairingState = 'pending_approval' | 'approved' | 'rejected' | 'expired'
export type PairingResult =
  | { kind: 'ok'; pairingId: string; status: PairingState; code?: true }
  | { kind: 'gone' | 'rate' | 'bad' | 'network' }

/** The answer to a typed pairing code (ADR 0020 §6, PROTOCOL §12). */
export type CodeResult =
  | { kind: 'approved' }
  | { kind: 'wrong'; left: number }
  | { kind: 'tooMany' | 'rejected' | 'expired' | 'gone' | 'rate' | 'bad' | 'network' }

function isPairingState(value: unknown): value is PairingState {
  return value === 'pending_approval' || value === 'approved' || value === 'rejected' || value === 'expired'
}

async function readPairResponse(response: Response, pairingId?: string): Promise<PairingResult> {
  if (response.status === 410 || response.status === 404) return { kind: 'gone' }
  if (response.status === 429) return { kind: 'rate' }
  if (response.status !== 200) return { kind: 'bad' }
  try {
    const data: unknown = await response.json()
    if (typeof data !== 'object' || data === null || Array.isArray(data)) return { kind: 'bad' }
    const result = data as Record<string, unknown>
    const id = pairingId ?? result.pairingId
    if (typeof id !== 'string' || !PAIRING_ID_PATTERN.test(id) || !isPairingState(result.status)) {
      return { kind: 'bad' }
    }
    // A model-2 board shows a code that the phone must ask for.
    return result.confirm === 'code'
      ? { kind: 'ok', pairingId: id, status: result.status, code: true }
      : { kind: 'ok', pairingId: id, status: result.status }
  } catch {
    return { kind: 'bad' }
  }
}

export async function redeem(invite: string, name: string, keys: CryptoKeyPair): Promise<PairingResult> {
  try {
    const devicePublicKey = await publicKeyBase64(keys)
    const response = await fetch('/v1/pair/redeem', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ invite, devicePublicKey, deviceName: name }),
    })
    return readPairResponse(response)
  } catch {
    return { kind: 'network' }
  }
}

export async function pairingStatus(id: string): Promise<PairingResult> {
  try {
    const response = await fetch('/v1/pair/status/' + encodeURIComponent(id))
    return readPairResponse(response, id)
  } catch {
    return { kind: 'network' }
  }
}

async function readCodeResponse(response: Response): Promise<CodeResult> {
  if (response.status === 429) return { kind: 'rate' }
  if (response.status === 404) return { kind: 'gone' }
  // A server hiccup: the pairing is still open, the teacher can try again.
  if (response.status >= 500) return { kind: 'network' }
  let data: Record<string, unknown> = {}
  try {
    const raw: unknown = await response.json()
    if (typeof raw === 'object' && raw !== null && !Array.isArray(raw)) data = raw as Record<string, unknown>
  } catch {
    return { kind: 'bad' }
  }
  if (response.status === 200) return data.status === 'approved' ? { kind: 'approved' } : { kind: 'bad' }
  if (response.status === 403 && data.error === 'wrong_code' && Number.isSafeInteger(data.left)) {
    const left = data.left as number
    return left > 0 ? { kind: 'wrong', left } : { kind: 'tooMany' }
  }
  if (response.status === 409) {
    if (data.error === 'expired') return { kind: 'expired' }
    if (data.error === 'already_decided') {
      return data.status === 'approved' ? { kind: 'approved' } : data.status === 'expired' ? { kind: 'expired' } : { kind: 'rejected' }
    }
  }
  return { kind: 'bad' }
}

/** Sends the four digits the board's notification shows. */
export async function confirmCode(pairingId: string, code: string): Promise<CodeResult> {
  try {
    const response = await fetch('/v1/pair/confirm', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ pairingId, code }),
    })
    return readCodeResponse(response)
  } catch {
    return { kind: 'network' }
  }
}
