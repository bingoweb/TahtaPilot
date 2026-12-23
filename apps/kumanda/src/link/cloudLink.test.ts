import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { BoardStateV2 } from '@tahtapilot/protocol'
import { strings } from '@tahtapilot/theme'
import { CloudLink } from './CloudLink.ts'

vi.mock('./deviceKey.ts', () => ({
  deviceKey: vi.fn(async () => ({})),
  publicKeyBase64: vi.fn(async () => 'public-key'),
  signChallenge: vi.fn(async () => 'signed-nonce'),
}))

class FakeSocket {
  static instances: FakeSocket[] = []
  static readonly CONNECTING = 0
  static readonly OPEN = 1
  static readonly CLOSED = 3
  readonly url: string
  readyState = FakeSocket.CONNECTING
  sent: unknown[] = []
  onopen: ((event: Event) => void) | null = null
  onmessage: ((event: MessageEvent) => void) | null = null
  onclose: ((event: CloseEvent) => void) | null = null
  onerror: ((event: Event) => void) | null = null

  constructor(url: string) {
    this.url = url
    FakeSocket.instances.push(this)
  }
  open() {
    this.readyState = FakeSocket.OPEN
    this.onopen?.(new Event('open'))
  }
  receive(value: unknown) {
    this.onmessage?.({ data: JSON.stringify(value) } as MessageEvent)
  }
  receiveBinary(data: ArrayBuffer) {
    this.onmessage?.({ data } as MessageEvent)
  }
  send(value: string) {
    this.sent.push(JSON.parse(value))
  }
  close(code = 1006) {
    this.readyState = FakeSocket.CLOSED
    this.onclose?.({ code } as CloseEvent)
  }
}

const state: BoardStateV2 = {
  model: 2,
  rev: 4,
  controller: null,
  incoming: null,
  open: null,
  focus: null,
  windows: [],
  media: null,
  audio: null,
  screen: null,
  power: { canPowerOff: true, canReboot: true, pending: null },
}

/** 8-byte big-endian sequence, then a JPEG's first bytes (ADR 0020 §7). */
function frame(seq: number, body = [0xff, 0xd8, 0xff, 0xe0, 1, 2]): ArrayBuffer {
  const data = new ArrayBuffer(8 + body.length)
  new DataView(data).setBigUint64(0, BigInt(seq))
  new Uint8Array(data, 8).set(body)
  return data
}

const flush = async () => {
  for (let i = 0; i < 8; i++) await Promise.resolve()
}

function currentSocket(): FakeSocket {
  const socket = FakeSocket.instances.at(-1)
  if (!socket) throw Error('socket missing')
  return socket
}

async function makeReady(socket: FakeSocket = currentSocket()) {
  socket.open()
  socket.receive({ t: 'challenge', nonce: 'challenge-nonce', serverTime: Date.now() + 1000 })
  await flush()
  socket.receive({ t: 'ready', boardName: 'Board', deviceName: 'Phone' })
  await flush()
  return socket
}

function findFrame(socket: FakeSocket, type: string): Record<string, unknown> | undefined {
  return socket.sent.find((f): f is Record<string, unknown> =>
    typeof f === 'object' && f !== null && (f as Record<string, unknown>).t === type)
}

