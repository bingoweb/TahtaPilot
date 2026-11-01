import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest'

let handleShare: typeof import('./sw.ts').handleShare

beforeAll(async () => {
  vi.stubGlobal('self', { addEventListener: vi.fn() })
  vi.spyOn(Response, 'redirect').mockImplementation((url, status) =>
    new Response(null, { status, headers: { Location: String(url) } }))
  ;({ handleShare } = await import('./sw.ts'))
})

afterAll(() => { vi.unstubAllGlobals(); vi.restoreAllMocks() })

describe('share target', () => {
  it('redirects after saving', async () => {
    const form = new FormData()
    form.set('dosya', new File(['lesson'], 'lesson.pdf', { type: 'application/pdf' }))
    form.set('text', 'message')
    form.set('url', 'https://example.org')
    const save = vi.fn().mockResolvedValue(undefined)
    const response = await handleShare(new Request('https://example.org/paylas', { method: 'POST', body: form }), save)
    expect(save).toHaveBeenCalledOnce()
    expect(save).toHaveBeenCalledWith(expect.objectContaining({ name: 'lesson.pdf', text: 'message', url: 'https://example.org', at: expect.any(Number) }))
    expect(response.status).toBe(303)
    expect(response.headers.get('Location')).toBe('/?paylas=1')
  })

  it('redirects when formData throws', async () => {
    const request = new Request('https://example.org/paylas', { method: 'POST' })
    vi.spyOn(request, 'formData').mockRejectedValue(new Error('bad form'))
    const save = vi.fn()
    const response = await handleShare(request, save)
    expect(save).not.toHaveBeenCalled()
    expect(response.status).toBe(303)
    expect(response.headers.get('Location')).toBe('/?paylas=1')
  })

  it('redirects when saving throws', async () => {
    const response = await handleShare(new Request('https://example.org/paylas', { method: 'POST', body: new FormData() }), vi.fn().mockRejectedValue(new Error('storage')))
    expect(response.status).toBe(303)
    expect(response.headers.get('Location')).toBe('/?paylas=1')
  })
})
