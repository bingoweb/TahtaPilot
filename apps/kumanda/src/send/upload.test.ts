import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { BoardLink } from '../link/BoardLink.ts'
import { CloudLink } from '../link/CloudLink.ts'
import type { PreparedFile } from './prepare.ts'
import { PIECE, uploadFile } from './upload.ts'

const prepared: PreparedFile = {
  ext: 'pdf', media: 'pdf', size: 4, sha256: 'a'.repeat(64),
  blob: new Blob(['test'], { type: 'application/pdf' }),
}

class FakeXHR {
  static instances: FakeXHR[] = []
  static response = 201
  static networkError = false
  upload = { onprogress: null as ((e: ProgressEvent) => void) | null }
  onload: (() => void) | null = null
  onerror: (() => void) | null = null
  status = 0
  method = ''
  url = ''
  body: Document | XMLHttpRequestBodyInit | null = null
  constructor() { FakeXHR.instances.push(this) }
  open(method: string, url: string) { this.method = method; this.url = url }
  send(body: Document | XMLHttpRequestBodyInit | null) {
    this.body = body
    this.upload.onprogress?.({ lengthComputable: true, loaded: 1, total: 4 } as ProgressEvent)
    this.status = FakeXHR.response
    if (FakeXHR.networkError) this.onerror?.()
    else this.onload?.()
  }
}

const ticket = { kind: 'ticket' as const, url: '/v1/transfer/ABC', materialId: 'A'.repeat(22) }
const link = (result: unknown) => ({
  requestUpload: vi.fn(async () => result),
}) as unknown as BoardLink

describe('upload material to the board', () => {
  beforeEach(() => {
    vi.stubGlobal('document', Object.assign(new EventTarget(), { visibilityState: 'visible' }))
  })
  afterEach(() => {
    vi.unstubAllGlobals()
    vi.restoreAllMocks()
    FakeXHR.instances = []
    FakeXHR.response = 201
    FakeXHR.networkError = false
  })

  it('ticket uploads with progress', async () => {
    vi.stubGlobal('XMLHttpRequest', FakeXHR)
    const board = link(ticket)
    const progress = vi.fn()
    await expect(uploadFile(board, prepared, progress))
      .resolves.toEqual({ materialId: ticket.materialId })
    expect(board.requestUpload).toHaveBeenCalledWith({
      ext: 'pdf', size: 4, sha256: 'a'.repeat(64),
    })
    expect(FakeXHR.instances).toHaveLength(1)
    expect(FakeXHR.instances[0]?.method).toBe('PUT')
    expect(FakeXHR.instances[0]?.url).toBe(ticket.url)
    expect(FakeXHR.instances[0]?.body).toBe(prepared.blob)
    expect(progress).toHaveBeenCalledWith(25)
  })

  it('dedup skips upload', async () => {
    vi.stubGlobal('XMLHttpRequest', FakeXHR)
    await expect(uploadFile(link({ kind: 'dedup', materialId: 'B'.repeat(22) }), prepared, vi.fn()))
      .resolves.toEqual({ materialId: 'B'.repeat(22) })
    expect(FakeXHR.instances).toHaveLength(0)
  })

  it('dedup reports full progress', async () => {
    const progress = vi.fn()
    await expect(uploadFile(link({ kind: 'dedup', materialId: 'B'.repeat(22) }), prepared, progress))
      .resolves.toEqual({ materialId: 'B'.repeat(22) })
    expect(progress).toHaveBeenCalledOnce()
    expect(progress).toHaveBeenCalledWith(100)
  })

  it.each([
    [0, 'failedNetwork'],
    [503, 'failedNetwork'],
    // The address ran out, or the server was started again meanwhile: a new one is asked for.
    [410, 'failedNetwork'],
    [415, 'failedType'],
    [422, 'failedType'],
    [507, 'serverFull'],
  ])('maps HTTP %i to %s', async (status, code) => {
    FakeXHR.response = status
    vi.stubGlobal('XMLHttpRequest', FakeXHR)
    await expect(uploadFile(link(ticket), prepared, vi.fn())).rejects.toMatchObject({ code })
  })

  it('maps network errors', async () => {
    FakeXHR.networkError = true
    vi.stubGlobal('XMLHttpRequest', FakeXHR)
    await expect(uploadFile(link(ticket), prepared, vi.fn()))
      .rejects.toMatchObject({ code: 'failedNetwork' })
  })
})

