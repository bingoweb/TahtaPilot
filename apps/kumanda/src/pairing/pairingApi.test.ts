import { afterEach, describe, expect, it, vi } from 'vitest'
import { pairingStatus, redeem } from './pairingApi.ts'
import { publicKeyBase64 } from '../link/deviceKey.ts'

vi.mock('../link/deviceKey.ts', () => ({
  publicKeyBase64: vi.fn(async () => 'public-test-key'),
}))

const invite = 'AaBb0123_-AaBb0123_-Aa'
const keys = {} as CryptoKeyPair

const mockResponse = (status: number, data: unknown) =>
  new Response(JSON.stringify(data), { status, headers: { 'Content-Type': 'application/json' } })

afterEach(() => vi.unstubAllGlobals())

describe('redeem', () => {
  it('redeem maps 200 and submits the device public key and name', async () => {
    const fetcher = vi.fn(async () => mockResponse(200, { pairingId: invite, status: 'pending_approval' }))
    vi.stubGlobal('fetch', fetcher)
    await expect(redeem(invite, 'Tablet', keys)).resolves.toEqual({
      kind: 'ok', pairingId: invite, status: 'pending_approval',
    })
    expect(publicKeyBase64).toHaveBeenCalledWith(keys)
    expect(fetcher).toHaveBeenCalledTimes(1)
    const [url, options] = fetcher.mock.calls[0] as unknown as [string, RequestInit]
    expect(url).toBe('/v1/pair/redeem')
    expect(options.method).toBe('POST')
    expect(JSON.parse(options.body as string)).toEqual({
      invite, devicePublicKey: 'public-test-key', deviceName: 'Tablet',
    })
  })

  it.each([
    [410, 'gone'],
    [429, 'rate'],
    [400, 'bad'],
  ] as const)('redeem maps HTTP %s', async (code, kind) => {
    vi.stubGlobal('fetch', vi.fn(async () => mockResponse(code, { error: 'server-error' })))
    await expect(redeem(invite, 'Phone', keys)).resolves.toEqual({ kind })
  })

  it('redeem maps network failure', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => { throw Error('offline') }))
    await expect(redeem(invite, 'Phone', keys)).resolves.toEqual({ kind: 'network' })
  })

  it('redeem rejects unexpected reply shapes', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => mockResponse(200, { pairingId: 'invalid', status: 'unknown' })))
    await expect(redeem(invite, 'Phone', keys)).resolves.toEqual({ kind: 'bad' })
  })
})

describe('status', () => {
  it.each(['pending_approval', 'approved', 'rejected', 'expired'] as const)(
    'status maps %s', async (status) => {
      const fetcher = vi.fn(async () => mockResponse(200, { status }))
      vi.stubGlobal('fetch', fetcher)
      await expect(pairingStatus(invite)).resolves.toEqual({ kind: 'ok', pairingId: invite, status })
      expect(fetcher).toHaveBeenCalledWith('/v1/pair/status/' + invite)
    },
  )

  it('status maps unavailable and network failure', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => mockResponse(404, { error: 'not_found' })))
    await expect(pairingStatus(invite)).resolves.toEqual({ kind: 'gone' })
    vi.stubGlobal('fetch', vi.fn(async () => { throw Error('offline') }))
    await expect(pairingStatus(invite)).resolves.toEqual({ kind: 'network' })
  })
})
