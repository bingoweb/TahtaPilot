import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { BoardLink, UploadOffer } from '../link/BoardLink.ts'
import type { Film, FilmSink } from './film.ts'
import { FILM_PIECE, Pieces, ROOM_EVERY_MS, uploadFilm } from './filmUpload.ts'
import { uploadFile } from './upload.ts'
import type { PreparedFile } from './prepare.ts'

const ID = 'A'.repeat(22)
const SHA = 'c'.repeat(64)
const TICKET: UploadOffer = { kind: 'ticket', url: '/v1/transfer/ABC', materialId: ID }

type Request = { url: string; bytes: Uint8Array }

/** A server that keeps the pieces; `answers` overrules it, one request after another. */
class Server {
  static answers: (number | null)[] = []
  static requests: Request[] = []
  static kept = new Map<number, Uint8Array>()
  static last: number | null = null
  static dropped = 0
  static rooms: number[] = []
}

class FakeXHR {
  upload = { onprogress: null }
  onload: (() => void) | null = null
  onerror: (() => void) | null = null
  onabort: (() => void) | null = null
  status = 0
  responseText = ''
  private url = ''
  private over = false
  open(_method: string, url: string) { this.url = url }
  abort() {
    if (!this.over) this.onabort?.()
    this.over = true
  }
  async send(body: Blob) {
    const bytes = new Uint8Array(await body.arrayBuffer())
    if (this.over) return
    this.over = true
    const asked = new URL(this.url, 'https://x').searchParams
    if (asked.has('drop')) Server.dropped++
    if (asked.has('drop') || asked.has('room')) {
      this.status = asked.has('drop') ? 204 : Server.rooms.shift() ?? 200
      return this.onload?.()
    }
    Server.requests.push({ url: this.url, bytes })
    const forced = Server.answers.shift() ?? null
    if (forced === 0) return this.onerror?.()
    const query = new URL(this.url, 'https://x').searchParams
    if (forced === null) {
      const n = Number(query.get('piece'))
      Server.kept.set(n, bytes)
      if (query.has('last')) Server.last = n
    }
    const whole = Server.last !== null && Server.kept.size === Server.last + 1
    let size = 0
    for (const piece of Server.kept.values()) size += piece.length
    this.status = forced ?? (whole ? 201 : 200)
    this.responseText = JSON.stringify(whole ? { materialId: ID, size, sha256: SHA } : { materialId: ID })
    this.onload?.()
  }
}

const part = (n: number, size = 300_000) => new Uint8Array(size).fill(n + 1)

/** Ten seconds in ten parts. */
function film(more: Partial<Film> = {}): Film {
  return {
    durationMs: 10_000, size: 3_000_000,
    async make(sink: FilmSink, stop) {
      for (let n = 0; n < 10; n++) {
        stop.throwIfAborted()
        sink.write(part(n), n * 1000)
        await sink.room()
      }
    },
    ...more,
  }
}

const link = (offer: UploadOffer) => ({
  requestFilm: vi.fn(async () => offer),
  requestUpload: vi.fn(async (): Promise<UploadOffer> => ({ kind: 'dedup', materialId: 'B'.repeat(22) })),
}) as unknown as BoardLink

/** One run of bytes; never as lists of numbers, which took seconds on a busy machine (D166). */
const joined = (pieces: Uint8Array[]) => {
  const all = new Uint8Array(pieces.reduce((size, { length }) => size + length, 0))
  let at = 0
  for (const piece of pieces) {
    all.set(piece, at)
    at += piece.length
  }
  return all
}
const together = () => joined([...Server.kept].toSorted(([a], [b]) => a - b).map(([, bytes]) => bytes))

beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true, advanceTimeDelta: 100 })
  vi.stubGlobal('XMLHttpRequest', FakeXHR)
  vi.stubGlobal('addEventListener', vi.fn())
  vi.stubGlobal('removeEventListener', vi.fn())
  vi.stubGlobal('document', Object.assign(new EventTarget(), { visibilityState: 'visible' }))
})
afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
  Server.answers = []
  Server.requests = []
  Server.kept.clear()
  Server.last = null
  Server.dropped = 0
  Server.rooms = []
})

