import { normalizeUrl } from './linkInput.ts'

const DATABASE = 'tahtapilot-share'
const STORE = 'inbox'
const KEY = 'last'
const MAX_AGE_MS = 10 * 60 * 1000

export type ShareRecord = {
  file?: Blob
  name?: string
  files?: { blob: Blob; name: string }[]
  text?: string
  url?: string
  at: number
}

export type Shared = { kind: 'files'; files: File[] } | { kind: 'link'; url: string } | null

function openInbox(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(DATABASE, 1)
    request.onupgradeneeded = () => {
      if (!request.result.objectStoreNames.contains(STORE)) request.result.createObjectStore(STORE)
    }
    request.onsuccess = () => resolve(request.result)
    request.onerror = () => reject(request.error)
  })
}

function firstHttpUrl(value: string): string | null {
  for (const match of value.matchAll(/https?:\/\/[^\s<>"']+/gi)) {
    const parsed = normalizeUrl(match[0])
    if (parsed) return parsed.href
  }
  return null
}

export async function takeShared(expectedAt?: number): Promise<Shared> {
  const database = await openInbox()
  let entry: ShareRecord | undefined
  try {
    entry = await new Promise<ShareRecord | undefined>((resolve, reject) => {
      const transaction = database.transaction(STORE, 'readwrite')
      const store = transaction.objectStore(STORE)
      const request = store.get(KEY)
      let saved: ShareRecord | undefined
      request.onsuccess = () => {
        saved = request.result as ShareRecord | undefined
        store.delete(KEY)
      }
      request.onerror = () => reject(request.error)
      transaction.oncomplete = () => resolve(saved)
      transaction.onerror = () => reject(transaction.error)
    })
  } finally {
    database.close()
  }
  if (!entry || Date.now() - entry.at > MAX_AGE_MS) return null
  if (expectedAt !== undefined && entry.at !== expectedAt) return null
  if (entry.files?.length) {
    return {
      kind: 'files',
      files: entry.files.slice(0, 10).map(({ blob, name }) => new File([blob], name || 'shared', { type: blob.type })),
    }
  }
  if (entry.file instanceof Blob) {
    const file = new File([entry.file], entry.name || 'shared', { type: entry.file.type })
    return { kind: 'files', files: [file] }
  }
  const url = firstHttpUrl(entry.url || '') || firstHttpUrl(entry.text || '')
  return url ? { kind: 'link', url } : null
}
