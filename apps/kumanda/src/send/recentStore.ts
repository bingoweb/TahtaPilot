import { MATERIAL_EXTENSIONS, MATERIAL_ID_PATTERN, MEDIA } from '@tahtapilot/protocol'
import { BAG_MAX_FILES, type BagItem } from './bag.ts'

const KEY = 'tp.recent.v1'
const RETENTION_MS = 7 * 24 * 60 * 60 * 1000
type RecentEntry = Omit<BagItem, 'blob'> & { boardName: string }

const extensions: readonly string[] = Object.values(MATERIAL_EXTENSIONS).flat()

function metadata(item: RecentEntry): RecentEntry {
  const { materialId, displayName, media, ext, size, sha256, sentAt, boardName } = item
  return { materialId, displayName, media, ext, size, sha256, sentAt, boardName }
}

function validEntry(value: unknown): value is RecentEntry {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) return false
  const entry = value as Record<string, unknown>
  return typeof entry.materialId === 'string' && MATERIAL_ID_PATTERN.test(entry.materialId) &&
    typeof entry.displayName === 'string' && MEDIA.some((media) => media === entry.media) &&
    typeof entry.ext === 'string' && extensions.includes(entry.ext) &&
    typeof entry.size === 'number' && Number.isSafeInteger(entry.size) && entry.size >= 0 &&
    typeof entry.sha256 === 'string' && /^[a-f0-9]{64}$/.test(entry.sha256) &&
    typeof entry.sentAt === 'number' && Number.isSafeInteger(entry.sentAt) &&
    typeof entry.boardName === 'string' && entry.boardName !== ''
}

/** The newest of each board: many files sent to one push out none of another. */
function retained(entries: readonly RecentEntry[], now: number): RecentEntry[] {
  const kept = new Map<string, number>()
  return entries.filter((entry) => entry.sentAt >= now - RETENTION_MS)
    .toSorted((a, b) => b.sentAt - a.sentAt)
    .filter(({ boardName }) => {
      const count = (kept.get(boardName) ?? 0) + 1
      kept.set(boardName, count)
      return count <= BAG_MAX_FILES
    })
}

function read(now: number): RecentEntry[] {
  try {
    const raw: unknown = JSON.parse(globalThis.localStorage.getItem(KEY) ?? '[]')
    return Array.isArray(raw) ? retained(raw.filter(validEntry).map(metadata), now) : []
  } catch {
    return []
  }
}

function write(entries: RecentEntry[]): void {
  try {
    globalThis.localStorage.setItem(KEY, JSON.stringify(entries))
  } catch {
    // Storage can be blocked or full; the current in-memory bag still works.
  }
}

export function loadRecent(boardName: string, now: number): BagItem[] {
  const entries = read(now)
  write(entries)
  return entries.filter((entry) => entry.boardName === boardName).map((entry) => {
    const { boardName: _boardName, ...item } = entry
    return { ...item, blob: null }
  })
}

export function saveRecent(items: readonly BagItem[], boardName: string, now: number): void {
  const entries = new Map(read(now).map((entry) => [entry.materialId, entry]))
  for (const item of items) {
    const entry = metadata({ ...item, boardName })
    if (validEntry(entry)) entries.set(entry.materialId, entry)
  }
  write(retained([...entries.values()], now))
}

export function removeRecent(materialId: string, boardName: string, now: number): void {
  write(read(now).filter((entry) => entry.materialId !== materialId || entry.boardName !== boardName))
}
