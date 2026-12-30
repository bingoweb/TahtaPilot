import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { BagItem } from './bag.ts'
import { loadRecent, removeRecent, saveRecent } from './recentStore.ts'

const NOW = 1_800_000_000_000
const DAY = 86_400_000
const KEY = 'tp.recent.v1'
const item = (n: number, sentAt = NOW - 1000 + n): BagItem => ({
  materialId: String(n).padStart(22, 'A'), displayName: `lesson-${n}.pdf`,
  media: 'pdf', ext: 'pdf', size: 4, sha256: 'a'.repeat(64), sentAt, blob: new Blob(['data']),
})

describe('recent file metadata', () => {
  const storage = new Map<string, string>()
  beforeEach(() => {
    storage.clear()
    vi.stubGlobal('localStorage', {
      getItem: (key: string) => storage.get(key) ?? null,
      setItem: (key: string, value: string) => { storage.set(key, value) },
    })
  })
  afterEach(() => vi.unstubAllGlobals())

  it('round trips only metadata in newest-first order and merges the same material ID', () => {
    saveRecent([item(1), item(2)], 'Board A', NOW)
    const renamed = { ...item(1, NOW), displayName: 'updated.pdf' }
    saveRecent([renamed], 'Board A', NOW)
    expect(loadRecent('Board A', NOW)).toEqual([{ ...renamed, blob: null }, { ...item(2), blob: null }])
    expect(JSON.parse(storage.get(KEY)!)).toEqual([
      { materialId: renamed.materialId, displayName: 'updated.pdf', media: 'pdf', ext: 'pdf', size: 4, sha256: 'a'.repeat(64), sentAt: NOW, boardName: 'Board A' },
      { materialId: item(2).materialId, displayName: item(2).displayName, media: 'pdf', ext: 'pdf', size: 4, sha256: 'a'.repeat(64), sentAt: item(2).sentAt, boardName: 'Board A' },
    ])
  })

  it('keeps the newest thirty of each board', () => {
    saveRecent([item(99, NOW - DAY)], 'Board B', NOW)
    saveRecent(Array.from({ length: 31 }, (_, n) => item(n)), 'Board A', NOW)
    expect(loadRecent('Board A', NOW).map((entry) => entry.materialId)).toEqual(
      Array.from({ length: 30 }, (_, n) => item(30 - n).materialId))
    expect(loadRecent('Board B', NOW)).toHaveLength(1)
  })

  it('prunes expired entries on read and write', () => {
    saveRecent([item(1, NOW - 6 * DAY), item(2, NOW - 8 * DAY)], 'Board A', NOW)
    expect(loadRecent('Board A', NOW)).toEqual([{ ...item(1, NOW - 6 * DAY), blob: null }])
    expect(loadRecent('Board A', NOW + 2 * DAY)).toEqual([])
    expect(JSON.parse(storage.get(KEY)!)).toEqual([])
  })

  it('keeps other boards hidden and removes only the requested board entry', () => {
    saveRecent([item(1)], 'Board A', NOW)
    saveRecent([item(2)], 'Board B', NOW)
    expect(loadRecent('Board A', NOW)).toEqual([{ ...item(1), blob: null }])
    removeRecent(item(1).materialId, 'Board A', NOW)
    expect(loadRecent('Board A', NOW)).toEqual([])
    expect(loadRecent('Board B', NOW)).toEqual([{ ...item(2), blob: null }])
  })

  it('treats unreadable JSON and blocked storage as empty', () => {
    storage.set(KEY, '{')
    expect(loadRecent('Board A', NOW)).toEqual([])
    vi.stubGlobal('localStorage', { getItem: () => { throw Error('blocked') }, setItem: () => { throw Error('blocked') } })
    expect(loadRecent('Board A', NOW)).toEqual([])
    expect(() => saveRecent([item(1)], 'Board A', NOW)).not.toThrow()
  })
})
