import { describe, expect, it, vi } from 'vitest'
import type { PreparedFile } from './prepare.ts'
import { BatchQueue, processBatch } from './batch.ts'

const makeFile = (name: string) => new File(['x'], name, { type: 'application/pdf' })
const prepared = (size = 1): PreparedFile => ({
  blob: new Blob(['x']), ext: 'pdf', media: 'pdf', size, sha256: 'a'.repeat(64),
})

describe('ordered batch sending', () => {
  it('sends files one by one in order', async () => {
    const queue = new BatchQueue([makeFile('a.pdf'), makeFile('b.pdf'), makeFile('c.pdf')])
    const order: string[] = []
    let running = 0
    const result = await processBatch(queue, {
      prepare: async (file) => {
        running++
        expect(running).toBe(1)
        order.push('prepare:' + file.name)
        await Promise.resolve()
        running--
        return prepared()
      },
      confirmData: vi.fn(async () => true),
      upload: async (_file, _index, name) => {
        running++
        expect(running).toBe(1)
        order.push('upload:' + name)
        await Promise.resolve()
        running--
        return { materialId: `id-${name}` }
      },
      openFirst: async () => { order.push('open-first') },
    })
    expect(order).toEqual([
      'prepare:a.pdf', 'prepare:b.pdf', 'prepare:c.pdf',
      'upload:a.pdf', 'upload:b.pdf', 'upload:c.pdf', 'open-first',
    ])
    expect(result.sent.map((row) => row.materialId)).toEqual(['id-a.pdf', 'id-b.pdf', 'id-c.pdf'])
    expect(queue.items.map((item) => item.state)).toEqual(['sent', 'sent', 'sent'])
  })

  it('skips a failed file and continues', async () => {
    const queue = new BatchQueue(['a.pdf', 'bad.xyz', 'broken.pdf', 'last.pdf'].map(makeFile))
    const upload = vi.fn(async (_file: PreparedFile, _index: number, name: string) => {
      if (name === 'broken.pdf') throw new Error('upload failed')
      return { materialId: `id-${name}` }
    })
    const result = await processBatch(queue, {
      prepare: async (file) => {
        if (file.name === 'bad.xyz') throw new Error('unsupported')
        return prepared()
      },
      confirmData: vi.fn(async () => true),
      upload,
      openFirst: vi.fn(async () => {}),
    })
    expect(result.sent.map((row) => row.displayName)).toEqual(['a.pdf', 'last.pdf'])
    expect(result.failedNames).toEqual(['bad.xyz', 'broken.pdf'])
    expect(queue.items.map((item) => item.state)).toEqual(['sent', 'failed', 'failed', 'sent'])
    expect(upload.mock.calls.map((row) => row[2])).toEqual(['a.pdf', 'broken.pdf', 'last.pdf'])
  })

  it('lets only the first file that arrives open on the board', async () => {
    const queue = new BatchQueue(['broken.pdf', 'a.pdf', 'b.pdf', 'c.pdf'].map(makeFile))
    const opens: [string, boolean][] = []
    await processBatch(queue, {
      prepare: async () => prepared(),
      confirmData: vi.fn(async () => true),
      upload: async (_file, _index, name, open) => {
        opens.push([name, open])
        if (name === 'broken.pdf') throw new Error('upload failed')
        return { materialId: `id-${name}` }
      },
    })
    expect(opens).toEqual([['broken.pdf', true], ['a.pdf', true], ['b.pdf', false], ['c.pdf', false]])
  })

  it('asks the data question once for the summed size', async () => {
    const queue = new BatchQueue([makeFile('a.pdf'), makeFile('b.pdf')])
    const confirmData = vi.fn(async () => true)
    const upload = vi.fn(async () => ({ materialId: 'id' }))
    await processBatch(queue, {
      prepare: async () => prepared(30 * 1024 * 1024),
      confirmData, upload, openFirst: vi.fn(async () => {}),
    })
    expect(confirmData).toHaveBeenCalledExactlyOnceWith(60)
    expect(upload).toHaveBeenCalledTimes(2)
  })

  it('cancel stops the whole batch', async () => {
    const queue = new BatchQueue([makeFile('a.pdf'), makeFile('b.pdf')])
    const upload = vi.fn(async () => ({ materialId: 'id' }))
    const result = await processBatch(queue, {
      prepare: async () => prepared(30 * 1024 * 1024),
      confirmData: vi.fn(async () => false),
      upload, openFirst: vi.fn(async () => {}),
    })
    expect(result.cancelled).toBe(true)
    expect(result.sent).toEqual([])
    expect(upload).not.toHaveBeenCalled()
    expect(queue.items.map((item) => item.state)).toEqual(['waiting', 'waiting'])
  })

  it('ends on the first sent file', async () => {
    const queue = new BatchQueue([makeFile('a.pdf'), makeFile('b.pdf')])
    const order: string[] = []
    const openFirst = vi.fn(async (first: { materialId: string }) => {
      order.push('open:' + first.materialId)
    })
    await processBatch(queue, {
      prepare: async () => prepared(),
      confirmData: vi.fn(async () => true),
      upload: async (_file, _index, name) => {
        order.push('send:' + name)
        return { materialId: `id-${name}` }
      },
      openFirst,
    })
    expect(order).toEqual(['send:a.pdf', 'send:b.pdf', 'open:id-a.pdf'])
    expect(openFirst).toHaveBeenCalledTimes(1)
    const singleOpen = vi.fn(async () => {})
    await processBatch(new BatchQueue([makeFile('only.pdf')]), {
      prepare: async () => prepared(), confirmData: vi.fn(async () => true),
      upload: async () => ({ materialId: 'only' }), openFirst: singleOpen,
    })
    expect(singleOpen).not.toHaveBeenCalled()
  })

  it('brings the first file back only on a board that opened the others too', async () => {
    const openedFirst = async (kept: readonly (true | undefined)[]) => {
      const openFirst = vi.fn(async () => {})
      await processBatch(new BatchQueue(kept.map((_, index) => makeFile(`${index}.pdf`))), {
        prepare: async () => prepared(),
        confirmData: vi.fn(async () => true),
        upload: async (_file, index) => ({ materialId: `id-${index}`, ...(kept[index] ? { kept: true } : {}) }),
        openFirst,
      })
      return openFirst.mock.calls.map(([first]: unknown[]) => (first as { materialId: string }).materialId)
    }
    expect(await openedFirst([undefined, true, true])).toEqual([])
    expect(await openedFirst([undefined, undefined, undefined])).toEqual(['id-0'])
    // It was updated in between.
    expect(await openedFirst([undefined, undefined, true])).toEqual(['id-0'])
  })

  it('limits to ten files', () => {
    const files = Array.from({ length: 12 }, (_, i) => makeFile('file-' + i + '.pdf'))
    const queue = new BatchQueue(files)
    expect(queue.items).toHaveLength(10)
    expect(queue.items[0]?.displayName).toBe('file-0.pdf')
    expect(queue.items[9]?.displayName).toBe('file-9.pdf')
    expect(queue.items.every((item) => item.state === 'waiting')).toBe(true)
  })
})
