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

/** Every request gets this answer. */
function serve(answer: () => unknown) {
  const fetcher = vi.fn(async () => answer())
  vi.stubGlobal('fetch', fetcher)
  return fetcher
}
const offline = () => { throw Error('offline') }
/** The answer comes, its body does not. */
const cut = () => ({ status: 200, json: async () => { throw Error('cut') } })

afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

describe('redeem', () => {
  it('redeem maps 200 and submits the device public key and name', async () => {
    const fetcher = serve(() => mockResponse(200, { pairingId: invite, status: 'pending_approval' }))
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
    serve(() => mockResponse(code, { error: 'server-error' }))
    await expect(redeem(invite, 'Phone', keys)).resolves.toEqual({ kind })
  })

  it('redeem asks again after a lost answer, then says network', async () => {
    vi.useFakeTimers()
    const answers = [offline, () => mockResponse(503, { error: 'busy' }),
      () => mockResponse(200, { pairingId: invite, status: 'pending_approval', confirm: 'code' })]
    const fetcher = serve(() => answers.shift()?.())
    const late = redeem(invite, 'Phone', keys)
    await vi.advanceTimersByTimeAsync(3000)
    await expect(late).resolves.toEqual({ kind: 'ok', pairingId: invite, status: 'pending_approval', code: true })
    expect(fetcher).toHaveBeenCalledTimes(3)

    fetcher.mockImplementation(async () => offline())
    const lost = redeem(invite, 'Phone', keys)
    await vi.advanceTimersByTimeAsync(3000)
    await expect(lost).resolves.toEqual({ kind: 'network' })
    expect(fetcher).toHaveBeenCalledTimes(6)
  })

  it('a spent invite is not asked again, a body that breaks off is', async () => {
    const busy = serve(() => mockResponse(503, { error: 'board_unavailable' }))
    await expect(redeem(invite, 'Phone', keys)).resolves.toEqual({ kind: 'bad' })
    expect(busy).toHaveBeenCalledTimes(1)

    serve(cut)
    await expect(pairingStatus(invite)).resolves.toEqual({ kind: 'network' })
  })

  it('a code whose answer breaks off can be sent again', async () => {
    serve(cut)
    await expect(confirmCode(invite, '1234')).resolves.toEqual({ kind: 'network' })
  })

  it('redeem rejects unexpected reply shapes', async () => {
    serve(() => mockResponse(200, { pairingId: 'invalid', status: 'unknown' }))
    await expect(redeem(invite, 'Phone', keys)).resolves.toEqual({ kind: 'bad' })
  })
})

describe('status', () => {
  it.each(['pending_approval', 'approved', 'rejected', 'expired'] as const)(
    'status maps %s', async (status) => {
      const fetcher = serve(() => mockResponse(200, { status }))
      await expect(pairingStatus(invite)).resolves.toEqual({ kind: 'ok', pairingId: invite, status })
      expect(fetcher).toHaveBeenCalledWith(`/v1/pair/status/${invite}`, { signal: expect.any(AbortSignal) })
    },
  )

  it('status says when the board shows the digits', async () => {
    serve(() => mockResponse(200, { status: 'pending_approval', shown: true }))
    await expect(pairingStatus(invite)).resolves.toEqual({ kind: 'ok', pairingId: invite, status: 'pending_approval', shown: true })
  })

  it('status maps unavailable and network failure', async () => {
    serve(() => mockResponse(404, { error: 'not_found' }))
    await expect(pairingStatus(invite)).resolves.toEqual({ kind: 'gone' })
    serve(offline)
    await expect(pairingStatus(invite)).resolves.toEqual({ kind: 'network' })
  })
})

describe('confirmCode', () => {
  it('maps every answer of the server', async () => {
    const fetcher = serve(() => mockResponse(200, { status: 'approved' }))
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
      serve(() => mockResponse(status, body))
      await expect(confirmCode(invite, '0427')).resolves.toEqual(expected)
    }
    serve(offline)
    await expect(confirmCode(invite, '0427')).resolves.toEqual({ kind: 'network' })
  })
})
