import { PAIRING_ID_PATTERN } from '@tahtapilot/protocol'
import { publicKeyBase64 } from '../link/deviceKey.ts'

type PairingState = 'pending_approval' | 'approved' | 'rejected' | 'expired'
export type PairingResult =
  | { kind: 'ok'; pairingId: string; status: PairingState; code?: true; shown?: true }
  | { kind: 'gone' | 'rate' | 'bad' | 'network' }

/** The answer to a typed pairing code (ADR 0020 §6, PROTOCOL §12). */
export type CodeResult =
  | { kind: 'approved' }
  | { kind: 'wrong'; left: number }
  | { kind: 'tooMany' | 'rejected' | 'expired' | 'gone' | 'rate' | 'bad' | 'network' }

/** A school line can stall without failing: no request waits longer. */
const TIMEOUT = 15_000
/** A redeem whose answer was lost is asked again after these waits. */
const REDEEM_WAITS = [1000, 2000]

function ask(path: string, body?: unknown): Promise<Response> {
  // Not AbortSignal.timeout: older phones lack it. The signal also ends a
  // body that stalls, so the timer is left running.
  const abort = new AbortController()
  setTimeout(() => abort.abort(), TIMEOUT)
  const { signal } = abort
  return body === undefined
    ? fetch(path, { signal })
    : fetch(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body), signal })
}

function isPairingState(value: unknown): value is PairingState {
  return value === 'pending_approval' || value === 'approved' || value === 'rejected' || value === 'expired'
}

async function readPairResponse(response: Response, pairingId?: string): Promise<PairingResult> {
  if (response.status === 410 || response.status === 404) return { kind: 'gone' }
  if (response.status === 429) return { kind: 'rate' }
  if (response.status >= 500) {
    // The invite is spent when the board cannot be told; anything else is a
    // hiccup worth another try.
    return await errorName(response) === 'board_unavailable' ? { kind: 'bad' } : { kind: 'network' }
  }
  if (response.status !== 200) return { kind: 'bad' }
  let data: unknown
  try {
    data = await response.json()
  } catch {
    // The line dropped in the middle of the answer.
    return { kind: 'network' }
  }
  if (typeof data !== 'object' || data === null || Array.isArray(data)) return { kind: 'bad' }
  const result = data as Record<string, unknown>
  const id = pairingId ?? result.pairingId
  if (typeof id !== 'string' || !PAIRING_ID_PATTERN.test(id) || !isPairingState(result.status)) {
    return { kind: 'bad' }
  }
  return {
    kind: 'ok',
    pairingId: id,
    status: result.status,
    // A model-2 board shows a code that the phone must ask for,
    ...(result.confirm === 'code' && { code: true as const }),
    // and says so once it is on its screen.
    ...(result.shown === true && { shown: true as const }),
  }
}

async function errorName(response: Response): Promise<unknown> {
  try {
    return ((await response.json()) as { error?: unknown } | null)?.error
  } catch {
    return undefined
  }
}

/** The server gives the same phone the same pairing again, so a lost answer is asked again. */
export async function redeem(invite: string, name: string, keys: CryptoKeyPair): Promise<PairingResult> {
  const devicePublicKey = await publicKeyBase64(keys)
  for (let attempt = 0; ; attempt++) {
    let result: PairingResult
    try {
      result = await readPairResponse(await ask('/v1/pair/redeem', { invite, devicePublicKey, deviceName: name }))
    } catch {
      result = { kind: 'network' }
    }
    const wait = REDEEM_WAITS[attempt]
    if (result.kind !== 'network' || wait === undefined) return result
    await new Promise((resolve) => setTimeout(resolve, wait))
  }
}

export async function pairingStatus(id: string): Promise<PairingResult> {
  try {
    return readPairResponse(await ask(`/v1/pair/status/${encodeURIComponent(id)}`), id)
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
    // The line dropped in the middle of the answer: the digits can be sent
    // again, and a board that said yes already says so then.
    return { kind: 'network' }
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
    return readCodeResponse(await ask('/v1/pair/confirm', { pairingId, code }))
  } catch {
    return { kind: 'network' }
  }
}
