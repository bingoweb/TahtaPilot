import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { isValidElement, type ReactElement, type ReactNode } from 'react'
import type { BoardState } from '@tahtapilot/protocol'
import type { BoardLink } from '../link/BoardLink.ts'
import { SendPanel } from './Send.tsx'
import { SendingSheet } from './SendingSheet.tsx'

const hooks = vi.hoisted(() => ({ values: [] as unknown[], index: 0 }))
vi.mock('react', async (importOriginal) => {
  const original = await importOriginal<typeof import('react')>()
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

type Element = ReactElement<{ children?: ReactNode; [key: string]: unknown }>
function elements(node: ReactNode): Element[] {
  if (Array.isArray(node)) return node.flatMap(elements)
  if (!isValidElement(node)) return []
  const element = node as Element
  return [element, ...elements(element.props.children)]
}
const props: Parameters<typeof SendPanel>[0] = {
  link: {} as BoardLink, state: null, status: 'board-online',
  send: vi.fn(async () => {}), onSent: vi.fn(), activeMaterialId: null,
  onActive: vi.fn(), latestBatch: [], onLatestBatch: vi.fn(),
  shared: null, onSharedHandled: vi.fn(),
}
function panel(next = props) {
  hooks.index = 0
  return SendPanel(next)
}
function sheet(tree: ReactNode) {
  return elements(tree).find((element) => element.type === SendingSheet)
}

describe('sending notebook sheet', () => {
  beforeEach(() => { hooks.values = []; hooks.index = 0 })
  afterEach(() => vi.useRealTimers())

  it('shown while sending', () => {
    panel()
    hooks.values[4] = 'uploading'
    hooks.values[5] = 25
    hooks.values[7] = { name: 'Hayvanlar.png', ext: 'png', media: 'image' }
    const component = sheet(panel())
    expect(component).toBeDefined()
    const rendered = SendingSheet(component?.props as Parameters<typeof SendingSheet>[0])
    const root = elements(rendered)[0]
    expect(root?.props.className).toBe('k-sending')
    expect(root?.props['data-phase']).toBe('uploading')
    expect(elements(rendered).some((element) => element.props.children === 'Hayvanlar')).toBe(true)
    expect(elements(rendered).some((element) =>
      element.props.style && (element.props.style as Record<string, number>)['--tp-progress'] === 0.25)).toBe(true)
  })

  it('is-sent after opened then unmounts after 900 ms', () => {
    vi.useFakeTimers()
    panel()
    hooks.values[4] = 'waiting'
    hooks.values[7] = { name: 'Hayvanlar.png', ext: 'png', media: 'image' }
    const opened = {
      ...props,
      activeMaterialId: 'M'.repeat(22),
      state: { scene: { kind: 'content', materialId: 'M'.repeat(22), media: 'image',
        zoom: 1, playing: false } } as BoardState,
    }
    panel(opened)
    const current = sheet(panel(opened))
    expect(current).toBeDefined()
    expect(elements(SendingSheet(current?.props as Parameters<typeof SendingSheet>[0]))[0]
      ?.props.className).toContain('is-sent')
    vi.advanceTimersByTime(899)
    expect(sheet(panel(opened))).toBeDefined()
    vi.advanceTimersByTime(1)
    expect(sheet(panel(opened))).toBeUndefined()
    const next = {
      ...opened,
      activeMaterialId: 'N'.repeat(22),
      state: { scene: { kind: 'content', materialId: 'N'.repeat(22), media: 'image',
        zoom: 1, playing: false } } as BoardState,
    }
    panel(next)
    expect(sheet(panel(next))).toBeUndefined()
  })
})
