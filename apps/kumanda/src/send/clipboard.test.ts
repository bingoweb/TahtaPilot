import { afterEach, describe, expect, it, vi } from 'vitest'
import { copiedFromPaste, readCopied } from './clipboard.ts'

function clipboardItem(entries: Record<string, Blob>) {
  return {
    types: Object.keys(entries),
    getType: vi.fn(async (type: string) => entries[type]!),
  }
}

function fakeClipboard(value: Record<string, unknown>) {
  vi.stubGlobal('navigator', { clipboard: value })
}

describe('copy from another app', () => {
  afterEach(() => vi.unstubAllGlobals())

  it('reads copied images as files', async () => {
    const picture = new Blob(['image'], { type: 'image/png' })
    fakeClipboard({ read: vi.fn(async () => [clipboardItem({ 'image/png': picture })]) })
    const result = await readCopied()
    expect(result.kind).toBe('files')
    if (result.kind === 'files') {
      expect(result.files).toHaveLength(1)
      expect(result.files[0]?.name).toMatch(/^Fotoğraf .+\.png$/)
      expect(result.files[0]?.type).toBe('image/png')
      expect(await result.files[0]?.text()).toBe('image')
    }
  })

  it('prefers images over text', async () => {
    const image = new Blob(['image'], { type: 'image/jpeg' })
    const text = new Blob(['https://example.org'], { type: 'text/plain' })
    fakeClipboard({ read: vi.fn(async () => [clipboardItem({ 'text/plain': text, 'image/jpeg': image })]) })
    const result = await readCopied()
    expect(result.kind).toBe('files')
    if (result.kind === 'files') expect(result.files[0]?.name).toMatch(/\.jpg$/)
  })

  it('finds a link in copied text', async () => {
    const clipboard = {
      read: vi.fn(async () => [clipboardItem({
        'text/plain': new Blob(['Read https://example.org/lesson first'], { type: 'text/plain' }),
      })]),
      readText: vi.fn(),
    }
    fakeClipboard(clipboard)
    expect(await readCopied()).toEqual({ kind: 'link', url: 'https://example.org/lesson' })
    expect(clipboard.readText).not.toHaveBeenCalled()
  })

  it('falls back to readText', async () => {
    fakeClipboard({ readText: vi.fn(async () => 'Here is http://example.org/lesson') })
    expect(await readCopied()).toEqual({ kind: 'link', url: 'http://example.org/lesson' })
  })

  it('empty clipboard', async () => {
    fakeClipboard({ read: vi.fn(async () => []) })
    expect(await readCopied()).toEqual({ kind: 'empty' })
  })

  it('permission rejection is blocked', async () => {
    fakeClipboard({ read: vi.fn(async () => { throw new DOMException('Denied', 'NotAllowedError') }) })
    expect(await readCopied()).toEqual({ kind: 'blocked' })
  })

  it('limits to ten images', async () => {
    const items = Array.from({ length: 12 }, () =>
      clipboardItem({ 'image/webp': new Blob(['x'], { type: 'image/webp' }) }))
    fakeClipboard({ read: vi.fn(async () => items) })
    const result = await readCopied()
    expect(result.kind).toBe('files')
    if (result.kind === 'files') expect(result.files).toHaveLength(10)
  })

  it('paste fallback takes image files before text', () => {
    const files = [new File(['p'], 'original.png', { type: 'image/png' })]
    const data = { files, getData: vi.fn(() => 'https://example.org') } as unknown as DataTransfer
    const result = copiedFromPaste(data)
    expect(result.kind).toBe('files')
    if (result.kind === 'files') expect(result.files[0]?.name).toMatch(/^Fotoğraf .+\.png$/)
    expect(data.getData).not.toHaveBeenCalled()
  })

  it('paste fallback extracts a copied URL', () => {
    const data = { files: [], getData: vi.fn(() => 'Go to https://example.org/notes') } as unknown as DataTransfer
    expect(copiedFromPaste(data)).toEqual({ kind: 'link', url: 'https://example.org/notes' })
  })
})
