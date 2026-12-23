import { beforeEach, describe, expect, it, vi } from 'vitest'
import { isValidElement, type VNode, type ComponentChildren } from 'preact'
import { strings } from '@tahtapilot/theme'
import { LinkSheet } from './LinkSheet.tsx'
import { SendPanel } from './Send.tsx'
import type { BoardLink } from '../link/BoardLink.ts'

// Exercise the real component element trees and handlers without a browser test dependency.
const hooks = vi.hoisted(() => ({ slots: [] as unknown[], index: 0 }))
vi.mock('preact/hooks', async (importOriginal) => {
  const actual = await importOriginal<typeof import('preact/hooks')>()
  return {
    ...actual,
    useState<S>(initial: S | (() => S)) {
      const index = hooks.index++
      if (!(index in hooks.slots)) hooks.slots[index] = typeof initial === 'function'
        ? (initial as () => S)() : initial
      const set = (next: S | ((prev: S) => S)) => {
        hooks.slots[index] = typeof next === 'function'
          ? (next as (prev: S) => S)(hooks.slots[index] as S) : next
      }
      return [hooks.slots[index] as S, set] as [S, typeof set]
    },
    useRef<T>(initial: T) {
      const index = hooks.index++
      if (!(index in hooks.slots)) hooks.slots[index] = { current: initial }
      return hooks.slots[index] as { current: T }
    },
    useEffect() {},
  }
})

type Element = VNode<{ children?: ComponentChildren; [name: string]: unknown }>

function allElements(node: ComponentChildren): Element[] {
  if (Array.isArray(node)) return node.flatMap(allElements)
  if (!isValidElement(node)) return []
  const element = node as Element
  return [element, ...allElements(element.props.children)]
}

function findElement(node: ComponentChildren, type: string): Element {
  const found = allElements(node).find((element) => element.type === type)
  if (!found) throw new Error('Missing ' + type)
  return found
}

function rerenderSheet(props: Parameters<typeof LinkSheet>[0]): ComponentChildren {
  hooks.index = 0
  return LinkSheet(props)
}

describe('web address sheet', () => {
  beforeEach(() => { hooks.slots = []; hooks.index = 0 })

  it('focuses the address field on open', () => {
    const tree = rerenderSheet({ onClose: vi.fn(), onSend: vi.fn() })
    const input = findElement(tree, 'input')
    expect(input.props).toMatchObject({
      type: 'text', inputMode: 'url', enterKeyHint: 'go', autofocus: true,
      autoCapitalize: 'off', autoCorrect: 'off', spellcheck: false,
      placeholder: 'örnek: eba.gov.tr', className: 'k-field',
    })
    const actions = allElements(tree).find((element) =>
      element.type === 'div' && element.props.className === 'k-sheet-actions')
    expect(actions).toBeDefined()
    const buttons = allElements(actions).filter((element) => element.type === 'button')
    expect(buttons.map((button) => button.props.children)).toEqual([
      strings.link.paste, strings.link.send,
    ])
    expect(buttons.map((button) => button.props.type)).toEqual(['button', 'submit'])
  })

  it('swaps the send tiles for the address sheet and closes both together', () => {
    const props: Parameters<typeof SendPanel>[0] = {
      link: {} as BoardLink, state: null, status: 'board-online',
      send: vi.fn(async () => true), onSent: vi.fn(), activeMaterialId: null,
      onActive: vi.fn(), latestBatch: [], onLatestBatch: vi.fn(),
      shared: null, onSharedHandled: vi.fn(), open: true, onOpenChange: vi.fn(),
    }
    const renderPanel = () => {
      hooks.index = 0
      return SendPanel(props)
    }
    const actions = (tree: ComponentChildren) => allElements(tree).find((element) =>
      element.type === 'div' && element.props.className === 'k-tiles')
    let tree = renderPanel()
    let buttons = allElements(actions(tree)).filter((element) => element.type === 'button')
    expect(buttons).toHaveLength(4)
    const linkButton = buttons.find((button) =>
      allElements(button).some((element) => element.props.name === 'baglanti'))
    expect(linkButton).toBeDefined()
    ;(linkButton?.props.onClick as () => void)()
    tree = renderPanel()
    expect(actions(tree)).toBeUndefined()
    const sheet = allElements(tree).find((element) => element.type === LinkSheet)
    expect(sheet).toBeDefined()
    ;(sheet?.props.onClose as () => void)()
    tree = renderPanel()
    buttons = allElements(actions(tree)).filter((element) => element.type === 'button')
    expect(buttons).toHaveLength(4)
    expect(props.onOpenChange).toHaveBeenCalledWith(false)
  })

  const submit = (tree: ComponentChildren) => {
    const preventDefault = vi.fn()
    ;(findElement(tree, 'form').props.onSubmit as (event: { preventDefault: () => void }) => void)({ preventDefault })
    expect(preventDefault).toHaveBeenCalledOnce()
  }

  it('enter opens the address with no second question', async () => {
    const onSend = vi.fn(async () => true)
    const onClose = vi.fn()
    submit(rerenderSheet({ onClose, onSend, initialUrl: 'eba.gov.tr' }))
    expect(onSend).toHaveBeenCalledWith('https://eba.gov.tr/')
    await vi.waitFor(() => expect(onClose).toHaveBeenCalledOnce())
  })

  it('keeps the address when it is wrong or the board did not open it', async () => {
    const onSend = vi.fn(async () => false)
    const onClose = vi.fn()
    const alert = (props: Parameters<typeof LinkSheet>[0]) => JSON.stringify(
      allElements(rerenderSheet(props)).find((element) => element.props.role === 'alert')?.props.children ?? '')
    const wrong = { onClose, onSend, initialUrl: 'ftp://eba' }
    submit(rerenderSheet(wrong))
    expect(onSend).not.toHaveBeenCalled()
    expect(alert(wrong)).toContain(strings.link.invalid)
    hooks.slots = []
    const good = { onClose, onSend, initialUrl: 'eba.gov.tr' }
    submit(rerenderSheet(good))
    await vi.waitFor(() => expect(alert(good)).toContain(strings.link.failed))
    expect(findElement(rerenderSheet(good), 'input').props.value).toBe('eba.gov.tr')
    expect(onClose).not.toHaveBeenCalled()
  })
})
