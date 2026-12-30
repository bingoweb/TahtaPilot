import { firstHttpUrl } from './linkInput.ts'

const DATABASE = 'tahtapilot-share'
const STORE = 'inbox'
const KEY = 'last'
const MAX_AGE_MS = 10 * 60 * 1000

/** What the service worker keeps of a share until the page takes it. */
type ShareRecord = {
  files?: { blob: Blob; name: string }[]
  text?: string
  url?: string
  at: number
}

export type Shared = { kind: 'files'; files: File[] } | { kind: 'link'; url: string } | null
/** `text`: writing without an address, which no program on the board would show. */
type Taken = Shared | { kind: 'text' }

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

export async function takeShared(expectedAt?: number): Promise<Taken> {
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
      // Also after an error; a full disk is told by `abort` alone.
      transaction.onabort = () => reject(transaction.error)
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
  const url = firstHttpUrl(entry.url || '') || firstHttpUrl(entry.text || '')
  if (url) return { kind: 'link', url }
  return entry.text?.trim() || entry.url?.trim() ? { kind: 'text' } : null
}