describe('CloudLink', () => {
  const storage = new Map<string, string>()
  let win: EventTarget
  let doc: EventTarget

  beforeEach(() => {
    vi.useFakeTimers()
    vi.setSystemTime(new Date('2026-10-30T11:00:00Z'))
    vi.spyOn(Math, 'random').mockReturnValue(0.5)
    FakeSocket.instances = []
    storage.clear()
    win = new EventTarget()
    doc = new EventTarget()
    Object.defineProperty(doc, 'visibilityState', { value: 'visible' })
    vi.stubGlobal('WebSocket', FakeSocket)
    vi.stubGlobal('window', win)
    vi.stubGlobal('document', doc)
    vi.stubGlobal('localStorage', {
      getItem: (key: string) => storage.get(key) ?? null,
      setItem: (key: string, value: string) => { storage.set(key, value) },
      removeItem: (key: string) => { storage.delete(key) },
    })
  })

  afterEach(() => {
    vi.clearAllTimers()
    vi.useRealTimers()
    vi.restoreAllMocks()
    vi.unstubAllGlobals()
  })

  it('auth sends key and signature', async () => {
    const link = new CloudLink('wss://example.test/v1/controller/ws')
    const socket = await makeReady()
    expect(socket.url).toBe('wss://example.test/v1/controller/ws')
    expect(findFrame(socket, 'auth')).toEqual({
      t: 'auth', devicePublicKey: 'public-key', signature: 'signed-nonce',
    })
    expect(link.clockOffsetMs()).toBe(1000)
    expect(link.boardName()).toBe('Board')
  })

  it('resends unacked intents with the same id after reconnect', async () => {
    const link = new CloudLink('wss://example.test/ws')
    const socket = await makeReady()
    const ack = link.send('screen.lock', {})
    const first = findFrame(socket, 'intent')
    expect(first).toBeTruthy()
    socket.close()
    await vi.advanceTimersByTimeAsync(1000)
    const next = await makeReady()
    expect((findFrame(next, 'intent')?.env as { id: string }).id).toBe(
      (first?.env as { id: string }).id,
    )
    next.receive({ t: 'out', env: {
      v: 1, kind: 'ack', id: (first?.env as { id: string }).id, ok: true, rev: 5,
    } })
    await expect(ack).resolves.toMatchObject({ ok: true, rev: 5 })
  })

  it('applies consecutive patches and asks for sync on a gap', async () => {
    const link = new CloudLink('wss://example.test/ws')
    const observed: BoardStateV2[] = []
    link.subscribe((value) => observed.push(value), () => {})
    const socket = await makeReady()
    socket.receive({ t: 'out', env: { v: 1, kind: 'state', rev: 4, snapshot: state } })
    expect(observed.at(-1)).toEqual(state)
    socket.receive({ t: 'out', env: { v: 1, kind: 'state', rev: 5,
      patch: [{ op: 'replace', path: '/audio', value: { volume: 40, muted: false } }] } })
    expect(observed.at(-1)?.rev).toBe(5)
    expect(observed.at(-1)?.audio).toEqual({ volume: 40, muted: false })
    // A patched state that breaks model 2 is never shown; the phone asks again.
    socket.sent = []
    socket.receive({ t: 'out', env: { v: 1, kind: 'state', rev: 6,
      patch: [{ op: 'replace', path: '/audio', value: { volume: 400, muted: false } }] } })
    expect(observed.at(-1)?.rev).toBe(5)
    expect(findFrame(socket, 'sync')).toBeDefined()
    socket.sent = []
    socket.receive({ t: 'out', env: { v: 1, kind: 'state', rev: 6,
      patch: [{ op: 'add', path: '/__proto__/polluted', value: true }] } })
    expect(({} as Record<string, unknown>).polluted).toBeUndefined()
    expect(findFrame(socket, 'sync')).toBeDefined()
    socket.sent = []
    socket.receive({ t: 'out', env: { v: 1, kind: 'state', rev: 7, patch: [] } })
    expect(observed.at(-1)?.rev).toBe(5)
    expect(findFrame(socket, 'sync')).toBeDefined()
  })

  it('accepts a full model-2 snapshot and rejects model 1 or a mismatched rev', async () => {
    const link = new CloudLink('wss://example.test/ws')
    const observed: BoardStateV2[] = []
    link.subscribe((value) => observed.push(value), () => {})
    const socket = await makeReady()
    const busy: BoardStateV2 = {
      ...state,
      incoming: { materialId: 'B'.repeat(22), status: 'downloading' },
      open: { materialId: 'A'.repeat(22), kind: 'slides' },
      focus: { window: '3a00004', kind: 'slides', fullscreen: true },
      windows: [{ id: '3a00004', kind: 'slides', app: 'DesktopEditors', minimized: false }],
      media: { status: 'paused', positionMs: 1000, lengthMs: 9000 },
      audio: { volume: 120, muted: true },
      screen: { seq: 7, at: 1, live: true },
      power: { canPowerOff: true, canReboot: false, pending: { action: 'off', at: 2 } },
    }
    socket.receive({ t: 'out', env: { v: 1, kind: 'state', rev: 4, snapshot: busy } })
    expect(observed.at(-1)).toEqual(busy)
    const old = { rev: 5, scene: { kind: 'idle' }, overlays: { timer: null }, controller: null, approval: null, incoming: null }
    socket.receive({ t: 'out', env: { v: 1, kind: 'state', rev: 5, snapshot: old } })
    socket.receive({ t: 'out', env: { v: 1, kind: 'state', rev: 6, snapshot: { ...state, rev: 7 } } })
    socket.receive({ t: 'out', env: { v: 1, kind: 'state', rev: 6, snapshot: { ...state, rev: 6, title: 'x' } } })
    expect(observed.at(-1)).toEqual(busy)
  })

  it('passes on the newest screen frame and drops older or broken ones', async () => {
    const link = new CloudLink('wss://example.test/ws')
    const urls: string[] = []
    let made = 0
    const revoked: string[] = []
    vi.stubGlobal('URL', { createObjectURL: () => `blob:${++made}`, revokeObjectURL: (url: string) => revoked.push(url) })
    const seen: number[] = []
    link.subscribeFrames((f) => {
      seen.push(f.seq)
      urls.push(f.url)
    })
    const socket = await makeReady()
    socket.receiveBinary(frame(3))
    socket.receiveBinary(frame(2))
    socket.receiveBinary(frame(4, [0x89, 0x50, 0x4e, 0x47]))
    socket.receiveBinary(frame(0))
    socket.receiveBinary(new ArrayBuffer(6))
    socket.receiveBinary(frame(5))
    socket.receiveBinary(frame(6))
    expect(seen).toEqual([3, 5, 6])
    // The frame on screen stays valid until the next one replaces it.
    expect(revoked).toEqual(['blob:1'])
    const late: number[] = []
    link.subscribeFrames((f) => late.push(f.seq))
    expect(late).toEqual([6])
  })

  it('stays released after lease.end until the phone is used again', async () => {
    const link = new CloudLink('wss://example.test/ws')
    const ended = vi.fn()
    link.onEnded(ended)
    const socket = await makeReady()
    const ack = link.send('lease.end')
    const intent = findFrame(socket, 'intent')?.env as { id: string }
    socket.receive({ t: 'out', env: { v: 1, kind: 'ack', id: intent.id, ok: true, rev: 5 } })
    await expect(ack).resolves.toMatchObject({ ok: true })
    expect(ended).toHaveBeenCalledTimes(1)
    socket.close(1000)
    await vi.advanceTimersByTimeAsync(30000)
    win.dispatchEvent(new Event('focus'))
    doc.dispatchEvent(new Event('visibilitychange'))
    expect(FakeSocket.instances).toHaveLength(1)
    void link.send('screen.lock').catch(() => {})
    expect(FakeSocket.instances).toHaveLength(2)
  })

  it('accepts frames from the start again on a new connection', async () => {
    const link = new CloudLink('wss://example.test/ws')
    vi.stubGlobal('URL', { createObjectURL: () => 'blob:x', revokeObjectURL: () => {} })
    const seen: number[] = []
    link.subscribeFrames((f) => seen.push(f.seq))
    const first = await makeReady()
    first.receiveBinary(frame(40))
    first.close()
    await vi.advanceTimersByTimeAsync(1000)
    const second = await makeReady()
    second.receiveBinary(frame(1))
    expect(seen).toEqual([40, 1])
  })

  it('maps board online/offline to link status', async () => {
    const link = new CloudLink('wss://example.test/ws')
    const seen: string[] = []
    link.subscribe(() => {}, (value) => seen.push(value))
    const socket = await makeReady()
    socket.receive({ t: 'board', online: true })
    socket.receive({ t: 'board', online: false })
    expect(seen).toContain('connecting')
    expect(seen).toContain('board-online')
    expect(seen.at(-1)).toBe('board-waiting')
  })

  it('waits in standby after replaced and reconnects on the next wake trigger', async () => {
    const link = new CloudLink('wss://example.test/ws')
    const seen: string[] = []
    const replaced = vi.fn()
    link.onReplaced(replaced)
    link.subscribe(() => {}, (value) => seen.push(value))
    const socket = await makeReady()
    socket.receive({ t: 'replaced' })
    socket.close(4409)
    await vi.advanceTimersByTimeAsync(20000)
    expect(seen.at(-1)).toBe('standby')
    expect(replaced).toHaveBeenCalledTimes(1)
    expect(FakeSocket.instances).toHaveLength(1)
    win.dispatchEvent(new Event('focus'))
    expect(FakeSocket.instances).toHaveLength(2)
  })

  it('waits in standby after 4410 and reconnects on the next send', async () => {
    const link = new CloudLink('wss://example.test/ws')
    const ended = vi.fn()
    link.onEnded(ended)
    const first = await makeReady()
    first.close(4410)
    await vi.advanceTimersByTimeAsync(20000)
    expect(ended).toHaveBeenCalledTimes(1)
    expect(FakeSocket.instances).toHaveLength(1)
    const ack = link.send('screen.lock')
    expect(FakeSocket.instances).toHaveLength(2)
    const next = await makeReady()
    const intent = findFrame(next, 'intent')?.env as { id: string }
    expect(intent.id).toBeTruthy()
    next.receive({ t: 'out', env: { v: 1, kind: 'ack', id: intent.id, ok: true, rev: 5 } })
    await expect(ack).resolves.toMatchObject({ ok: true })
  })

  it('reconnects at once on visibilitychange visible and online', async () => {
    new CloudLink('wss://example.test/ws')
    const first = await makeReady()
    first.close()
    doc.dispatchEvent(new Event('visibilitychange'))
    expect(FakeSocket.instances).toHaveLength(2)
    const second = await makeReady()
    second.close()
    win.dispatchEvent(new Event('online'))
    expect(FakeSocket.instances).toHaveLength(3)
    await makeReady()
    expect(FakeSocket.instances).toHaveLength(3)
  })

  it('replaces a connection that died in silence and sends the intent again', async () => {
    const link = new CloudLink('wss://example.test/ws')
    const dead = await makeReady()
    const ack = link.send('desktop.show')
    const { id } = findFrame(dead, 'intent')?.env as { id: string }
    expect(findFrame(dead, 'ping')).toBeDefined()
    await vi.advanceTimersByTimeAsync(4000)
    expect(dead.readyState).toBe(FakeSocket.CLOSED)
    expect(FakeSocket.instances).toHaveLength(2)
    const next = await makeReady()
    expect((findFrame(next, 'intent')?.env as { id: string }).id).toBe(id)
    expect(findFrame(next, 'intent')?.waited).toBe(4)
    next.receive({ t: 'out', env: { v: 1, kind: 'ack', id, ok: true, rev: 5 } })
    await expect(ack).resolves.toMatchObject({ ok: true })
  })

  it('says nothing more after a goodbye, or the server would close and the phone come back', async () => {
    const link = new CloudLink('wss://example.test/ws')
    const socket = await makeReady()
    void link.send('lease.end').catch(() => {})
    win.dispatchEvent(new Event('focus'))
    await vi.advanceTimersByTimeAsync(9000)
    expect(findFrame(socket, 'ping')).toBeUndefined()
    expect(FakeSocket.instances).toHaveLength(1)
  })

  it('gives the regular ping more time than a waiting teacher', async () => {
    const link = new CloudLink('wss://example.test/ws')
    await makeReady()
    await vi.advanceTimersByTimeAsync(25000 + 5000)
    expect(FakeSocket.instances).toHaveLength(1)
    void link.send('desktop.show').catch(() => {})
    await vi.advanceTimersByTimeAsync(4000)
    expect(FakeSocket.instances).toHaveLength(2)
  })

  it('asks for a sign of life when the phone wakes, and keeps a live connection', async () => {
    new CloudLink('wss://example.test/ws')
    const first = await makeReady()
    doc.dispatchEvent(new Event('visibilitychange'))
    await vi.advanceTimersByTimeAsync(2000)
    // A second event does not give a dead connection more time.
    win.dispatchEvent(new Event('focus'))
    first.receive({ t: 'pong' })
    await vi.advanceTimersByTimeAsync(20000)
    expect(FakeSocket.instances).toHaveLength(1)
    win.dispatchEvent(new Event('online'))
    await vi.advanceTimersByTimeAsync(2000)
    win.dispatchEvent(new Event('focus'))
    await vi.advanceTimersByTimeAsync(2000)
    expect(FakeSocket.instances).toHaveLength(2)
  })

  it('gives up on a connection that never becomes ready, and waits before the next', async () => {
    new CloudLink('wss://example.test/ws')
    await vi.advanceTimersByTimeAsync(10000)
    expect(currentSocket().readyState).toBe(FakeSocket.CLOSED)
    expect(FakeSocket.instances).toHaveLength(1)
    await vi.advanceTimersByTimeAsync(1000)
    expect(FakeSocket.instances).toHaveLength(2)
  })

  it('calls onForgotten on 4401 and never reconnects', async () => {
    const link = new CloudLink('wss://example.test/ws')
    const forgotten = vi.fn()
    link.onForgotten(forgotten)
    const first = await makeReady()
    first.close(4401)
    await vi.advanceTimersByTimeAsync(90000)
    win.dispatchEvent(new Event('focus'))
    win.dispatchEvent(new Event('online'))
    doc.dispatchEvent(new Event('visibilitychange'))
    expect(forgotten).toHaveBeenCalledTimes(1)
    expect(FakeSocket.instances).toHaveLength(1)
  })

  it('starts with the last known state from localStorage and drops an invalid one', async () => {
    storage.set('tp.lastState', JSON.stringify({ rev: 1, scene: { kind: 'idle' } }))
    storage.set('tp.lastState2', JSON.stringify(state))
    const link = new CloudLink('wss://example.test/ws')
    const observed: BoardStateV2[] = []
    link.subscribe((value) => observed.push(value), () => {})
    expect(observed).toEqual([state])
    const socket = await makeReady()
    expect(findFrame(socket, 'sync')).toBeDefined()
    socket.receive({ t: 'out', env: { v: 1, kind: 'state', rev: 5, snapshot: { ...state, rev: 5 } } })
    expect(storage.has('tp.lastState')).toBe(false)
    expect(JSON.parse(storage.get('tp.lastState2') ?? '{}')).toMatchObject({ rev: 5 })
    storage.set('tp.lastState2', JSON.stringify({ ...state, model: 1 }))
    const invalid = new CloudLink('wss://example.test/ws')
    const observedInvalid: BoardStateV2[] = []
    invalid.subscribe((value) => observedInvalid.push(value), () => {})
    expect(observedInvalid).toEqual([])
    expect(storage.has('tp.lastState2')).toBe(false)
  })

  it('drops pending intents older than 30 s', async () => {
    const link = new CloudLink('wss://example.test/ws')
    const first = await makeReady()
    const result = link.send('screen.lock')
    void result.catch(() => {})
    expect(findFrame(first, 'intent')).toBeDefined()
    first.close(4409)
    await vi.advanceTimersByTimeAsync(31000)
    win.dispatchEvent(new Event('focus'))
    const second = await makeReady()
    expect(findFrame(second, 'intent')).toBeUndefined()
    await expect(result).rejects.toThrow(strings.connection.noAck)
  })

  it('an intent rejected after 10 s is not sent again after reconnect', async () => {
    const link = new CloudLink('wss://example.test/ws')
    const result = link.send('screen.lock')
    const rejected = expect(result).rejects.toThrow(strings.connection.noAck)
    await vi.advanceTimersByTimeAsync(10000)
    await rejected
    const socket = await makeReady()
    expect(findFrame(socket, 'intent')).toBeUndefined()
  })

  it('rejects with noAck after 10 s but keeps the intent pending', async () => {
    const link = new CloudLink('wss://example.test/ws')
    const first = await makeReady()
    const result = link.send('screen.lock')
    expect(findFrame(first, 'intent')).toBeDefined()
    void result.catch(() => {})
    await vi.advanceTimersByTimeAsync(10000)
    await expect(result).rejects.toThrow(strings.connection.noAck)
    first.close()
    await vi.advanceTimersByTimeAsync(1000)
    const second = await makeReady()
    expect(findFrame(second, 'intent')).toBeUndefined()
  })

  it('takes only a server that is there for one that does not know films', async () => {
    const film = { size: 9, durationMs: 9 }
    const link = new CloudLink('wss://example.test/ws')
    const old = await makeReady()
    const first = link.requestFilm(film)
    expect(findFrame(old, 'film')).toMatchObject(film)
    old.receive({ t: 'pong' })
    await vi.advanceTimersByTimeAsync(15000)
    await expect(first).resolves.toEqual({ kind: 'error', code: 'unsupported' })
    // A connection that died unnoticed says nothing at all.
    const second = link.requestFilm(film)
    await vi.advanceTimersByTimeAsync(15000)
    await expect(second).resolves.toEqual({ kind: 'error', code: 'timeout' })
  })

  it('queues an intent before ready and pings every 25 s afterward', async () => {
    const link = new CloudLink('wss://example.test/ws')
    const send = link.send('screen.lock')
    void send.catch(() => {})
    const socket = await makeReady()
    const intent = findFrame(socket, 'intent')?.env as { id: string }
    expect(intent.id).toBeTruthy()
    await vi.advanceTimersByTimeAsync(25000)
    expect(findFrame(socket, 'ping')).toBeDefined()
    socket.receive({ t: 'out', env: { v: 1, kind: 'ack', id: intent.id, ok: true, rev: 5 } })
    await expect(send).rejects.toThrow(strings.connection.noAck)
  })
})
