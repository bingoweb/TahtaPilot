import { afterEach, describe, expect, it, vi } from 'vitest'
import { runStageSelfTest } from './selfTestProbe.ts'

type FakeMedia = {
  muted: boolean
  preload: string
  src: string
  addEventListener: (event: string, listener: () => void) => void
  removeEventListener: (event: string, listener: () => void) => void
  removeAttribute: (attribute: string) => void
  load: () => void
  fire: (event: string) => void
  loadedSrc: string[]
}

function fakeMedia(onLoad: 'canplay' | 'error' | 'none'): FakeMedia {
  const listeners = new Map<string, Set<() => void>>()
  const media: FakeMedia = {
    muted: false,
    preload: '',
    src: '',
    loadedSrc: [],
    addEventListener(event, listener) {
      if (!listeners.has(event)) listeners.set(event, new Set())
      listeners.get(event)!.add(listener)
    },
    removeEventListener(event, listener) { listeners.get(event)?.delete(listener) },
    removeAttribute(attribute) { if (attribute === 'src') media.src = '' },
    load() {
      media.loadedSrc.push(media.src)
      if (onLoad !== 'none' && media.src) queueMicrotask(() => media.fire(onLoad))
    },
    fire(event) { listeners.get(event)?.forEach((listener) => listener()) },
  }
  return media
}

const files: Record<string, { path: string; media: string }> = {
  selftestpdf00000000000: { path: '/vault/test.pdf', media: 'pdf' },
  selftestvideo000000000: { path: '/vault/test.mp4', media: 'video' },
  selftestaudio000000000: { path: '/vault/test.mp3', media: 'audio' },
}
const lookup = async (id: string) => files[id] ?? null
const fakeLoader = async (path: string) => ({ url: `blob:${path}`, release: vi.fn() })

afterEach(() => vi.useRealTimers())

describe('runStageSelfTest', () => {
  it('opens all three files without attaching any media to the page', async () => {
    const made: FakeMedia[] = []
    const openPdf = vi.fn(async () => 2)
    const result = await runStageSelfTest(lookup, () => {
      const element = fakeMedia('canplay')
      made.push(element)
      return element as unknown as HTMLMediaElement
    }, openPdf, fakeLoader)
    expect(result).toEqual({ pdfPages: 2, video: true, audio: true })
    expect(openPdf).toHaveBeenCalledWith('/vault/test.pdf')
    expect(made).toHaveLength(2)
    for (const element of made) {
      expect(element.muted).toBe(true)
      expect(element.preload).toBe('auto')
      expect(element.src).toBe('')
    }
  })

  it('reports media errors without claiming success', async () => {
    const result = await runStageSelfTest(lookup, () => fakeMedia('error') as unknown as HTMLMediaElement, async () => 2, fakeLoader)
    expect(result).toEqual({ pdfPages: 2, video: false, audio: false })
  })

  it('returns false when playback readiness times out after 20 seconds', async () => {
    vi.useFakeTimers()
    const probe = runStageSelfTest(lookup, () => fakeMedia('none') as unknown as HTMLMediaElement, async () => 2, fakeLoader)
    await vi.advanceTimersByTimeAsync(20_000)
    expect(await probe).toEqual({ pdfPages: 2, video: false, audio: false })
  })

  it('treats a missing vault entry as zero pages or unplayable media', async () => {
    const result = await runStageSelfTest(async () => null, () => {
      throw new Error('media should not be created')
    }, async () => { throw new Error('pdf should not be opened') }, fakeLoader)
    expect(result).toEqual({ pdfPages: 0, video: false, audio: false })
  })

  it('plays media from the loader URL and releases it', async () => {
    const made: FakeMedia[] = []
    const released = new Map<string, ReturnType<typeof vi.fn>>()
    const loadMedia = vi.fn(async (path: string) => {
      const release = vi.fn()
      released.set(path, release)
      return { url: `blob:${path}`, release }
    })
    const result = await runStageSelfTest(lookup, () => {
      const element = fakeMedia('canplay')
      made.push(element)
      return element as unknown as HTMLMediaElement
    }, async () => 2, loadMedia)
    expect(result).toEqual({ pdfPages: 2, video: true, audio: true })
    expect(loadMedia).toHaveBeenCalledTimes(2)
    expect(made.map((element) => element.loadedSrc[0]).sort())
      .toEqual(['blob:/vault/test.mp3', 'blob:/vault/test.mp4'])
    expect(released.get('/vault/test.mp4')).toHaveBeenCalledOnce()
    expect(released.get('/vault/test.mp3')).toHaveBeenCalledOnce()
  })

  it('a failing loader fails that media without creating an element', async () => {
    const makeMedia = vi.fn(() => fakeMedia('canplay') as unknown as HTMLMediaElement)
    const loadMedia = vi.fn(async () => { throw new Error('media fetch failed') })
    const result = await runStageSelfTest(lookup, makeMedia, async () => 2, loadMedia)
    expect(result).toEqual({ pdfPages: 2, video: false, audio: false })
    expect(loadMedia).toHaveBeenCalledTimes(2)
    expect(makeMedia).not.toHaveBeenCalled()
  })
})
