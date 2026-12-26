import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { takeShared } from './shareInbox.ts'

type Entry = { file?: Blob; name?: string; files?: { blob: Blob; name: string }[];
  text?: string; url?: string; at: number }
const rows = new Map<string, Entry>()
let full = false

function fakeIndexedDB() {
  const database = {
    objectStoreNames: { contains: () => false },
    createObjectStore: vi.fn(),
    close: vi.fn(),
    transaction: () => {
      const tx: { oncomplete?: () => void; onerror?: () => void; onabort?: () => void; error?: Error } = {}
      const store = {
        get: () => {
          const req: { result?: Entry; onsuccess?: () => void; onerror?: () => void } = {}
          queueMicrotask(() => { req.result = rows.get('last'); req.onsuccess?.() })
          return req
        },
        delete: () => {
          const req: { onsuccess?: () => void } = {}
          rows.delete('last')
          queueMicrotask(() => {
            req.onsuccess?.()
            if (!full) return tx.oncomplete?.()
            // A full disk fails the commit: only `abort` is told, never `error`.
            tx.error = new Error('full')
            tx.onabort?.()
          })
          return req
        },
      }
      return Object.assign(tx, { objectStore: () => store })
    },
  }
  vi.stubGlobal('indexedDB', {
    open: () => {
      const req: { result?: typeof database; onupgradeneeded?: () => void; onsuccess?: () => void } = {}
      queueMicrotask(() => {
        req.result = database
        req.onupgradeneeded?.()
        req.onsuccess?.()
      })
      return req
    },
  })
}

describe('Android share inbox', () => {
  beforeEach(() => { rows.clear(); full = false; fakeIndexedDB() })
  afterEach(() => { vi.unstubAllGlobals(); vi.restoreAllMocks() })

  it('takes and deletes the shared file', async () => {
    rows.set('last', { file: new Blob(['a'], { type: 'application/pdf' }), name: 'Lesson.pdf', at: Date.now() })
    const shared = await takeShared()
    expect(shared?.kind).toBe('files')
    if (shared?.kind === 'files') {
      expect(shared.files[0]?.name).toBe('Lesson.pdf')
      expect(shared.files[0]?.type).toBe('application/pdf')
    }
    expect(rows.has('last')).toBe(false)
    expect(await takeShared()).toBeNull()
  })

  it('gives up when the phone cannot write the change', async () => {
    full = true
    rows.set('last', { url: 'https://example.org', at: Date.now() })
    await expect(takeShared()).rejects.toThrow('full')
  })

  it('ignores entries older than 10 minutes', async () => {
    rows.set('last', { url: 'https://example.org', at: Date.now() - 600_001 })
    expect(await takeShared()).toBeNull()
    expect(rows.has('last')).toBe(false)
  })

  it('prefers file over url over text', async () => {
    rows.set('last', { file: new Blob(['x']), name: 'one.pdf', url: 'https://example.org',
      text: 'https://other.org', at: Date.now() })
    expect((await takeShared())?.kind).toBe('files')
    rows.set('last', { url: 'https://example.org/a', text: 'https://other.org', at: Date.now() })
    expect(await takeShared()).toEqual({ kind: 'link', url: 'https://example.org/a' })
  })

  it('extracts the first http url from text', async () => {
    rows.set('last', { text: 'Please read https://example.org/a then http://other.org/b', at: Date.now() })
    expect(await takeShared()).toEqual({ kind: 'link', url: 'https://example.org/a' })
  })

  it('returns the record whose at matches', async () => {
    const at = Date.now()
    rows.set('last', { url: 'https://example.org/a', at })
    expect(await takeShared(at)).toEqual({ kind: 'link', url: 'https://example.org/a' })
    expect(rows.has('last')).toBe(false)
  })

  it('rejects and deletes a record with another at', async () => {
    const at = Date.now()
    rows.set('last', { url: 'https://example.org/old', at })
    expect(await takeShared(at + 1)).toBeNull()
    expect(rows.has('last')).toBe(false)
  })

  it('without expectedAt behaves as before', async () => {
    rows.set('last', { url: 'https://example.org/a', at: Date.now() })
    expect(await takeShared()).toEqual({ kind: 'link', url: 'https://example.org/a' })
    expect(rows.has('last')).toBe(false)
  })

  it('returns several shared files', async () => {
    const files = [
      { blob: new Blob(['1'], { type: 'image/png' }), name: 'one.png' },
      { blob: new Blob(['2'], { type: 'application/pdf' }), name: 'two.pdf' },
    ]
    rows.set('last', { files, url: 'https://example.org', at: Date.now() })
    const result = await takeShared()
    expect(result?.kind).toBe('files')
    if (result?.kind === 'files') {
      expect(result.files.map((file) => file.name)).toEqual(['one.png', 'two.pdf'])
      expect(result.files.map((file) => file.type)).toEqual(['image/png', 'application/pdf'])
    }
    expect(rows.has('last')).toBe(false)
  })

  it('reads a legacy single-file record', async () => {
    rows.set('last', { file: new Blob(['old']), name: 'legacy.pdf', at: Date.now() })
    const result = await takeShared()
    expect(result?.kind).toBe('files')
    if (result?.kind === 'files') expect(result.files.map((file) => file.name)).toEqual(['legacy.pdf'])
  })
})
