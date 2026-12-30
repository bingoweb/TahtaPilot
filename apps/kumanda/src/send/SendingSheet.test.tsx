import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { ComponentChildren } from 'preact'
import type { BoardStateV2 } from '@tahtapilot/protocol'
import { UploadError } from './upload.ts'
import { strings } from '@tahtapilot/theme'
import type { BoardLink } from '../link/BoardLink.ts'
import { SendPanel } from './Send.tsx'
import { SendingSheet } from './SendingSheet.tsx'
import { hooks } from '../testing/hooks.ts'
import { elements } from '../testing/tree.ts'

const fileActions = vi.hoisted(() => ({ prepareFile: vi.fn(), uploadFile: vi.fn() }))
vi.mock('./prepare.ts', async (importOriginal) => ({
  ...await importOriginal<typeof import('./prepare.ts')>(),
  prepareFile: fileActions.prepareFile,
}))
vi.mock('./upload.ts', async (importOriginal) => ({
  ...await importOriginal<typeof import('./upload.ts')>(),
  uploadFile: fileActions.uploadFile,
}))
vi.mock('./wakeLock.ts', () => ({ keepAwake: vi.fn(async () => () => {}) }))

vi.mock('preact/hooks', async (importOriginal) => {
  return {
    ...await importOriginal<typeof import('preact/hooks')>(),
    ...(await import('../testing/hooks.ts')).faked,
    useEffect(effect: () => void | (() => void), dependencies?: readonly unknown[]) {
      const index = hooks.index++
      const old = hooks.values[index] as {
        dependencies?: readonly unknown[]
        cleanup?: () => void
      } | undefined
      if (old && dependencies && old.dependencies &&
        dependencies.length === old.dependencies.length &&
        dependencies.every((value, position) => Object.is(value, old.dependencies?.[position]))) return
      old?.cleanup?.()
      const cleanup = effect()
      hooks.values[index] = { dependencies, cleanup }
    },
  }
})

const props: Parameters<typeof SendPanel>[0] = {
  link: {} as BoardLink, state: null, status: 'board-online',
  send: vi.fn(async () => true), onSent: vi.fn(), activeMaterialId: null,
  onActive: vi.fn(), latestBatch: [], onLatestBatch: vi.fn(),
  shared: null, onSharedHandled: vi.fn(),
}
function panel(next = props) {
  hooks.index = 0
  return SendPanel(next)
}
function sheet(tree: ComponentChildren) {
  return elements(tree).find((element) => element.type === SendingSheet)
}
function choose(files: File[], next = props) {
  const input = elements(panel(next)).find((element) => element.type === 'input' && element.props.multiple)
  ;(input?.props.onChange as (event: { currentTarget: { files: File[]; value: string } }) => void)(
    { currentTarget: { files, value: 'selected' } })
}
function choosePhotos(count: number, next = props): File[] {
  const files = Array.from({ length: count }, (_, index) =>
    new File(['x'], `photo-${index}.png`, { type: 'image/png' }))
  choose(files, next)
  return files
}
function statusText(next = props) {
  return JSON.stringify(elements(panel(next)).find((element) =>
    element.type === 'div' && element.props.role === 'status')?.props.children ?? '')
}
/** The lines of text that the panel shows. */
function lines(next = props) {
  return elements(panel(next)).filter((element) => element.type === 'span')
    .flatMap((element) => element.props.children).filter((child) => typeof child === 'string')
}
/** Chooses a video whose preparation is done at once. */
function chooseVideo() {
  fileActions.prepareFile.mockResolvedValue({
    ext: 'mp4', media: 'video', size: 5_000_000, sha256: 'a'.repeat(64), blob: new Blob(), durationMs: 9,
  })
  choose([new File(['film'], 'Kuşlar.mp4')])
}

