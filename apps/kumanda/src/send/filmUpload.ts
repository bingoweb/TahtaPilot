import type { BoardLink } from '../link/BoardLink.ts'
import { watchAway } from './away.ts'
import { forgetUplink, rememberUplink, type Film, type FilmSink } from './film.ts'
import { pause } from './pause.ts'
import { put, UploadError, WAITS, type Put } from './upload.ts'

/** The server takes a film in pieces of this size: small, for a quick start. */
export const FILM_PIECE = 512 * 1024
const LANES = 3
/** So many finished pieces may wait for the network; then the maker rests. */
const AHEAD = 8
const SILENT_MS = 60_000
/** The board has not fetched enough yet: the phone asks for room, but not for ever. */
export const ROOM_EVERY_MS = 2000
const ROOM_TRIES = 150

type Piece = { n: number; ms: number; last: boolean; data: Uint8Array<ArrayBuffer> }
export type Filmed = { materialId: string; size: number; sha256: string; kept?: true }

/** Cuts what the maker writes into pieces and hands them to the lanes. */
export class Pieces implements FilmSink {
  private parts: Uint8Array<ArrayBuffer>[] = []
  private bytes = 0
  private ms = 0
  private count = 0
  private readonly ready: Piece[] = []
  private ended = false
  private wake = new Set<() => void>()
  /** How long the maker has waited for the network. */
  rested = 0

  write(data: Uint8Array<ArrayBuffer>, ms: number): void {
    // All that was written before this belongs to the time before `ms`.
    this.ms = ms
    this.parts.push(data)
    this.bytes += data.length
    // The last piece must not be empty: a full one waits for what follows it.
    while (this.bytes > FILM_PIECE) this.cut(FILM_PIECE, false)
    this.changed()
  }

  end(durationMs: number): void {
    this.ms = durationMs
    if (this.bytes > 0) this.cut(this.bytes, true)
    this.ended = true
    this.changed()
  }

  async room(): Promise<void> {
    const since = performance.now()
    while (this.ready.length >= AHEAD) await this.change()
    this.rested += performance.now() - since
  }

  /** The next piece; `null` after the last one. */
  async next(): Promise<Piece | null> {
    for (;;) {
      const piece = this.ready.shift()
      if (piece) {
        this.changed()
        return piece
      }
      if (this.ended) return null
      await this.change()
    }
  }

  /** Nothing more is wanted: whoever waits here goes on. */
  close(): void {
    this.ready.length = 0
    this.ended = true
    this.changed()
  }

  private cut(size: number, last: boolean): void {
    const data = new Uint8Array(size)
    for (let at = 0; at < size;) {
      const part = this.parts[0]!
      const taken = part.subarray(0, size - at)
      data.set(taken, at)
      at += taken.length
      if (taken.length === part.length) this.parts.shift()
      else this.parts[0] = part.subarray(taken.length)
    }
    this.bytes -= size
    if (!this.ended) this.ready.push({ n: this.count++, ms: this.ms, last, data })
  }

  private change(): Promise<void> {
    return new Promise((resolve) => this.wake.add(resolve))
  }

  private changed(): void {
    const wake = this.wake
    this.wake = new Set()
    for (const go of wake) go()
  }
}

function filmed(body: string): Filmed | null {
  try {
    const { materialId, size, sha256 } = JSON.parse(body) as Record<string, unknown>
    return typeof materialId === 'string' && Number.isSafeInteger(size) &&
      typeof sha256 === 'string' && /^[a-f0-9]{64}$/.test(sha256) ? { materialId, size: size as number, sha256 } : null
  } catch {
    return null
  }
}

/**
 * Makes the film and sends it at the same time. `null`: this board or this
 * phone cannot do it, and the file has to go as it is.
 */
