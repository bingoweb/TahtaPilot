import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest'

let handleShare: typeof import('./sw.ts').handleShare
let saveShared: typeof import('./sw.ts').saveShared

beforeAll(async () => {
  vi.stubGlobal('self', { addEventListener: vi.fn() })
  vi.spyOn(Response, 'redirect').mockImplementation((url, status) =>
    new Response(null, { status, headers: { Location: String(url) } }))
  ;({ handleShare, saveShared } = await import('./sw.ts'))
})

afterAll(() => { vi.unstubAllGlobals(); vi.restoreAllMocks() })

describe('share target', () => {
  it('redirects with the attempt stamp after saving', async () => {
    const at = 1793540000000
    const clock = vi.spyOn(Date, 'now').mockReturnValue(at)
    const form = new FormData()
    form.set('dosya', new File(['lesson'], 'lesson.pdf', { type: 'application/pdf' }))
    form.set('text', 'message')
    form.set('url', 'https://example.org')
    const save = vi.fn().mockResolvedValue(undefined)
    const response = await handleShare(new Request('https://example.org/paylas', { method: 'POST', body: form }), save)
    expect(save).toHaveBeenCalledOnce()
    expect(save).toHaveBeenCalledWith(expect.objectContaining({
      files: [expect.objectContaining({ name: 'lesson.pdf', blob: expect.any(File) })],
      text: 'message', url: 'https://example.org', at,
    }))
    expect(response.status).toBe(303)
    expect(response.headers.get('Location')).toBe(`/?paylas=${at}`)
    clock.mockRestore()
  })

  it('redirects with the stamp when formData throws', async () => {
    const at = 1793540000001
    const clock = vi.spyOn(Date, 'now').mockReturnValue(at)
    const request = new Request('https://example.org/paylas', { method: 'POST' })
    vi.spyOn(request, 'formData').mockRejectedValue(new Error('bad form'))
    const save = vi.fn()
    const response = await handleShare(request, save)
    expect(save).not.toHaveBeenCalled()
    expect(response.status).toBe(303)
    expect(response.headers.get('Location')).toBe(`/?paylas=${at}`)
    clock.mockRestore()
  })

  it('gives up when the phone has no room for the file', async () => {
    const close = vi.fn()
    const tx = { objectStore: () => ({ put: vi.fn() }), error: new Error('full'), onabort: undefined as undefined | (() => void) }
    const request = { result: { transaction: () => tx, close }, onsuccess: undefined as undefined | (() => void) }
    vi.stubGlobal('indexedDB', { open: () => request })
    const saved = saveShared({ at: 1 })
    request.onsuccess?.()
    // A full disk fails the commit: only `abort` is told, never `error`.
    tx.onabort?.()
    await expect(saved).rejects.toThrow('full')
    expect(close).toHaveBeenCalledOnce()
  })

  it('redirects when saving throws', async () => {
    const response = await handleShare(new Request('https://example.org/paylas', { method: 'POST', body: new FormData() }), vi.fn().mockRejectedValue(new Error('storage')))
    expect(response.status).toBe(303)
    expect(response.headers.get('Location')).toMatch(/^\/\?paylas=\d{13}$/)
  })
})
