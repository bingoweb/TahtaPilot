import { describe, expect, it, vi } from 'vitest'
import { renderToStaticMarkup } from 'preact-render-to-string'
import { isValidElement, type VNode, type ComponentChildren } from 'preact'
import { strings } from '@tahtapilot/theme'
import { DevicesPanel } from './DevicesPanel.tsx'
import type { LabDevice } from './labApi.ts'

const devices: LabDevice[] = [
  { id: 'first', name: 'First phone', approvedAt: 1760000000, revokedAt: null, holdsLease: true },
  { id: 'old', name: 'Old phone', approvedAt: 1750000000, revokedAt: 1760000000, holdsLease: false },
]

type Element = VNode<{ children?: ComponentChildren; onClick?: () => void }>
function elements(node: ComponentChildren): Element[] {
  if (Array.isArray(node)) return node.flatMap(elements)
  if (!isValidElement(node)) return []
  const element = node as Element
  return [element, ...elements(element.props.children)]
}

describe('DevicesPanel', () => {
  it('lists the paired phones and offers removal only for active pairings', () => {
    const props = { devices, confirming: null, busy: false, onRequest: vi.fn(), onConfirm: vi.fn(), onCancel: vi.fn() }
    const tree = DevicesPanel(props)
    const html = renderToStaticMarkup(tree)
    expect(html).toContain(strings.lab.devices)
    expect(html).toContain('First phone')
    expect(html).toContain('Old phone')
    expect(html).toContain(strings.lab.connected)
    expect(html).toContain('data-revoked="true"')
    const buttons = elements(tree).filter((el) => el.type === 'button')
    expect(buttons).toHaveLength(1)
    expect(buttons[0]?.props.children).toBe(strings.lab.revoke)
    buttons[0]?.props.onClick?.()
    expect(props.onRequest).toHaveBeenCalledWith('first')
    expect(props.onConfirm).not.toHaveBeenCalled()
  })

  it('requires an explicit confirmation and allows cancellation', () => {
    const props = { devices, confirming: 'first', busy: false, onRequest: vi.fn(), onConfirm: vi.fn(), onCancel: vi.fn() }
    const tree = DevicesPanel(props)
    const html = renderToStaticMarkup(tree)
    expect(html).toContain(strings.lab.revokeConfirm('First phone'))
    const buttons = elements(tree).filter((el) => el.type === 'button')
    buttons.find((el) => el.props.children === strings.lab.revokeNo)?.props.onClick?.()
    expect(props.onCancel).toHaveBeenCalledOnce()
    expect(props.onConfirm).not.toHaveBeenCalled()
    buttons.find((el) => el.props.children === strings.lab.revokeYes)?.props.onClick?.()
    expect(props.onConfirm).toHaveBeenCalledWith('first')
  })
})
