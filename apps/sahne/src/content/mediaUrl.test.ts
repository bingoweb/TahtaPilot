import { afterEach, describe, expect, it, vi } from 'vitest'
import { loadMediaUrl } from './mediaUrl.ts'

afterEach(() => {
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
})

describe('loadMediaUrl', () => {
  it('fetches the file and returns a blob URL', async () => {
    const signal = new AbortController().signal
    const blob = new Blob(['video'], { type: 'video/mp4' })
    const response = { ok: true, blob: vi.fn(async () => blob) }
    const fetchFile = vi.fn(async () => response)
    vi.stubGlobal('fetch', fetchFile)
    const create = vi.spyOn(URL, 'createObjectURL').mockReturnValue('blob:loaded-video')
    const revoke = vi.spyOn(URL, 'revokeObjectURL').mockImplementation(() => {})

    const source = await loadMediaUrl('asset://localhost/video.mp4', signal)
    expect(fetchFile).toHaveBeenCalledWith('asset://localhost/video.mp4', { signal })
    expect(response.blob).toHaveBeenCalledOnce()
    expect(create).toHaveBeenCalledWith(blob)
    expect(source.url).toBe('blob:loaded-video')
    source.release()
    expect(revoke).toHaveBeenCalledExactlyOnceWith('blob:loaded-video')
  })

  it('rejects a failed response without creating a URL', async () => {
    const fetchFile = vi.fn(async () => ({ ok: false }))
    vi.stubGlobal('fetch', fetchFile)
    const create = vi.spyOn(URL, 'createObjectURL').mockReturnValue('blob:unwanted')

    await expect(loadMediaUrl('asset://localhost/missing.mp3')).rejects.toThrow('media fetch failed')
    expect(fetchFile).toHaveBeenCalledWith('asset://localhost/missing.mp3', { signal: undefined })
    expect(create).not.toHaveBeenCalled()
  })
})
