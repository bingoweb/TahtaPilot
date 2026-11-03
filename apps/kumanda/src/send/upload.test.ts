import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { BoardLink } from '../link/BoardLink.ts'
import { CloudLink } from '../link/CloudLink.ts'
import type { PreparedFile } from './prepare.ts'
import { uploadFile } from './upload.ts'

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
      .resolves.toEqual({ kind: 'uploaded', materialId: ticket.materialId })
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
      .resolves.toEqual({ kind: 'dedup', materialId: 'B'.repeat(22) })
    expect(FakeXHR.instances).toHaveLength(0)
  })

  it('dedup reports full progress', async () => {
    const progress = vi.fn()
    await expect(uploadFile(link({ kind: 'dedup', materialId: 'B'.repeat(22) }), prepared, progress))
      .resolves.toEqual({ kind: 'dedup', materialId: 'B'.repeat(22) })
    expect(progress).toHaveBeenCalledOnce()
    expect(progress).toHaveBeenCalledWith(100)
  })

  it.each([
    [0, 'failedNetwork'],
    [503, 'failedNetwork'],
    [410, 'failedType'],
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
