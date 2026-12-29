import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { isValidElement, type VNode, type ComponentChildren } from 'preact'
import type { BoardStateV2 } from '@tahtapilot/protocol'
import { UploadError } from './upload.ts'
import { strings } from '@tahtapilot/theme'
import type { BoardLink } from '../link/BoardLink.ts'
import { SendPanel } from './Send.tsx'
import { SendingSheet } from './SendingSheet.tsx'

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

const hooks = vi.hoisted(() => ({ values: [] as unknown[], index: 0 }))
vi.mock('preact/hooks', async (importOriginal) => {
  const original = await importOriginal<typeof import('preact/hooks')>()
  return {
    ...original,
    useState<T>(initial: T) {
      const index = hooks.index++
      if (!(index in hooks.values)) hooks.values[index] = initial
      const set = (next: T | ((current: T) => T)) => {
        hooks.values[index] = typeof next === 'function'
          ? (next as (current: T) => T)(hooks.values[index] as T) : next
      }
      return [hooks.values[index] as T, set] as [T, typeof set]
    },
    useRef<T>(initial: T) {
      const index = hooks.index++
      if (!(index in hooks.values)) hooks.values[index] = { current: initial }
      return hooks.values[index] as { current: T }
    },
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

type Element = VNode<{ children?: ComponentChildren; [key: string]: unknown }>
function elements(node: ComponentChildren): Element[] {
  if (Array.isArray(node)) return node.flatMap(elements)
  if (!isValidElement(node)) return []
  const element = node as Element
  return [element, ...elements(element.props.children)]
}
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

describe('sending notebook sheet', () => {
  beforeEach(() => {
    hooks.values = []
    hooks.index = 0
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
    const input = elements(panel()).find((element) => element.type === 'input' && element.props.multiple)
    const choose = input?.props.onChange as ((event: {
      currentTarget: { files: File[]; value: string }
    }) => void) | undefined
    expect(choose).toBeTypeOf('function')
    const target = {
      files: Array.from({ length: 11 }, (_, index) =>
        new File(['x'], `photo-${index}.png`, { type: 'image/png' })),
      value: 'selected',
    }
    choose?.({ currentTarget: target })
    const status = () => JSON.stringify(elements(panel()).find((element) =>
      element.type === 'div' && element.props.role === 'status')?.props.children ?? '')

    expect(fileActions.prepareFile).toHaveBeenCalledTimes(1)
    expect(fileActions.prepareFile).toHaveBeenCalledWith(target.files[0])
    expect(fileActions.uploadFile).not.toHaveBeenCalled()
    expect(status()).toContain(strings.send.batchLimit)
    vi.advanceTimersByTime(4000)
    expect(status()).not.toContain(strings.send.batchLimit)
    expect(status()).toContain(strings.send.preparing)
  })

  function stubFastBatch() {
    fileActions.prepareFile.mockImplementation(async () => ({
      ext: 'png', media: 'image', blob: new Blob(['x']), size: 1, sha256: 'a'.repeat(64),
    }))
    fileActions.uploadFile.mockImplementation(async () => ({ materialId: 'M'.repeat(22) }))
  }

  function selectFiles(count: number, next = props) {
    const input = elements(panel(next)).find((element) => element.type === 'input' && element.props.multiple)
    const choose = input?.props.onChange as ((event: {
      currentTarget: { files: File[]; value: string }
    }) => void) | undefined
    expect(choose).toBeTypeOf('function')
    choose?.({ currentTarget: {
      files: Array.from({ length: count }, (_, index) =>
        new File(['x'], `photo-${index}.png`, { type: 'image/png' })),
      value: 'selected',
    } })
  }

  function statusText(next = props) {
    return JSON.stringify(elements(panel(next)).find((element) =>
      element.type === 'div' && element.props.role === 'status')?.props.children ?? '')
  }

  it('the ten-file notice outlives a fast batch', async () => {
    vi.useFakeTimers()
    stubFastBatch()
    let resolveFinished: () => void = () => {}
    const finished = new Promise<void>((resolve) => { resolveFinished = resolve })
    const fast = { ...props, onLatestBatch: vi.fn((items: unknown[]) => {
      if (items.length === 10) resolveFinished()
    }) }

    selectFiles(11, fast)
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
    const fast = { ...props, onLatestBatch: vi.fn((items: unknown[]) => {
      if (items.length > 0) resolveFinished(items.length)
    }) }

    selectFiles(11, fast)
    expect(await finished).toBe(10)
    expect(statusText(fast)).toContain(strings.send.batchLimit)
    finished = new Promise<number>((resolve) => { resolveFinished = resolve })
    selectFiles(2, fast)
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
    const prepared = { ext: 'mp4', media: 'video', size: 5_000_000, sha256: 'a'.repeat(64), blob: new Blob(), durationMs: 9 }
    fileActions.prepareFile.mockResolvedValue(prepared)
    const whole = Promise.withResolvers<{ materialId: string }>()
    fileActions.uploadFile.mockImplementation((_link, _file, onProgress, onMaterial) => {
      onProgress(40)
      onMaterial(id)
      return whole.promise
    })
    const texts = (next = props) => elements(panel(next)).filter((element) => element.type === 'span')
      .flatMap((element) => element.props.children).filter((child) => typeof child === 'string')
    const picker = elements(panel()).find((element) => element.props.multiple === true)
    const files = [new File(['film'], 'Kuşlar.mp4')]
    ;(picker?.props.onChange as (event: unknown) => void)({ currentTarget: { files, value: '' } })
    await vi.advanceTimersByTimeAsync(0)
    expect(texts()).toContain(strings.send.uploadingVideo(40))
    const playing = { ...props, state: { open: { materialId: id, kind: 'media' } } as BoardStateV2 }
    expect(texts(playing)).toContain(strings.send.playingEarly(40))
    // Closed on the board, it is still sent to its end and nothing is waited for.
    expect(texts()).toContain(strings.send.uploading(40))
    whole.resolve({ materialId: id })
    await vi.advanceTimersByTimeAsync(0)
    expect(texts()).toContain(strings.send.opened)
    await vi.advanceTimersByTimeAsync(900)
    expect(sheet(panel())).toBeUndefined()
  })

  it('does not call a video opened that only an earlier try had started', async () => {
    vi.useFakeTimers()
    vi.stubGlobal('navigator', { onLine: true })
    vi.stubGlobal('document', Object.assign(new EventTarget(), { querySelector: () => null }))
    vi.stubGlobal('addEventListener', vi.fn())
    vi.stubGlobal('removeEventListener', vi.fn())
    const prepared = { ext: 'mp4', media: 'video', size: 5_000_000, sha256: 'a'.repeat(64), blob: new Blob(), durationMs: 9 }
    fileActions.prepareFile.mockResolvedValue(prepared)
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
    const texts = (next = props) => elements(panel(next)).filter((element) => element.type === 'span')
      .flatMap((element) => element.props.children).filter((child) => typeof child === 'string')
    const picker = elements(panel()).find((element) => element.props.multiple === true)
    const files = [new File(['film'], 'Kuşlar.mp4')]
    ;(picker?.props.onChange as (event: unknown) => void)({ currentTarget: { files, value: '' } })
    await vi.advanceTimersByTimeAsync(0)
    const playing = { ...props, state: { open: { materialId: first, kind: 'media' } } as BoardStateV2 }
    expect(texts(playing)).toContain(strings.send.playingEarly(0))
    broken.reject(new UploadError('failedNetwork'))
    await vi.advanceTimersByTimeAsync(60_000)
    expect(fileActions.uploadFile).toHaveBeenCalledTimes(2)
    expect(texts(playing)).not.toContain(strings.send.opened)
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
