import { describe, expect, it, vi } from 'vitest'
import type { BoardLink } from '../link/BoardLink.ts'
import type { BagItem } from './bag.ts'
import { addBatchToBag, addToBag, bagWhen, displayStem, reopenFromBag, replaceBagMaterialId } from './bag.ts'

describe('bag day label', () => {
  const now = new Date(2026, 11, 14, 9, 5).getTime()
  it('says Bugün, Dün or the date before the time', () => {
    expect(bagWhen(new Date(2026, 11, 14, 8, 30).getTime(), now)).toBe('Bugün 08:30')
    expect(bagWhen(new Date(2026, 11, 13, 23, 59).getTime(), now)).toBe('Dün 23:59')
    expect(bagWhen(new Date(2026, 11, 8, 14, 0).getTime(), now)).toBe('8 Ara 14:00')
  })
})

const item = (number: number): BagItem => ({
  materialId: String(number).padStart(22, 'A'),
  ext: 'pdf',
  media: 'pdf',
  displayName: 'lesson-' + number + '.pdf',
  blob: new Blob(['data']),
  size: 4,
  sha256: 'a'.repeat(64),
  sentAt: 1_792_000_000_000 + number * 60_000,
})

describe('in-memory lesson bag', () => {
  it('displayStem drops only the last extension', () => {
    expect(displayStem('Hayvanlar.png')).toBe('Hayvanlar')
    expect(displayStem('a.b.pdf')).toBe('a.b')
    expect(displayStem('README')).toBe('README')
    expect(displayStem('.pdf')).toBe('.pdf')
    expect(displayStem('lesson.')).toBe('lesson.')
  })

  it('keeps last 10', () => {
    let bag: BagItem[] = []
    for (let i = 0; i < 12; i++) bag = addToBag(bag, item(i))
    expect(bag).toHaveLength(10)
    expect(bag.map((row) => row.displayName))
      .toEqual(Array.from({ length: 10 }, (_, i) => 'lesson-' + (i + 2) + '.pdf'))
    bag = addToBag(bag, item(11))
    expect(bag).toHaveLength(10)
    expect(bag.slice(-2).map((row) => row.displayName)).toEqual(['lesson-11.pdf', 'lesson-11.pdf'])
  })

  it('reopen invalid_state reuploads', async () => {
    const current = item(1)
    const board = {
      send: vi.fn(async () => ({ ok: false, code: 'invalid_state' })),
      requestUpload: vi.fn(async () => ({ kind: 'dedup', materialId: 'B'.repeat(22) })),
    } as unknown as BoardLink
    await expect(reopenFromBag(board, current, vi.fn()))
      .resolves.toEqual({ kind: 'reuploaded', materialId: 'B'.repeat(22) })
    expect(board.send).toHaveBeenCalledWith('content.open', {
      materialId: current.materialId, media: 'pdf',
    })
    expect(board.requestUpload).toHaveBeenCalledWith({
      ext: 'pdf', size: 4, sha256: 'a'.repeat(64),
    })
  })

  it('reports expired without uploading when the restored item is missing', async () => {
    const current = { ...item(1), blob: null }
    const board = {
      send: vi.fn(async () => ({ ok: false, code: 'invalid_state' })),
      requestUpload: vi.fn(),
    } as unknown as BoardLink
    await expect(reopenFromBag(board, current, vi.fn())).rejects.toMatchObject({ code: 'expired' })
    expect(board.requestUpload).not.toHaveBeenCalled()
  })

  it('keeps sentAt when a reopened item gets a new material id', async () => {
    const first = item(1)
    const second = item(2)
    const board = {
      send: vi.fn(async () => ({ ok: false, code: 'invalid_state' })),
      requestUpload: vi.fn(async () => ({ kind: 'dedup', materialId: 'B'.repeat(22) })),
    } as unknown as BoardLink
    const result = await reopenFromBag(board, first, vi.fn())
    const bag = replaceBagMaterialId([first, second], first, result.materialId)
    expect(bag[0]).toEqual({ ...first, materialId: 'B'.repeat(22) })
    expect(bag[0]?.sentAt).toBe(first.sentAt)
    expect(bag[1]).toBe(second)
  })

  it('adds every batch item', () => {
    const before = Array.from({ length: 8 }, (_, index) => item(index))
    const next = Array.from({ length: 5 }, (_, index) => item(index + 8))
    const bag = addBatchToBag(before, next)
    expect(bag).toHaveLength(10)
    expect(bag.map((row) => row.displayName))
      .toEqual(Array.from({ length: 10 }, (_, index) => 'lesson-' + (index + 3) + '.pdf'))
  })
})
