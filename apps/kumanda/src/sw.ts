type ShareFetchEvent = Event & { request: Request; respondWith(response: Promise<Response>): void }

export function saveShared(data: { files?: { blob: Blob; name: string }[]; text?: string; url?: string; at: number }): Promise<void> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open('tahtapilot-share', 1)
    request.onupgradeneeded = () => {
      if (!request.result.objectStoreNames.contains('inbox')) request.result.createObjectStore('inbox')
    }
    request.onerror = () => reject(request.error)
    request.onsuccess = () => {
      const db = request.result
      const transaction = db.transaction('inbox', 'readwrite')
      transaction.objectStore('inbox').put(data, 'last')
      transaction.oncomplete = () => { db.close(); resolve() }
      // Also after an error; a full disk is told by `abort` alone.
      transaction.onabort = () => { db.close(); reject(transaction.error) }
    }
  })
}

export async function handleShare(request: Request, save: typeof saveShared): Promise<Response> {
  const at = Date.now()
  try {
    const form = await request.formData()
    const files = form.getAll('dosya').filter((value): value is File =>
      value instanceof File && value.size > 0).slice(0, 10)
    const text = form.get('text')
    const url = form.get('url')
    await save({
      files: files.length ? files.map((file) => ({ blob: file, name: file.name })) : undefined,
      text: typeof text === 'string' ? text : undefined,
      url: typeof url === 'string' ? url : undefined,
      at,
    })
  } catch { /* fall through */ }
  return Response.redirect(`/?paylas=${at}`, 303)
}

self.addEventListener('fetch', (raw: Event) => {
  const event = raw as ShareFetchEvent
  if (event.request.method !== 'POST' || new URL(event.request.url).pathname !== '/paylas') return
  event.respondWith(handleShare(event.request, saveShared))
})
