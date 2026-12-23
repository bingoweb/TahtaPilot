import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { forgetPairing, keepPairing, keptPairing } from './pairingMemory.ts'

const store = new Map<string, string>()
const pairing = { pairingId: 'AaBb0123_-AaBb0123_-Aa', name: 'Ayşe Öğretmen', code: true }

beforeEach(() => {
  store.clear()
  vi.stubGlobal('sessionStorage', {
    getItem: (k: string) => store.get(k) ?? null,
    setItem: (k: string, v: string) => store.set(k, v),
    removeItem: (k: string) => store.delete(k),
  })
})
afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

describe('the kept pairing', () => {
  it('comes back after a reload', () => {
    keepPairing(pairing)
    expect(keptPairing()).toEqual(pairing)
    forgetPairing()
    expect(keptPairing()).toBeNull()
  })

  it('ends with the pairing, five minutes later', () => {
    vi.useFakeTimers()
    keepPairing(pairing)
    vi.advanceTimersByTime(5 * 60_000)
    expect(keptPairing()).toBeNull()
  })

  it('ignores what it did not write', () => {
    store.set('tp.pairing', '{"pairingId": 7}')
    expect(keptPairing()).toBeNull()
    store.set('tp.pairing', 'not json')
    expect(keptPairing()).toBeNull()
  })
})