describe('a film that is made while it is sent', () => {
  it('says when it is not to open by itself', async () => {
    const board = link(TICKET)
    expect(await uploadFilm(board, film(), vi.fn())).not.toHaveProperty('kept')
    expect(board.requestFilm).toHaveBeenLastCalledWith({ size: 3_000_000, durationMs: 10_000 })
    const keeps = link({ ...TICKET, open: false } as UploadOffer)
    expect(await uploadFilm(keeps, film(), vi.fn(), undefined, undefined, false)).toMatchObject({ kept: true })
    expect(keeps.requestFilm).toHaveBeenLastCalledWith({ size: 3_000_000, durationMs: 10_000, open: false })
  })

  it('goes in pieces that tell how far they reach', async () => {
    const progress: number[] = []
    const onMaterial = vi.fn()
    const sent = await uploadFilm(link(TICKET), film(), (percent) => progress.push(percent), onMaterial)
    expect(sent).toEqual({ materialId: ID, size: 3_000_000, sha256: SHA })
    expect(onMaterial).toHaveBeenCalledWith(ID)
    const all = joined(Array.from({ length: 10 }, (_, n) => part(n))), got = together()
    expect(got.length).toBe(all.length)
    expect(got.every((byte, at) => byte === all[at])).toBe(true)
    const urls = Server.requests.map(({ url }) => url).toSorted()
    // The first piece ends in the second part, which begins at one second.
    expect(urls[0]).toBe('/v1/transfer/ABC?piece=0&ms=1000')
    expect(urls.at(-1)).toBe('/v1/transfer/ABC?piece=5&ms=10000&last=1')
    expect(Server.requests.filter(({ bytes }) => bytes.length === FILM_PIECE)).toHaveLength(5)
    expect(progress).toEqual(progress.toSorted((a, b) => a - b))
    expect(progress.at(-1)).toBe(100)
  })

  it('never ends with an empty piece', async () => {
    const pieces = new Pieces()
    pieces.write(new Uint8Array(FILM_PIECE), 0)
    pieces.end(5)
    expect(await pieces.next()).toMatchObject({ n: 0, ms: 5, last: true })
    expect(await pieces.next()).toBeNull()
  })

  it('sends again what a break or a full server refused', async () => {
    Server.answers = [0, 503]
    const waits: boolean[] = []
    const sent = await uploadFilm(link(TICKET), film(), vi.fn(), undefined, (waiting) => waits.push(waiting))
    expect(sent?.size).toBe(3_000_000)
    expect(together().length).toBe(3_000_000)
    expect(waits[0]).toBe(true)
    expect(waits.at(-1)).toBe(false)
  })

  it('asks for room with one small question while the board is behind', async () => {
    Server.answers = [429, 429, 429]
    Server.rooms = [429, 429, 200]
    const sending = uploadFilm(link(TICKET), film(), vi.fn())
    for (let n = 0; n < 4; n++) await vi.advanceTimersByTimeAsync(ROOM_EVERY_MS)
    const sent = await sending
    expect(sent?.size).toBe(3_000_000)
    // The three that were refused went once more, and nothing else.
    expect(Server.requests).toHaveLength(6 + 3)
    expect(Server.rooms).toEqual([])
    expect(Server.dropped).toBe(0)
  })

  it('rests while the network is behind', async () => {
    const pieces = new Pieces()
    for (let n = 0; n < 8; n++) pieces.write(new Uint8Array(FILM_PIECE), n)
    pieces.write(new Uint8Array(1), 8)
    let free = false
    const room = pieces.room().then(() => { free = true })
    await Promise.resolve()
    expect(free).toBe(false)
    await pieces.next()
    await room
    expect(free).toBe(true)
  })

  it('is made anew when the phone was locked meanwhile', async () => {
    const locked = film({
      async make() {
        Object.assign(document, { visibilityState: 'hidden' })
        document.dispatchEvent(new Event('visibilitychange'))
        throw new Error('the coder is gone')
      },
    })
    await expect(uploadFilm(link(TICKET), locked, vi.fn())).rejects.toMatchObject({ code: 'failedNetwork' })
    await vi.waitFor(() => expect(Server.dropped).toBe(1))
  })

  it('keeps what was decided first', async () => {
    // The maker gives up while the phone still asks the board for room.
    Server.answers = [429]
    Server.rooms = Array<number>(200).fill(429)
    const stuck = film({ async make(sink) {
      for (let n = 0; n < 4; n++) sink.write(part(n), n * 1000)
      await new Promise((resolve) => setTimeout(resolve, 3000))
      throw new Error('the coder is stuck')
    } })
    const sending = uploadFilm(link(TICKET), stuck, vi.fn())
    for (let n = 0; n < 4; n++) await vi.advanceTimersByTimeAsync(ROOM_EVERY_MS)
    expect(await sending).toBeNull()
  })

  it('starts anew when the server has forgotten it', async () => {
    Server.answers = [410]
    await expect(uploadFilm(link(TICKET), film(), vi.fn())).rejects.toMatchObject({ code: 'failedNetwork' })
  })

  it.each([
    ['the board does not know films', { kind: 'error', code: 'unsupported' } as UploadOffer, film(), []],
    ['the phone cannot make it', TICKET, film({ make: async (sink) => {
      sink.write(part(0), 0)
      throw new Error('no encoder')
    } }), []],
    ['the server does not take it', TICKET, film(), [413]],
  ])('sends the file itself when %s', async (_why, offer, made, answers) => {
    Server.answers = answers
    const original: PreparedFile = { ext: 'mov', media: 'video', blob: new Blob(['x']), size: 60 << 20, sha256: SHA }
    const prepared: PreparedFile = { ...original, size: 3_000_000, sha256: '', durationMs: 10_000,
      film: { ...made, instead: async () => original } }
    const board = link(offer)
    // It is much larger than what the teacher was told.
    const ask = vi.fn(async () => true)
    const sent = await uploadFile(board, prepared, vi.fn(), undefined, undefined, ask)
    expect(sent).toEqual({ materialId: 'B'.repeat(22), sent: original })
    expect(ask).toHaveBeenCalledWith(60 << 20)
    // A new try neither makes the film nor asks again.
    await uploadFile(board, prepared, vi.fn(), undefined, undefined, ask)
    expect(ask).toHaveBeenCalledOnce()
    expect(board.requestFilm).toHaveBeenCalledOnce()
    await expect(uploadFile(link({ kind: 'error', code: 'unsupported' }), { ...prepared }, vi.fn(), undefined, undefined,
      async () => false)).rejects.toMatchObject({ code: 'declined' })
  })
})
