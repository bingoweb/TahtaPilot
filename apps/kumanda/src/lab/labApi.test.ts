import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { LabApi, selftestNames } from './labApi.ts'

const board = 'a'.repeat(64)
const commandId = 'A'.repeat(22)
const json = (value: unknown, status = 200) => new Response(JSON.stringify(value), {
  status, headers: { 'Content-Type': 'application/json' },
})

const memory = new Map<string, string>()
const storage = {
  getItem: (key: string) => memory.get(key) ?? null,
  setItem: (key: string, value: string) => { memory.set(key, value) },
  removeItem: (key: string) => { memory.delete(key) },
}

beforeEach(() => {
  memory.clear()
  storage.setItem('tp.labToken', 'secret-test')
  vi.stubGlobal('localStorage', storage)
})
afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

describe('lab API', () => {
  it('self-test names are Turkish', () => {
    expect(selftestNames(['shell', 'vault', 'unknown'])).toBe('masaüstü, dosya kasası, unknown')
  })

  it('adds bearer header', async () => {
    const fetcher = vi.fn(async () => json([]))
    vi.stubGlobal('fetch', fetcher)
    await new LabApi().getBoards()
    expect(fetcher).toHaveBeenCalledWith('/v1/lab/boards', expect.objectContaining({
      headers: expect.objectContaining({ Authorization: 'Bearer secret-test' }),
    }))
  })

  it('401 clears token', async () => {
    const unauthorized = vi.fn()
    vi.stubGlobal('fetch', vi.fn(async () => json({ error: 'unauthorized' }, 401)))
    await expect(new LabApi(unauthorized).getBoards()).rejects.toMatchObject({ code: 'unauthorized' })
    expect(storage.getItem('tp.labToken')).toBeNull()
    expect(unauthorized).toHaveBeenCalledOnce()
  })

  it('lists and revokes devices through the authorized board endpoints', async () => {
    const devices = [{ id: 'phone', name: 'Phone', approvedAt: 100, revokedAt: null, holdsLease: false }]
    const fetcher = vi.fn()
      .mockResolvedValueOnce(json({ devices }))
      .mockResolvedValueOnce(new Response(null, { status: 204 }))
      .mockResolvedValueOnce(json({ error: 'not_found' }, 404))
    vi.stubGlobal('fetch', fetcher)
    const api = new LabApi()
    expect(await api.getDevices(board)).toEqual(devices)
    await api.revokeDevice(board, 'phone')
    const path = `/v1/lab/boards/${board}/devices`
    expect(fetcher).toHaveBeenNthCalledWith(1, path, expect.objectContaining({
      headers: expect.objectContaining({ Authorization: 'Bearer secret-test' }),
    }))
    expect(fetcher).toHaveBeenNthCalledWith(2, `${path}/phone`, expect.objectContaining({
      method: 'DELETE', headers: expect.objectContaining({ Authorization: 'Bearer secret-test' }),
    }))
    await expect(api.revokeDevice(board, 'phone')).rejects.toMatchObject({ code: 'not_found', status: 404 })
  })

  it('waits for command result', async () => {
    const fetcher = vi.fn()
      .mockResolvedValueOnce(json({ id: commandId }, 202))
      .mockResolvedValueOnce(json({ id: commandId, status: 'delivered' }))
      .mockResolvedValueOnce(json({ id: commandId, status: 'done', ok: true, data: { version: '1' } }))
    vi.stubGlobal('fetch', fetcher)
    const result = await new LabApi().command(board, 'info', {})
    expect(result.status).toBe('done')
    expect(fetcher).toHaveBeenCalledTimes(3)
    expect(fetcher.mock.calls[1]?.[0]).toBe('/v1/lab/commands/' + commandId + '?wait=30')
    expect(fetcher.mock.calls[2]?.[0]).toBe('/v1/lab/commands/' + commandId + '?wait=30')
  })

  it('live polling stops when off', async () => {
    vi.useFakeTimers()
    const fetcher = vi.fn(async () => new Response(new Blob(['jpeg']), {
      status: 200, headers: { 'X-TP-Shot-At': '123' },
    }))
    vi.stubGlobal('fetch', fetcher)
    const onFrame = vi.fn()
    const stop = new LabApi().startLivePolling(board, onFrame)
    await vi.advanceTimersByTimeAsync(6000)
    const beforeStop = fetcher.mock.calls.length
    const framesBeforeStop = onFrame.mock.calls.length
    expect(beforeStop).toBeGreaterThan(1)
    expect(framesBeforeStop).toBeGreaterThan(0)
    stop()
    await vi.advanceTimersByTimeAsync(9000)
    expect(fetcher).toHaveBeenCalledTimes(beforeStop)
    expect(onFrame).toHaveBeenCalledTimes(framesBeforeStop)
  })
})
