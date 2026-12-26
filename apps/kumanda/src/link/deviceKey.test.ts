import { afterEach, expect, it, vi } from 'vitest'
import { deviceKey } from './deviceKey.ts'

afterEach(() => { vi.unstubAllGlobals() })

it('says so when the phone cannot keep its key', async () => {
  type Tx = { error: Error; onabort?: () => void; objectStore: () => object }
  const close = vi.fn()
  const transaction = (): Tx => {
    const tx: Tx = {
      error: new Error('full'),
      objectStore: () => ({
        get: () => {
          const request: { result?: undefined; onsuccess?: () => void } = {}
          queueMicrotask(() => request.onsuccess?.())
          return request
        },
        // A full disk fails the commit: only `abort` is told, never `error`.
        put: () => queueMicrotask(() => tx.onabort?.()),
      }),
    }
    return tx
  }
  vi.stubGlobal('indexedDB', {
    open: () => {
      const request = { result: { transaction, close }, onsuccess: undefined as undefined | (() => void) }
      queueMicrotask(() => request.onsuccess?.())
      return request
    },
  })
  await expect(deviceKey()).rejects.toThrow('full')
  expect(close).toHaveBeenCalledOnce()
})
