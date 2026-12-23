/** The pairing waiting for its digits, kept for this tab: a reload goes back to it. */
export type KeptPairing = { pairingId: string; name: string; code: boolean }

const KEY = 'tp.pairing'
/** The server ends a pairing after five minutes. */
const LIFETIME = 5 * 60_000

export function keepPairing(pairing: KeptPairing): void {
  try {
    sessionStorage.setItem(KEY, JSON.stringify({ ...pairing, at: Date.now() }))
  } catch {
    // Private mode or a full store: only a reload loses the pairing.
  }
}

export function forgetPairing(): void {
  try {
    sessionStorage.removeItem(KEY)
  } catch {
    // Nothing was kept.
  }
}

const NAME = 'tp.name'

/** The name this phone gave last, so a second board needs no typing. */
export function lastName(): string {
  try {
    return localStorage.getItem(NAME) ?? ''
  } catch {
    return ''
  }
}

export function rememberName(name: string): void {
  try {
    localStorage.setItem(NAME, name)
  } catch {
    // Only the next pairing has to type it again.
  }
}

export function hasBoard(): boolean {
  try {
    return localStorage.getItem('tp.paired') === '1'
  } catch {
    return false
  }
}

export function keptPairing(): KeptPairing | null {
  try {
    const saved: unknown = JSON.parse(sessionStorage.getItem(KEY) ?? 'null')
    if (typeof saved !== 'object' || saved === null) return null
    const { pairingId, name, code, at } = saved as Record<string, unknown>
    if (typeof pairingId !== 'string' || typeof name !== 'string' || typeof code !== 'boolean') return null
    return typeof at === 'number' && Date.now() - at < LIFETIME ? { pairingId, name, code } : null
  } catch {
    return null
  }
}
