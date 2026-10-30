import { PAIRING_ID_PATTERN } from '@tahtapilot/protocol'
import { publicKeyBase64 } from '../link/deviceKey.ts'

export type PairingState = 'pending_approval' | 'approved' | 'rejected' | 'expired'
export type PairingResult =
  | { kind: 'ok'; pairingId: string; status: PairingState }
  | { kind: 'gone' | 'rate' | 'bad' | 'network' }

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
    return { kind: 'ok', pairingId: id, status: result.status }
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
