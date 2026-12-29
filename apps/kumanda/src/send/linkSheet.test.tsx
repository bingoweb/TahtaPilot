import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { ComponentChildren } from 'preact'
import { strings } from '@tahtapilot/theme'
import { LinkSheet } from './LinkSheet.tsx'
import { SendPanel } from './Send.tsx'
import type { BoardLink } from '../link/BoardLink.ts'
import { hooks } from '../testing/hooks.ts'
import { elements, press, type Element } from '../testing/tree.ts'

// Exercise the real component element trees and handlers without a browser test dependency.
vi.mock('preact/hooks', async (importOriginal) => ({
  ...await importOriginal<typeof import('preact/hooks')>(),
  ...(await import('../testing/hooks.ts')).faked,
  useEffect() {},
}))

function findElement(node: ComponentChildren, type: string): Element {
  const found = elements(node).find((element) => element.type === type)
  if (!found) throw new Error('Missing ' + type)
  return found
}

function rerenderSheet(props: Parameters<typeof LinkSheet>[0]): ComponentChildren {
  hooks.index = 0
  return LinkSheet(props)
}

describe('web address sheet', () => {
  beforeEach(() => { hooks.values = [] })

  it('focuses the address field on open', () => {
    const tree = rerenderSheet({ onClose: vi.fn(), onSend: vi.fn() })
    const input = findElement(tree, 'input')
    expect(input.props).toMatchObject({
      type: 'text', inputMode: 'url', enterKeyHint: 'go', autofocus: true,
      autoCapitalize: 'off', autoCorrect: 'off', spellcheck: false,
      placeholder: 'örnek: eba.gov.tr', className: 'k-field',
    })
    const actions = elements(tree).find((element) =>
      element.type === 'div' && element.props.className === 'k-sheet-actions')
    expect(actions).toBeDefined()
    const buttons = elements(actions).filter((element) => element.type === 'button')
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
    const actions = (tree: ComponentChildren) => elements(tree).find((element) =>
      element.type === 'div' && element.props.className === 'k-tiles')
    let tree = renderPanel()
    let buttons = elements(actions(tree)).filter((element) => element.type === 'button')
    expect(buttons).toHaveLength(4)
    const linkButton = buttons.find((button) =>
      elements(button).some((element) => element.props.name === 'baglanti'))
    press(linkButton)
    tree = renderPanel()
    expect(actions(tree)).toBeUndefined()
    const sheet = elements(tree).find((element) => element.type === LinkSheet)
    expect(sheet).toBeDefined()
    ;(sheet?.props.onClose as () => void)()
    tree = renderPanel()
    buttons = elements(actions(tree)).filter((element) => element.type === 'button')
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
      elements(rerenderSheet(props)).find((element) => element.props.role === 'alert')?.props.children ?? '')
    const wrong = { onClose, onSend, initialUrl: 'ftp://eba' }
    submit(rerenderSheet(wrong))
    expect(onSend).not.toHaveBeenCalled()
    expect(alert(wrong)).toContain(strings.link.invalid)
    hooks.values = []
    const good = { onClose, onSend, initialUrl: 'eba.gov.tr' }
    submit(rerenderSheet(good))
    await vi.waitFor(() => expect(alert(good)).toContain(strings.link.failed))
    expect(findElement(rerenderSheet(good), 'input').props.value).toBe('eba.gov.tr')
    expect(onClose).not.toHaveBeenCalled()
  })
})