export async function uploadFilm(
  link: Pick<BoardLink, 'requestFilm'>,
  film: Film,
  onProgress: (percent: number) => void,
  onMaterial?: (materialId: string) => void,
  onWaiting?: (waiting: boolean) => void,
  /** Whether the board opens it by itself. */
  open = true,
): Promise<Filmed | null> {
  const offer = await link.requestFilm({ size: film.size, durationMs: film.durationMs, ...(open ? {} : { open }) })
  if (offer.kind === 'error') {
    if (offer.code === 'unsupported') return null
    throw new UploadError(offer.code === 'spool_full' ? 'serverFull' : 'failedNetwork')
  }
  if (offer.kind !== 'ticket') throw new UploadError('failedNetwork')
  onMaterial?.(offer.materialId)

  const pieces = new Pieces()
  const stop = new AbortController()
  const requests = new Set<Put>()
  const began = performance.now()
  const end: { failure: UploadError | null; done: Filmed | null; noFilm: boolean } =
    { failure: null, done: null, noFilm: false }
  let breaks = 0
  let broken = false
  let waiting: Promise<void> | null = null
  let shown = 0
  let sent = 0
  let room: Promise<void> | null = null
  let boardWasBehind = false
  using away = watchAway()

  const halt = () => {
    stop.abort()
    pieces.close()
    for (const request of requests) request.stop()
  }
  const fail = (error: UploadError) => {
    // What stopped it first counts.
    if (stop.signal.aborted) return
    end.failure ??= error
    halt()
  }
  const show = (ms: number) => {
    const percent = Math.min(99, Math.floor(ms * 100 / film.durationMs))
    if (percent > shown) onProgress(shown = percent)
  }
  const rest = async (ms: number) => {
    waiting ??= pause(ms).finally(() => { waiting = null })
    await waiting
  }
  /** One small question at a time stands for all the pieces that wait. */
  const boardHasRoom = async () => {
    boardWasBehind = true
    for (let tries = 0; tries < ROOM_TRIES && !stop.signal.aborted; tries++) {
      await rest(ROOM_EVERY_MS)
      const status = await put(`${offer.url}?room=1`, new Blob([]), () => {}, SILENT_MS).status
      if (status === 200) return
      if (status === 410) return fail(new UploadError('failedNetwork'))
    }
    fail(new UploadError('serverFull'))
  }
  const deliver = async (piece: Piece) => {
    const url = `${offer.url}?piece=${piece.n}&ms=${piece.ms}${piece.last ? '&last=1' : ''}`
    while (!stop.signal.aborted) {
      const request = put(url, new Blob([piece.data]), () => {}, SILENT_MS)
      requests.add(request)
      const status = await request.status
      requests.delete(request)
      if (stop.signal.aborted) return
      if (status === 200 || status === 201) {
        breaks = 0
        sent += piece.data.length
        if (broken) onWaiting?.(broken = false)
        show(piece.ms)
        if (status === 201) {
          end.done = filmed(request.body())
          if (!end.done) fail(new UploadError('failedNetwork'))
        }
        return
      }
      if (status === 410) return fail(new UploadError('failedNetwork'))
      if (status === 429) {
        await (room ??= boardHasRoom().finally(() => { room = null }))
        continue
      }
      if (status === 507) return fail(new UploadError('serverFull'))
      if (status === 413 || status === 415) {
        // Not the film that was planned: the file itself may still go.
        end.noFilm = true
        return halt()
      }
      if (waiting === null) {
        if (breaks === WAITS.length) return fail(new UploadError('failedNetwork'))
        if (!broken) onWaiting?.(broken = true)
        breaks++
      }
      await rest(WAITS[breaks - 1]!)
    }
  }
  const lane = async () => {
    for (let piece = await pieces.next(); piece !== null; piece = await pieces.next()) await deliver(piece)
  }
  const make = async () => {
    try {
      await film.make(pieces, stop.signal)
      pieces.end(film.durationMs)
    } catch {
      if (stop.signal.aborted) return
      // A locked phone takes the coder away from the page: the film is made anew.
      if (away.was()) end.failure ??= new UploadError('failedNetwork')
      else if (end.failure === null) end.noFilm = true
      halt()
    }
  }
  await Promise.all([make(), ...Array.from({ length: LANES }, lane)])
  // The board need not wait for more of it.
  if (!end.done) void put(`${offer.url}?drop=1`, new Blob([]), () => {}, SILENT_MS).status
  if (end.failure) throw end.failure
  if (end.noFilm) {
    if (broken) onWaiting?.(false)
    return null
  }
  if (!end.done) throw new UploadError('failedNetwork')
  // Only a network that kept the maker waiting has shown what it can do.
  const took = performance.now() - began
  if (!boardWasBehind && !away.was()) {
    if (pieces.rested > took / 2) rememberUplink(sent, took)
    else if (pieces.rested < took / 10) forgetUplink()
  }
  onProgress(100)
  return end.done && offer.open === false ? { ...end.done, kept: true } : end.done
}
