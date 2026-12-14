import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { BoardState } from '@tahtapilot/protocol'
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
  send(value: string) {
    this.sent.push(JSON.parse(value))
  }
  close(code = 1006) {
    this.readyState = FakeSocket.CLOSED
    this.onclose?.({ code } as CloseEvent)
  }
}

const state: BoardState = {
  rev: 4,
  scene: { kind: 'idle' },
  overlays: { timer: null },
  controller: null,
  approval: null,
  incoming: null,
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
    const ack = link.send('attention.show', {})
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
    const observed: BoardState[] = []
    link.subscribe((value) => observed.push(value), () => {})
    const socket = await makeReady()
    socket.receive({ t: 'out', env: { v: 1, kind: 'state', rev: 4, snapshot: state } })
    expect(observed.at(-1)).toEqual(state)
    socket.receive({ t: 'out', env: { v: 1, kind: 'state', rev: 5,
      patch: [{ op: 'replace', path: '/scene', value: { kind: 'attention', message: 'Hello' } }] } })
    expect(observed.at(-1)?.rev).toBe(5)
    expect(observed.at(-1)?.scene.kind).toBe('attention')
    socket.receive({ t: 'out', env: { v: 1, kind: 'state', rev: 7, patch: [] } })
    expect(observed.at(-1)?.rev).toBe(5)
    expect(findFrame(socket, 'sync')).toBeDefined()
  })

  it('accepts a content snapshot with file progress', async () => {
    const link = new CloudLink('wss://example.test/ws')
    const observed: BoardState[] = []
    link.subscribe((value) => observed.push(value), () => {})
    const socket = await makeReady()
    const content = { ...state, scene: { kind: 'content', materialId: 'AAAAAAAAAAAAAAAAAAAAAA', media: 'image', page: 1, pageCount: 0, zoom: 1, playing: false }, incoming: { materialId: 'BBBBBBBBBBBBBBBBBBBBBB', status: 'downloading' } }
    socket.receive({ t: 'out', env: { v: 1, kind: 'state', rev: 4, snapshot: content } })
    expect(observed.at(-1)).toEqual(content)
  })

  it('accepts optional screen overlays and rejects unknown or malformed overlays', async () => {
    const link = new CloudLink('wss://example.test/ws')
    const observed: BoardState[] = []
    link.subscribe((value) => observed.push(value), () => {})
    const socket = await makeReady()
    let rev = 4
    for (const screen of [null, { mode: 'blank' }, { mode: 'freeze', scene: { kind: 'attention', message: 'First' } }]) {
      const snapshot = { ...state, rev: rev++, overlays: { ...state.overlays, screen } }
      socket.receive({ t: 'out', env: { v: 1, kind: 'state', rev: snapshot.rev, snapshot } })
      expect(observed.at(-1)).toEqual(snapshot)
    }
    const last = observed.at(-1)
    for (const overlays of [
      { ...state.overlays, unknown: null },
      { ...state.overlays, screen: { mode: 'blank', extra: true } },
      { ...state.overlays, screen: { mode: 'freeze', scene: { kind: 'idle', extra: true } } },
    ]) {
      const snapshot = { ...state, rev: rev++, overlays }
      socket.receive({ t: 'out', env: { v: 1, kind: 'state', rev: snapshot.rev, snapshot } })
      expect(observed.at(-1)).toEqual(last)
    }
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
    const ack = link.send('attention.show')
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
    storage.set('tp.lastState', JSON.stringify(state))
    const link = new CloudLink('wss://example.test/ws')
    const observed: BoardState[] = []
    link.subscribe((value) => observed.push(value), () => {})
    expect(observed).toEqual([state])
    const socket = await makeReady()
    expect(findFrame(socket, 'sync')).toBeDefined()
    socket.receive({ t: 'out', env: { v: 1, kind: 'state', rev: 5, snapshot: { ...state, rev: 5 } } })
    expect(JSON.parse(storage.get('tp.lastState') ?? '{}')).toMatchObject({ rev: 5 })
    storage.set('tp.lastState', JSON.stringify({ ...state, scene: { kind: 'not-a-scene' } }))
    const invalid = new CloudLink('wss://example.test/ws')
    const observedInvalid: BoardState[] = []
    invalid.subscribe((value) => observedInvalid.push(value), () => {})
    expect(observedInvalid).toEqual([])
    expect(storage.has('tp.lastState')).toBe(false)
  })

  it('drops pending intents older than 30 s', async () => {
    const link = new CloudLink('wss://example.test/ws')
    const first = await makeReady()
    const result = link.send('attention.show')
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
    const result = link.send('attention.show')
    const rejected = expect(result).rejects.toThrow(strings.connection.noAck)
    await vi.advanceTimersByTimeAsync(10000)
    await rejected
    const socket = await makeReady()
    expect(findFrame(socket, 'intent')).toBeUndefined()
  })

  it('rejects with noAck after 10 s but keeps the intent pending', async () => {
    const link = new CloudLink('wss://example.test/ws')
    const first = await makeReady()
    const result = link.send('attention.show')
    expect(findFrame(first, 'intent')).toBeDefined()
    void result.catch(() => {})
    await vi.advanceTimersByTimeAsync(10000)
    await expect(result).rejects.toThrow(strings.connection.noAck)
    first.close()
    await vi.advanceTimersByTimeAsync(1000)
    const second = await makeReady()
    expect(findFrame(second, 'intent')).toBeUndefined()
  })

  it('queues an intent before ready and pings every 25 s afterward', async () => {
    const link = new CloudLink('wss://example.test/ws')
    const send = link.send('attention.show')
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