describe('sending notebook sheet', () => {
  beforeEach(() => {
    hooks.values = []
    fileActions.prepareFile.mockReset()
    fileActions.uploadFile.mockReset()
  })
  afterEach(() => {
    vi.useRealTimers()
    vi.unstubAllGlobals()
  })

  it('more than ten files start preparing at once', () => {
    vi.useFakeTimers()
    fileActions.prepareFile.mockImplementation(() => new Promise(() => {}))
    const files = choosePhotos(11)
    expect(fileActions.prepareFile).toHaveBeenCalledTimes(1)
    expect(fileActions.prepareFile).toHaveBeenCalledWith(files[0])
    expect(fileActions.uploadFile).not.toHaveBeenCalled()
    expect(statusText()).toContain(strings.send.batchLimit)
    vi.advanceTimersByTime(4000)
    expect(statusText()).not.toContain(strings.send.batchLimit)
    expect(statusText()).toContain(strings.send.preparing)
  })

  function stubFastBatch() {
    fileActions.prepareFile.mockImplementation(async () => ({
      ext: 'png', media: 'image', blob: new Blob(['x']), size: 1, sha256: 'a'.repeat(64),
    }))
    fileActions.uploadFile.mockImplementation(async () => ({ materialId: 'M'.repeat(22) }))
  }
  const onScreen = (id: string) => ({ open: { materialId: id, kind: 'image' }, incoming: null }) as unknown as BoardStateV2

  const [first, second] = ['F'.repeat(22), 'S'.repeat(22)]
  const coming = { open: null, incoming: { materialId: first, status: 'downloading' } } as unknown as BoardStateV2
  /** Two photos of which the second is sent when `rest` is called; `keeps`: the board can leave it closed. */
  async function twoPhotos({ keeps = true, send = vi.fn(async () => true) } = {}) {
    vi.useFakeTimers()
    vi.stubGlobal('addEventListener', vi.fn())
    vi.stubGlobal('removeEventListener', vi.fn())
    vi.stubGlobal('document', Object.assign(new EventTarget(), { visibilityState: 'visible', querySelector: () => null }))
    stubFastBatch()
    const gone = Promise.withResolvers<{ materialId: string; kept?: true }>()
    fileActions.uploadFile.mockResolvedValueOnce({ materialId: first }).mockReturnValueOnce(gone.promise)
    let current = { ...props, send, onActive: vi.fn(), onLatestBatch: vi.fn() }
    current.onActive.mockImplementation((id: string) => { current = { ...current, activeMaterialId: id } })
    current.onLatestBatch.mockImplementation((items: []) => { current = { ...current, latestBatch: items } })
    choosePhotos(2, current)
    await vi.advanceTimersByTimeAsync(0)
    return {
      send,
      async rest() {
        gone.resolve({ materialId: second, ...(keeps ? { kept: true } : {}) })
        await vi.advanceTimersByTimeAsync(0)
        panel(current)
      },
      board(state: BoardStateV2 | null) {
        current = { ...current, state }
        panel(current)
      },
      name: () => (sheet(panel(current))?.props.file as { name: string } | undefined)?.name,
      lines: () => lines(current),
    }
  }

  it('names the file on the screen once several were sent', async () => {
    const photos = await twoPhotos()
    await photos.rest()
    expect(fileActions.uploadFile.mock.calls.map((call) => call.at(-1))).toEqual([true, false])
    // The board is still fetching it: nothing is said to be open.
    photos.board(coming)
    expect(photos.name()).toBe('photo-0.png')
    expect(photos.lines()).toContain(strings.send.boardDownloading)
    photos.board(onScreen(first))
    expect(photos.name()).toBe('photo-0.png')
    expect(photos.lines()).toContain(strings.send.opened)
    await vi.advanceTimersByTimeAsync(3000)
    expect(photos.name()).toBeUndefined()
    expect(photos.send).not.toHaveBeenCalled()
  })

  it('leaves the first of several closed when it was closed on the board', async () => {
    const photos = await twoPhotos()
    photos.board(onScreen(first))
    photos.board(null)
    await photos.rest()
    expect(photos.name()).toBeUndefined()
    expect(photos.send).not.toHaveBeenCalled()
    // What an earlier batch had shown does not count for the next one.
    hooks.values = []
    const next = await twoPhotos()
    await next.rest()
    expect(next.name()).toBe('photo-0.png')
  })

  it('ends when another file of the batch is on the screen', async () => {
    const photos = await twoPhotos()
    await photos.rest()
    photos.board(coming)
    photos.board(onScreen(second))
    expect(photos.name()).toBeUndefined()
    // Also while it still says that the first one is open.
    hooks.values = []
    const next = await twoPhotos()
    next.board(onScreen(first))
    await next.rest()
    expect(next.lines()).toContain(strings.send.opened)
    next.board(onScreen(second))
    expect(next.name()).toBeUndefined()
  })

  it('brings the first back on a board that opens every file', async () => {
    const photos = await twoPhotos({ keeps: false })
    photos.board(onScreen(second))
    await photos.rest()
    expect(photos.send).toHaveBeenCalledExactlyOnceWith('batch-first', 'file.open', { materialId: first })
    hooks.values = []
    const refused = await twoPhotos({ keeps: false, send: vi.fn(async () => false) })
    await refused.rest()
    expect(refused.name()).toBeUndefined()
  })

  it('the ten-file notice outlives a fast batch', async () => {
    vi.useFakeTimers()
    stubFastBatch()
    let resolveFinished: () => void = () => {}
    const finished = new Promise<void>((resolve) => { resolveFinished = resolve })
    const fast = { ...props, state: onScreen('M'.repeat(22)), onLatestBatch: vi.fn((items: unknown[]) => {
      if (items.length === 10) resolveFinished()
    }) }

    choosePhotos(11, fast)
    await finished
    expect(fileActions.prepareFile).toHaveBeenCalledTimes(10)
    expect(fileActions.uploadFile).toHaveBeenCalledTimes(10)
    expect(statusText(fast)).toContain(strings.send.batchLimit)
    vi.advanceTimersByTime(4000)
    expect(statusText(fast)).not.toContain(strings.send.batchLimit)
  })

  it('a new batch does not show the previous notice', async () => {
    vi.useFakeTimers()
    stubFastBatch()
    let resolveFinished: (count: number) => void = () => {}
    let finished = new Promise<number>((resolve) => { resolveFinished = resolve })
    const fast = { ...props, state: onScreen('M'.repeat(22)), onLatestBatch: vi.fn((items: unknown[]) => {
      if (items.length > 0) resolveFinished(items.length)
    }) }

    choosePhotos(11, fast)
    expect(await finished).toBe(10)
    expect(statusText(fast)).toContain(strings.send.batchLimit)
    finished = new Promise<number>((resolve) => { resolveFinished = resolve })
    choosePhotos(2, fast)
    expect(statusText(fast)).not.toContain(strings.send.batchLimit)
    expect(await finished).toBe(2)
    expect(statusText(fast)).not.toContain(strings.send.batchLimit)
  })

  it('shown while sending', () => {
    panel()
    hooks.values[4] = 'uploading'
    hooks.values[5] = 25
    hooks.values[7] = { name: 'Hayvanlar.png', ext: 'png', media: 'image' }
    const component = sheet(panel())
    expect(component).toBeDefined()
    const rendered = SendingSheet(component?.props as unknown as Parameters<typeof SendingSheet>[0])
    const root = elements(rendered)[0]
    expect(root?.props.className).toBe('k-sending')
    expect(root?.props['data-phase']).toBe('uploading')
    expect(elements(rendered).some((element) => element.props.children === 'Hayvanlar')).toBe(true)
    expect(elements(rendered).some((element) =>
      element.props.style && (element.props.style as Record<string, number>)['--tp-progress'] === 0.25)).toBe(true)
  })

  it('says that a video plays while the rest is sent', async () => {
    vi.useFakeTimers()
    const id = 'V'.repeat(22)
    const whole = Promise.withResolvers<{ materialId: string }>()
    fileActions.uploadFile.mockImplementation((_link, _file, onProgress, onMaterial) => {
      onProgress(40)
      onMaterial(id)
      return whole.promise
    })
    chooseVideo()
    await vi.advanceTimersByTimeAsync(0)
    expect(lines()).toContain(strings.send.uploadingVideo(40))
    const playing = { ...props, state: { open: { materialId: id, kind: 'media' } } as BoardStateV2 }
    expect(lines(playing)).toContain(strings.send.playingEarly(40))
    // Closed on the board, it is still sent to its end and nothing is waited for.
    expect(lines()).toContain(strings.send.uploading(40))
    whole.resolve({ materialId: id })
    await vi.advanceTimersByTimeAsync(0)
    expect(lines()).toContain(strings.send.opened)
    await vi.advanceTimersByTimeAsync(900)
    expect(sheet(panel())).toBeUndefined()
  })

  it('does not call a video opened that only an earlier try had started', async () => {
    vi.useFakeTimers()
    vi.stubGlobal('navigator', { onLine: true })
    vi.stubGlobal('document', Object.assign(new EventTarget(), { querySelector: () => null }))
    vi.stubGlobal('addEventListener', vi.fn())
    vi.stubGlobal('removeEventListener', vi.fn())
    const [first, second] = ['V'.repeat(22), 'W'.repeat(22)]
    const broken = Promise.withResolvers<never>()
    fileActions.uploadFile
      .mockImplementationOnce((_link, _file, _progress, onMaterial) => {
        onMaterial(first)
        return broken.promise
      })
      .mockImplementationOnce((_link, _file, _progress, onMaterial) => {
        onMaterial(second)
        return Promise.resolve({ materialId: second })
      })
    chooseVideo()
    await vi.advanceTimersByTimeAsync(0)
    const playing = { ...props, state: { open: { materialId: first, kind: 'media' } } as BoardStateV2 }
    expect(lines(playing)).toContain(strings.send.playingEarly(0))
    broken.reject(new UploadError('failedNetwork'))
    await vi.advanceTimersByTimeAsync(60_000)
    expect(fileActions.uploadFile).toHaveBeenCalledTimes(2)
    expect(lines(playing)).not.toContain(strings.send.opened)
  })

  it('is-sent after opened then unmounts after 900 ms', () => {
    vi.useFakeTimers()
    panel()
    hooks.values[4] = 'waiting'
    hooks.values[7] = { name: 'Hayvanlar.png', ext: 'png', media: 'image' }
    const opened = {
      ...props,
      activeMaterialId: 'M'.repeat(22),
      state: { open: { materialId: 'M'.repeat(22), kind: 'image' } } as BoardStateV2,
    }
    panel(opened)
    const current = sheet(panel(opened))
    expect(current).toBeDefined()
    expect(elements(SendingSheet(current?.props as unknown as Parameters<typeof SendingSheet>[0]))[0]
      ?.props.className).toContain('is-sent')
    vi.advanceTimersByTime(899)
    expect(sheet(panel(opened))).toBeDefined()
    vi.advanceTimersByTime(1)
    expect(sheet(panel(opened))).toBeUndefined()
    const next = {
      ...opened,
      activeMaterialId: 'N'.repeat(22),
      state: { open: { materialId: 'N'.repeat(22), kind: 'image' } } as BoardStateV2,
    }
    panel(next)
    expect(sheet(panel(next))).toBeUndefined()
  })
})
