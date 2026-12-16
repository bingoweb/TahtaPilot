import { afterEach, describe, expect, it, vi } from 'vitest'
import { confirmCode, pairingStatus, redeem } from './pairingApi.ts'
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

describe('confirmCode', () => {
  it('asks for the code when a model-2 board says so', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => mockResponse(200, { pairingId: invite, status: 'pending_approval', confirm: 'code' })))
    await expect(redeem(invite, 'Tablet', keys)).resolves.toEqual({
      kind: 'ok', pairingId: invite, status: 'pending_approval', code: true,
    })
  })

  it('maps every answer of the server', async () => {
    const fetcher = vi.fn(async () => mockResponse(200, { status: 'approved' }))
    vi.stubGlobal('fetch', fetcher)
    await expect(confirmCode(invite, '0427')).resolves.toEqual({ kind: 'approved' })
    const [url, options] = fetcher.mock.calls[0] as unknown as [string, RequestInit]
    expect(url).toBe('/v1/pair/confirm')
    expect(JSON.parse(options.body as string)).toEqual({ pairingId: invite, code: '0427' })
    const cases: [number, unknown, unknown][] = [
      [403, { error: 'wrong_code', left: 2 }, { kind: 'wrong', left: 2 }],
      [403, { error: 'wrong_code', left: 0 }, { kind: 'tooMany' }],
      [500, { error: 'internal' }, { kind: 'network' }],
      [409, { error: 'expired' }, { kind: 'expired' }],
      [409, { error: 'already_decided', status: 'approved' }, { kind: 'approved' }],
      [409, { error: 'already_decided', status: 'rejected' }, { kind: 'rejected' }],
      [409, { error: 'no_code' }, { kind: 'bad' }],
      [404, { error: 'not_found' }, { kind: 'gone' }],
      [429, { error: 'rate_limited' }, { kind: 'rate' }],
      [200, { status: 'pending_approval' }, { kind: 'bad' }],
    ]
    for (const [status, body, expected] of cases) {
      vi.stubGlobal('fetch', vi.fn(async () => mockResponse(status, body)))
      await expect(confirmCode(invite, '0427')).resolves.toEqual(expected)
    }
    vi.stubGlobal('fetch', vi.fn(async () => { throw Error('offline') }))
    await expect(confirmCode(invite, '0427')).resolves.toEqual({ kind: 'network' })
  })
})
