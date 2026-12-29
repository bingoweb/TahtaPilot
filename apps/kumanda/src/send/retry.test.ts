import { describe, expect, it, vi } from 'vitest'
import { UploadError } from './upload.ts'
import { browserRetry, withRetry, type RetryEnv } from './retry.ts'

function fakeEnv(overrides: Partial<RetryEnv> = {}): RetryEnv {
  return {
    sleep: vi.fn(async () => {}),
    online: vi.fn(() => true),
    waitOnline: vi.fn(async () => true),
    ...overrides,
  }
}

describe('file upload network retries', () => {
  it('retries network failure with 2s 5s 10s 20s waits', async () => {
    const run = vi.fn()
      .mockRejectedValueOnce(new UploadError('failedNetwork'))
      .mockRejectedValueOnce(new UploadError('failedNetwork'))
      .mockRejectedValueOnce(new UploadError('failedNetwork'))
      .mockRejectedValueOnce(new UploadError('failedNetwork'))
      .mockResolvedValueOnce('uploaded')
    const env = fakeEnv()
    await expect(withRetry(run, env, vi.fn())).resolves.toBe('uploaded')
    expect(run).toHaveBeenCalledTimes(5)
    expect(env.sleep).toHaveBeenCalledTimes(4)
    expect(vi.mocked(env.sleep).mock.calls.map(([ms]) => ms)).toEqual([2000, 5000, 10000, 20000])
  })

  it('stops after five attempts and throws last error', async () => {
    const failure = new UploadError('failedNetwork')
    const run = vi.fn(async () => { throw failure })
    const env = fakeEnv()
    await expect(withRetry(run, env, vi.fn())).rejects.toBe(failure)
    expect(run).toHaveBeenCalledTimes(5)
    expect(env.sleep).toHaveBeenCalledTimes(4)
  })

  it.each(['failedType', 'serverFull'] as const)('does not retry %s', async (code) => {
    const run = vi.fn(async () => { throw new UploadError(code) })
    const env = fakeEnv()
    await expect(withRetry(run, env, vi.fn())).rejects.toMatchObject({ code })
    expect(run).toHaveBeenCalledOnce()
    expect(env.sleep).not.toHaveBeenCalled()
  })

  it('visible page cuts the wait short', async () => {
    const page = Object.assign(new EventTarget(), { visibilityState: 'visible' })
    vi.stubGlobal('document', page)
    vi.stubGlobal('addEventListener', vi.fn())
    vi.stubGlobal('removeEventListener', vi.fn())
    const run = vi.fn().mockRejectedValueOnce(new UploadError('failedNetwork')).mockResolvedValue('uploaded')
    const waiting = vi.fn((on: boolean) => { if (on) setTimeout(() => page.dispatchEvent(new Event('visibilitychange'))) })
    const began = performance.now()
    await expect(withRetry(run, fakeEnv({ sleep: browserRetry.sleep }), waiting)).resolves.toBe('uploaded')
    expect(performance.now() - began).toBeLessThan(1500)
    expect(run).toHaveBeenCalledTimes(2)
    vi.unstubAllGlobals()
  })

  it('waits for online before retrying', async () => {
    const run = vi.fn().mockRejectedValueOnce(new UploadError('failedNetwork')).mockResolvedValue('uploaded')
    const env = fakeEnv({ online: vi.fn(() => false) })
    await expect(withRetry(run, env, vi.fn())).resolves.toBe('uploaded')
    expect(env.waitOnline).toHaveBeenCalledExactlyOnceWith(120000)
    expect(run).toHaveBeenCalledTimes(2)
  })

  it('gives up when offline for two minutes', async () => {
    const failure = new UploadError('failedNetwork')
    const run = vi.fn(async () => { throw failure })
    const env = fakeEnv({ online: vi.fn(() => false), waitOnline: vi.fn(async () => false) })
    await expect(withRetry(run, env, vi.fn())).rejects.toBe(failure)
    expect(env.waitOnline).toHaveBeenCalledExactlyOnceWith(120000)
    expect(run).toHaveBeenCalledOnce()
  })

  it('reports waiting on and off', async () => {
    const run = vi.fn()
      .mockRejectedValueOnce(new UploadError('failedNetwork'))
      .mockResolvedValueOnce('uploaded')
    const onWaiting = vi.fn()
    await withRetry(run, fakeEnv(), onWaiting)
    expect(onWaiting.mock.calls.map(([waiting]) => waiting)).toEqual([true, false])
  })
})
