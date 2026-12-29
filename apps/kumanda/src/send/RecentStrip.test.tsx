import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { ComponentChildren } from 'preact'
import type { BoardLink } from '../link/BoardLink.ts'
import type { BagItem } from './bag.ts'
import { RecentStrip } from './RecentStrip.tsx'
import { hooks } from '../testing/hooks.ts'
import { elements, press } from '../testing/tree.ts'

vi.mock('preact/hooks', async (importOriginal) => ({
  ...await importOriginal<typeof import('preact/hooks')>(),
  ...(await import('../testing/hooks.ts')).faked,
}))

const item = (n: number): BagItem => ({
  materialId: String(n).repeat(22), ext: 'pdf', media: 'pdf',
  displayName: 'lesson-' + n + '.pdf', blob: new Blob(['x']),
  size: 1, sha256: 'a'.repeat(64), sentAt: n,
})

const board = () => ({
  send: vi.fn(async () => ({ ok: true })),
  requestUpload: vi.fn(async () => ({ kind: 'dedup', materialId: 'X'.repeat(22) })),
}) as unknown as BoardLink

function strip(props: Parameters<typeof RecentStrip>[0]) {
  hooks.index = 0
  return RecentStrip(props)
}
function buttons(tree: ComponentChildren) {
  return elements(tree).filter((element) =>
    element.type === 'button' && element.props.className === 'k-recent__item tp-press')
}

describe('recent sent files', () => {
  beforeEach(() => { hooks.values = [] })

  it('shows the three newest', () => {
    const tree = strip({ items: [1, 2, 3, 4, 5].map(item), link: board(),
      currentMaterialId: null, onReopen: vi.fn(), onExpired: vi.fn() })
    expect(buttons(tree).map((button) => button.props['aria-label'])).toEqual([
      'lesson-5 dosyasını tahtada aç',
      'lesson-4 dosyasını tahtada aç',
      'lesson-3 dosyasını tahtada aç',
    ])
    expect(elements(tree).some((element) => element.props.children === 'Son gönderilenler')).toBe(true)
  })

  it('opens the whole list with one tap, newest first', () => {
    const props = { items: [1, 2, 3, 4, 5].map(item), link: board(), currentMaterialId: null, onReopen: vi.fn(), onExpired: vi.fn() }
    const all = (tree: ComponentChildren) => elements(tree).find((element) => element.props.className === 'k-recent__all tp-press')
    press(all(strip(props)))
    const tree = strip(props)
    expect(buttons(tree)).toHaveLength(5)
    expect(buttons(tree).at(-1)?.props['aria-label']).toBe('lesson-1 dosyasını tahtada aç')
    expect(all(tree)).toBeUndefined()
  })

  it('reopens through the Bag flow', async () => {
    const link = board()
    vi.mocked(link.send).mockResolvedValueOnce({
      v: 1, kind: 'ack', id: 'A'.repeat(22), ok: false, code: 'invalid_state',
    })
    const onReopen = vi.fn()
    const current = item(1)
    const tree = strip({ items: [current], link, currentMaterialId: null, onReopen, onExpired: vi.fn() })
    press(buttons(tree)[0])
    await vi.waitFor(() => expect(onReopen).toHaveBeenCalledWith(current, 'X'.repeat(22)))
    expect(link.send).toHaveBeenCalledWith('file.open', { materialId: current.materialId })
    expect(link.requestUpload).toHaveBeenCalledWith({
      ext: 'pdf', size: 1, sha256: 'a'.repeat(64),
    })
  })

  it('reopens restored metadata without uploading', async () => {
    const link = board()
    const current = { ...item(1), blob: null }
    const onReopen = vi.fn()
    const tree = strip({ items: [current], link, currentMaterialId: null, onReopen, onExpired: vi.fn() })
    press(buttons(tree)[0])
    await vi.waitFor(() => expect(onReopen).toHaveBeenCalledWith(current, current.materialId))
    expect(link.send).toHaveBeenCalledWith('file.open', { materialId: current.materialId })
    expect(link.requestUpload).not.toHaveBeenCalled()
  })

  it('removes an expired item and retains the message after the last item disappears', async () => {
    const link = board()
    vi.mocked(link.send).mockResolvedValueOnce({ v: 1, kind: 'ack', id: 'A'.repeat(22), ok: false, code: 'invalid_state' })
    const current = { ...item(1), blob: null }
    let items = [current]
    const onExpired = vi.fn((expired: BagItem) => { items = items.filter((entry) => entry.materialId !== expired.materialId) })
    const props = { link, currentMaterialId: null, onReopen: vi.fn(), onExpired }
    press(buttons(strip({ ...props, items }))[0])
    await vi.waitFor(() => expect(onExpired).toHaveBeenCalledWith(current))
    const tree = strip({ ...props, items })
    expect(buttons(tree)).toHaveLength(0)
    expect(elements(tree).some((element) => element.props.role === 'alert' &&
      element.props.children === 'Bu dosya tahtada artık yok. Telefondan yeniden seçip gönderin.')).toBe(true)
    expect(link.requestUpload).not.toHaveBeenCalled()
  })

  it('marks the open item, which can still be opened again', () => {
    const items = [item(1), item(2)]
    const tree = strip({ items, link: board(), currentMaterialId: items[1]!.materialId,
      onReopen: vi.fn(), onExpired: vi.fn() })
    const actions = buttons(tree)
    expect(actions[0]?.props['aria-current']).toBe('true')
    expect(actions[0]?.props.disabled).toBe(false)
    expect(actions[1]?.props.disabled).toBe(false)
  })
})