describe('a larger file goes in pieces', () => {
  const size = 3 * PIECE + 5
  const film: PreparedFile = {
    ext: 'mp4', media: 'video', size, sha256: 'b'.repeat(64), durationMs: 60_000,
    blob: new Blob([new Uint8Array(size)]),
  }
  let answers: Record<number, number[]>
  let requests: number[]
  let open: number
  let most: number

  class PieceXHR extends EventTarget {
    upload = { onprogress: null as ((e: ProgressEvent) => void) | null }
    onload: (() => void) | null = null
    onerror: (() => void) | null = null
    onabort: (() => void) | null = null
    status = 0
    timeout = 0
    private piece = -1
    open(_method: string, url: string) { this.piece = Number(url.split('?piece=')[1]) }
    abort() { this.onabort?.() }
    send(body: Blob) {
      requests.push(this.piece)
      most = Math.max(most, ++open)
      this.upload.onprogress?.({ lengthComputable: true, loaded: body.size, total: body.size } as ProgressEvent)
      setTimeout(() => {
        open--
        this.status = answers[this.piece]?.shift() ?? 200
        if (this.status === 0) this.onerror?.()
        else this.onload?.()
      }, 10)
    }
  }

  beforeEach(() => {
    vi.useFakeTimers()
    vi.stubGlobal('XMLHttpRequest', PieceXHR)
    vi.stubGlobal('document', new EventTarget())
    vi.stubGlobal('addEventListener', vi.fn())
    vi.stubGlobal('removeEventListener', vi.fn())
    answers = {}
    requests = []
    open = most = 0
  })
  afterEach(() => {
    vi.useRealTimers()
    vi.unstubAllGlobals()
  })

  it('a few at a time, and says early which file it is', async () => {
    const board = link(ticket)
    const progress: number[] = []
    const material = vi.fn()
    const sent = uploadFile(board, film, (percent) => progress.push(percent), material)
    await vi.runAllTimersAsync()
    await expect(sent).resolves.toEqual({ materialId: ticket.materialId })
    expect(board.requestUpload).toHaveBeenCalledWith({
      ext: 'mp4', size, sha256: 'b'.repeat(64), durationMs: 60_000,
    })
    expect(requests).toEqual([0, 1, 2, 3])
    expect(most).toBe(3)
    expect(material).toHaveBeenCalledExactlyOnceWith(ticket.materialId)
    expect(progress).toEqual(progress.toSorted((a, b) => a - b))
    expect(progress.at(-1)).toBe(100)
  })

  it('a break costs only the piece it caught', async () => {
    answers = { 1: [0, 503], 3: [429] }
    const waiting = vi.fn()
    const sent = uploadFile(link(ticket), film, vi.fn(), undefined, waiting)
    await vi.runAllTimersAsync()
    await expect(sent).resolves.toMatchObject({ materialId: ticket.materialId })
    expect(waiting.mock.calls[0]).toEqual([true])
    expect(waiting.mock.lastCall).toEqual([false])
    expect(requests.toSorted((a, b) => a - b)).toEqual([0, 1, 1, 1, 2, 3, 3])
  })

  it('sends a piece again only when nothing more of it goes out', async () => {
    let first = true
    vi.stubGlobal('XMLHttpRequest', class extends PieceXHR {
      override send(body: Blob) {
        if (!first) return super.send(body)
        first = false
        requests.push(-1)
        // Slow, but it moves: 40 seconds between two signs of life. Then silence.
        const move = () => this.upload.onprogress?.(
          { lengthComputable: true, loaded: 1, total: body.size } as ProgressEvent)
        setTimeout(move, 40_000)
        setTimeout(move, 80_000)
      }
    })
    const sent = uploadFile(link(ticket), film, vi.fn())
    await vi.advanceTimersByTimeAsync(139_000)
    expect(requests).toEqual([-1, 1, 2, 3])
    await vi.runAllTimersAsync()
    await expect(sent).resolves.toMatchObject({ materialId: ticket.materialId })
    expect(requests).toEqual([-1, 1, 2, 3, 0])
  })

  it.each([
    [410, 'failedNetwork'],
    [415, 'failedType'],
    [422, 'failedType'],
    [500, 'failedNetwork'],
  ])('gives up after HTTP %i with %s', async (status, code) => {
    answers = { 1: new Array<number>(20).fill(status) }
    const sent = expect(uploadFile(link(ticket), film, vi.fn())).rejects.toMatchObject({ code })
    await vi.runAllTimersAsync()
    await sent
  })
})

describe('CloudLink upload ticket response', () => {
  class FakeSocket {
    static readonly OPEN = 1
    static readonly CONNECTING = 0
    readyState = 1
    sent: Record<string, unknown>[] = []
    onmessage: ((event: MessageEvent) => void) | null = null
    onclose: ((event: CloseEvent) => void) | null = null
    send(frame: string) { this.sent.push(JSON.parse(frame) as Record<string, unknown>) }
    receive(frame: unknown) { this.onmessage?.({ data: JSON.stringify(frame) } as MessageEvent) }
    close() { this.readyState = 3 }
  }

  let socket: FakeSocket
  beforeEach(() => {
    vi.useFakeTimers()
    socket = new FakeSocket()
    vi.stubGlobal('WebSocket', class { constructor() { return socket } static readonly OPEN = 1; static readonly CONNECTING = 0 })
    vi.stubGlobal('window', new EventTarget())
    const doc = new EventTarget()
    Object.defineProperty(doc, 'visibilityState', { value: 'visible' })
    vi.stubGlobal('document', doc)
    vi.stubGlobal('localStorage', { getItem: () => null })
  })
  afterEach(() => {
    vi.clearAllTimers()
    vi.useRealTimers()
    vi.unstubAllGlobals()
  })

  it('resolves the WebSocket upload-ticket without sending the filename', async () => {
    const board = new CloudLink('wss://example.test/v1/controller/ws')
    socket.receive({ t: 'ready', boardName: 'Board' })
    const offered = board.requestUpload({ ext: 'pdf', size: 4, sha256: 'a'.repeat(64) })
    expect(socket.sent.find((frame) => frame.t === 'upload')).toEqual({
      t: 'upload', ext: 'pdf', size: 4, sha256: 'a'.repeat(64),
    })
    socket.receive({ t: 'upload-ticket', url: '/v1/transfer/ABC', materialId: 'A'.repeat(22) })
    await expect(offered).resolves.toEqual({
      kind: 'ticket', url: '/v1/transfer/ABC', materialId: 'A'.repeat(22),
    })
  })

  it('returns timeout after 15 seconds without a response', async () => {
    const board = new CloudLink('wss://example.test/v1/controller/ws')
    socket.receive({ t: 'ready', boardName: 'Board' })
    const offered = board.requestUpload({ ext: 'pdf', size: 4, sha256: 'a'.repeat(64) })
    await vi.advanceTimersByTimeAsync(15_000)
    await expect(offered).resolves.toEqual({ kind: 'error', code: 'timeout' })
  })
})
