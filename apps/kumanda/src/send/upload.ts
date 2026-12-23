import type { BoardLink } from '../link/BoardLink.ts'
import type { PreparedFile } from './prepare.ts'
import { pause } from './pause.ts'

export type UploadResult = { kind: 'uploaded' | 'dedup'; materialId: string }
export type UploadFailure = 'failedType' | 'failedNetwork' | 'serverFull' | 'expired'

/** The server takes a larger file in pieces of this size (docs/PROTOCOL.md §10). */
export const PIECE = 1024 * 1024
/** A smaller file goes in one request. */
export const WHOLE_BELOW = 2 * PIECE
const LANES = 3
/** A phone that left Wi-Fi may never hear of a request it had open: a piece of
    which nothing more goes out for so long is sent again. */
const SILENT_MS = 60_000
/** Waits after a break; each piece that arrives starts them over. */
const WAITS = [1000, 2000, 4000, 8000, 15_000, 30_000, 30_000, 30_000] as const

export class UploadError extends Error {
  constructor(readonly code: UploadFailure) { super(code) }
}

function failureForHTTP(status: number): UploadFailure {
  if (status === 410 || status === 415 || status === 422) return 'failedType'
  if (status === 507) return 'serverFull'
  return 'failedNetwork'
}

type Put = { status: Promise<number>; stop(): void }

/** Sends one request; status 0 is a broken connection. */
function put(url: string, blob: Blob, onBytes: (sent: number) => void, silent?: number): Put {
  const request = new XMLHttpRequest()
  const status = new Promise<number>((resolve) => {
    let timer: ReturnType<typeof setTimeout> | undefined
    const moved = () => {
      clearTimeout(timer)
      if (silent !== undefined) timer = setTimeout(() => request.abort(), silent)
    }
    const end = (code: number) => {
      clearTimeout(timer)
      resolve(code)
    }
    request.open('PUT', url)
    request.upload.onprogress = (event) => {
      moved()
      if (event.lengthComputable && event.total > 0) onBytes(event.loaded)
    }
    request.onload = () => end(request.status)
    request.onerror = () => end(0)
    request.onabort = () => end(0)
    moved()
    request.send(blob)
  })
  return { status, stop: () => request.abort() }
}

async function putWhole(url: string, blob: Blob, onProgress: (percent: number) => void): Promise<void> {
  const status = await put(url, blob, (sent) => onProgress(Math.min(100, Math.round(sent * 100 / blob.size)))).status
  if (status !== 201) throw new UploadError(failureForHTTP(status))
}

/** Sends the pieces a few at a time; a break costs only the pieces it caught. */
async function putPieces(
  url: string, blob: Blob, onProgress: (percent: number) => void, onWaiting?: (waiting: boolean) => void,
): Promise<void> {
  const count = Math.ceil(blob.size / PIECE)
  const sent = new Array<number>(count).fill(0)
  const open = new Set<Put>()
  let next = 0
  let breaks = 0
  let broken = false
  let shown = 0
  let failure: UploadError | null = null
  let waiting: Promise<void> | null = null

  const show = (index: number, bytes: number) => {
    sent[index] = bytes
    // The last percent is the server's answer; the bar never goes back.
    const percent = Math.min(99, Math.floor(sent.reduce((a, b) => a + b, 0) * 100 / blob.size))
    if (percent > shown) onProgress(shown = percent)
  }
  const fail = (error: UploadError) => {
    failure ??= error
    for (const request of open) request.stop()
  }
  const lane = async () => {
    while (next < count && failure === null) {
      const index = next++
      const piece = blob.slice(index * PIECE, (index + 1) * PIECE)
      for (;;) {
        const request = put(`${url}?piece=${index}`, piece, (bytes) => show(index, Math.min(bytes, piece.size)), SILENT_MS)
        open.add(request)
        const status = await request.status
        open.delete(request)
        if (failure !== null) return
        if (status === 200 || status === 201) {
          breaks = 0
          if (broken) onWaiting?.(broken = false)
          show(index, piece.size)
          break
        }
        show(index, 0)
        // The server no longer knows the address: the file starts again with a new one.
        if (status === 410) return fail(new UploadError('failedNetwork'))
        if (status === 415 || status === 422 || status === 507) return fail(new UploadError(failureForHTTP(status)))
        if (waiting === null) {
          if (breaks === WAITS.length) return fail(new UploadError('failedNetwork'))
          if (!broken) onWaiting?.(broken = true)
          waiting = pause(WAITS[breaks++]!).finally(() => { waiting = null })
        }
        await waiting
        if (failure !== null) return
      }
    }
  }
  await Promise.all(Array.from({ length: Math.min(LANES, count) }, lane))
  if (failure !== null) throw failure
}

export async function uploadFile(
  link: Pick<BoardLink, 'requestUpload'>,
  file: PreparedFile,
  onProgress: (percent: number) => void,
  onMaterial?: (materialId: string) => void,
  onWaiting?: (waiting: boolean) => void,
): Promise<UploadResult> {
  let offer: Awaited<ReturnType<BoardLink['requestUpload']>>
  try {
    offer = await link.requestUpload({
      ext: file.ext, size: file.size, sha256: file.sha256,
      ...(file.durationMs === undefined ? {} : { durationMs: file.durationMs }),
    })
  } catch {
    throw new UploadError('failedNetwork')
  }
  if (offer.kind === 'error') {
    throw new UploadError(offer.code === 'spool_full' ? 'serverFull' :
      offer.code === 'bad_request' ? 'failedType' : 'failedNetwork')
  }
  if (offer.kind === 'dedup') {
    onProgress(100)
    return { kind: 'dedup', materialId: offer.materialId }
  }
  if (!/^\/v1\/transfer\/[A-Za-z0-9_-]+$/.test(offer.url)) throw new UploadError('failedNetwork')
  onMaterial?.(offer.materialId)
  if (file.blob.size > WHOLE_BELOW) await putPieces(offer.url, file.blob, onProgress, onWaiting)
  else await putWhole(offer.url, file.blob, onProgress)
  onProgress(100)
  return { kind: 'uploaded', materialId: offer.materialId }
}
