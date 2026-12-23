import { MATERIAL_ID_PATTERN, checkStateV2, newIntentId, parseEnvelope, type AckEnvelope, type BoardStateV2, type IntentEnvelope, type PhoneIntentV2 } from '@tahtapilot/protocol'
import { strings } from '@tahtapilot/theme'
import { deviceKey, publicKeyBase64, signChallenge } from './deviceKey.ts'
import { parseFrame } from './frames.ts'
import { checkedSnapshot, patchedState } from './statePatch.ts'
import type { BoardLink, FilmMeta, LinkStatus, ScreenFrame, UploadMeta, UploadOffer } from './BoardLink.ts'

type Subscription = {
  state: (state: BoardStateV2) => void
  status: (status: LinkStatus) => void
}

/** Model-2 snapshots are kept under a new key; the model-1 one is dropped. */
const STATE_KEY = 'tp.lastState2'
const OLD_STATE_KEY = 'tp.lastState'

/** A live server answers a ping within this time when the teacher is waiting. */
const ANSWER_MS = 4000
/** Nobody waits for the regular ping, and a file being sent can hold it up. */
const HEARTBEAT_ANSWER_MS = 15000
/** Connecting and signing in take no longer than this. */
const READY_MS = 10000

type PendingIntent = {
  env: IntentEnvelope
  createdAt: number
  resolve: (ack: AckEnvelope) => void
  reject: (error: Error) => void
  timeout: ReturnType<typeof setTimeout>
  settled: boolean
}

type PendingUpload = {
  frame: { t: 'upload' | 'film' }
  /** Whether the server has said anything since it was asked. */
  heard: boolean
  resolve: (offer: UploadOffer) => void
  timeout: ReturnType<typeof setTimeout>
}

type Obj = Record<string, unknown>
const isObj = (value: unknown): value is Obj =>
  typeof value === 'object' && value !== null && !Array.isArray(value)

function forget(key: string): void {
  try {
    localStorage.removeItem(key)
  } catch {
    // Storage can be blocked by the browser.
  }
}

function lastState(): BoardStateV2 | null {
  forget(OLD_STATE_KEY)
  try {
    const raw = localStorage.getItem(STATE_KEY)
    if (raw === null) return null
    const result = checkStateV2(JSON.parse(raw))
    if (result.ok) return result.value
  } catch {
    // Invalid storage is never used as a board snapshot.
  }
  forget(STATE_KEY)
  return null
}

export class CloudLink implements BoardLink {
  private socket: WebSocket | null = null
  private readonly subscriptions = new Set<Subscription>()
  private readonly pending = new Map<string, PendingIntent>()
  private pendingUpload: PendingUpload | null = null
  private state: BoardStateV2 | null = lastState()
  private readonly frameSubscriptions = new Set<(frame: ScreenFrame) => void>()
  private frame: ScreenFrame | null = null
  /** Highest frame sequence on this connection; a restarted board may count from 1 again. */
  private frameSeq = 0
  /** The frame before the newest: still on screen until the new one has loaded. */
  private shownFrame: ScreenFrame | null = null
  private status: LinkStatus = 'connecting'
  private online = false
  private ready = false
  private clockOffset = 0
  private currentBoardName: string | null = null
  private backoffAttempt = 0
  private reconnectTimer: ReturnType<typeof setTimeout> | undefined
  private heartbeat: ReturnType<typeof setInterval> | undefined
  /** Runs while something is due from the server; anything it says stops it. */
  private silence: ReturnType<typeof setTimeout> | undefined
  private silenceWithin = 0
  private standbyReason: 'replaced' | 'ended' | null = null
  private forgotten = false
  private replacedCallback: (() => void) | undefined
  private endedCallback: (() => void) | undefined
  private forgottenCallback: (() => void) | undefined

  constructor(private readonly url: string) {
    document.addEventListener('visibilitychange', () => {
      if (document.visibilityState === 'visible') this.wake()
    })
    for (const type of ['online', 'pageshow', 'focus']) {
      window.addEventListener(type, () => this.wake())
    }
    this.connect()
  }

  subscribe(onState: (state: BoardStateV2) => void, onStatus: (status: LinkStatus) => void): () => void {
    const subscription = { state: onState, status: onStatus }
    this.subscriptions.add(subscription)
    onStatus(this.status)
    if (this.state) onState(this.state)
    return () => { this.subscriptions.delete(subscription) }
  }

  subscribeFrames(onFrame: (frame: ScreenFrame) => void): () => void {
    this.frameSubscriptions.add(onFrame)
    if (this.frame) onFrame(this.frame)
    return () => { this.frameSubscriptions.delete(onFrame) }
  }

  clockOffsetMs(): number {
    return this.clockOffset
  }

  boardName(): string | null {
    return this.currentBoardName
  }

  onReplaced(cb: () => void): void {
    this.replacedCallback = cb
  }

  onEnded(cb: () => void): void {
    this.endedCallback = cb
  }

  onForgotten(cb: () => void): void {
    this.forgottenCallback = cb
  }

  reconnect(): void {
    if (this.forgotten) return
    this.backoffAttempt = 0
    this.connect()
  }

  send(type: PhoneIntentV2, args: Record<string, unknown> = {}): Promise<AckEnvelope> {
    const env: IntentEnvelope = {
      v: 1, kind: 'intent', id: newIntentId(), baseRev: this.state?.rev ?? 0, type, args,
    }
    return new Promise((resolve, reject) => {
      const entry: PendingIntent = {
        env, createdAt: Date.now(), resolve, reject, settled: false,
        timeout: setTimeout(() => {
          entry.settled = true
          this.pending.delete(env.id)
          reject(new Error(strings.connection.noAck))
        }, 10000),
      }
      this.pending.set(env.id, entry)
      if (this.ready) {
        this.sendFrame({ t: 'intent', env })
        this.probe()
      } else this.connect()
    })
  }

  requestUpload(meta: UploadMeta): Promise<UploadOffer> {
    return this.ask({ t: 'upload', ...meta })
  }

  requestFilm(meta: FilmMeta): Promise<UploadOffer> {
    return this.ask({ t: 'film', ...meta })
  }

  private ask(frame: { t: 'upload' | 'film' }): Promise<UploadOffer> {
    if (this.pendingUpload) return Promise.resolve({ kind: 'error', code: 'timeout' })
    return new Promise((resolve) => {
      const timeout = setTimeout(() => {
        this.pendingUpload = null
        // A server that is there and says nothing does not know films.
        const deaf = frame.t === 'film' && pending.heard
        resolve({ kind: 'error', code: deaf ? 'unsupported' : 'timeout' })
      }, 15_000)
      const pending: PendingUpload = { frame, heard: false, resolve, timeout }
      this.pendingUpload = pending
      if (this.ready) {
        this.sendFrame(frame)
        // The connection may have died unnoticed; a new one asks again.
        this.probe()
      } else this.connect()
    })
  }

  private changeStatus(status: LinkStatus): void {
    if (this.status === status) return
    this.status = status
    for (const subscription of this.subscriptions) subscription.status(status)
  }

  private changeState(state: BoardStateV2): void {
    this.state = state
    try {
      localStorage.setItem(STATE_KEY, JSON.stringify(state))
    } catch {
      // In-memory state remains available even if storage is disabled.
    }
    for (const subscription of this.subscriptions) subscription.state(state)
  }

  private sendFrame(frame: unknown): void {
    if (this.socket?.readyState !== WebSocket.OPEN) return
    this.socket.send(JSON.stringify(frame))
  }

  private wake(): void {
    // An ended lease (board button or "Denetimi bırak") waits for the next send.
    if (this.forgotten || this.standbyReason === 'ended') return
    const state = this.socket?.readyState
    if (state === WebSocket.OPEN || state === WebSocket.CONNECTING) {
      // It may have died while the phone slept or changed networks.
      if (this.ready) this.probe()
      return
    }
    this.backoffAttempt = 0
    this.connect()
  }

  /** Asks the server for a sign of life; a connection without one is replaced. */
  private probe(within = ANSWER_MS): void {
    // After a goodbye the server answers a ping by closing the connection, and
    // the reconnect would take the board back.
    for (const { env } of this.pending.values()) if (env.type === 'lease.end') return
    this.sendFrame({ t: 'ping' })
    if (this.silence === undefined || within < this.silenceWithin) this.expectWord(within)
  }

  private expectWord(within: number): void {
    this.stopWaiting()
    this.silenceWithin = within
    this.silence = setTimeout(() => {
      this.silence = undefined
      const socket = this.socket
      if (!socket) return
      const wasReady = this.ready
      this.closed(socket, 1006)
      socket.close()
      // The network is most likely back: no reason to wait before a first try.
      if (wasReady) this.connect()
    }, within)
  }

  private stopWaiting(): void {
    clearTimeout(this.silence)
    this.silence = undefined
  }

  private connect(): void {
    if (this.forgotten) return
    const state = this.socket?.readyState
    if (state === WebSocket.OPEN || state === WebSocket.CONNECTING) return
    if (this.reconnectTimer !== undefined) {
      clearTimeout(this.reconnectTimer)
      this.reconnectTimer = undefined
    }
    this.standbyReason = null
    this.ready = false
    this.online = false
    this.frameSeq = 0
    this.changeStatus('connecting')
    const socket = new WebSocket(this.url)
    socket.binaryType = 'arraybuffer'
    this.socket = socket
    socket.onmessage = (event) => this.receive(socket, event.data)
    socket.onclose = (event) => this.closed(socket, event.code)
    this.expectWord(READY_MS)
  }

  private receive(socket: WebSocket, data: unknown): void {
    if (this.socket !== socket) return
    if (this.ready) {
      this.stopWaiting()
      if (this.pendingUpload) this.pendingUpload.heard = true
    }
    if (data instanceof ArrayBuffer) {
      this.receiveFrame(data)
      return
    }
    if (typeof data !== 'string') return
    let frame: unknown
    try {
      frame = JSON.parse(data)
    } catch {
      return
    }
    if (!isObj(frame) || typeof frame.t !== 'string') return
    if (frame.t === 'challenge' && typeof frame.nonce === 'string' && typeof frame.serverTime === 'number') {
      this.clockOffset = frame.serverTime - Date.now()
      void this.auth(socket, frame.nonce)
      return
    }
    if (frame.t === 'ready') {
      this.currentBoardName = typeof frame.boardName === 'string' && frame.boardName !== '' ? frame.boardName : null
      this.ready = true
      this.stopWaiting()
      this.backoffAttempt = 0
      this.changeStatus(this.online ? 'board-online' : 'board-waiting')
      this.sendFrame({ t: 'sync' })
      this.resendPending()
      if (this.pendingUpload) {
        this.pendingUpload.heard = false
        this.sendFrame(this.pendingUpload.frame)
      }
      if (this.heartbeat !== undefined) clearInterval(this.heartbeat)
      this.heartbeat = setInterval(() => this.probe(HEARTBEAT_ANSWER_MS), 25000)
      return
    }
    if (frame.t === 'board' && typeof frame.online === 'boolean') {
      this.online = frame.online
      if (this.ready) this.changeStatus(this.online ? 'board-online' : 'board-waiting')
      return
    }
    if (frame.t === 'replaced' || frame.t === 'ended') {
      this.standby(socket, frame.t)
      return
    }
    if (frame.t === 'upload-ticket' || frame.t === 'upload-dedup' || frame.t === 'upload-error') {
      const pending = this.pendingUpload
      if (!pending) return
      let result: UploadOffer | null = null
      if (frame.t === 'upload-error' && typeof frame.code === 'string') {
        result = { kind: 'error', code: frame.code }
      } else if (typeof frame.materialId === 'string' && MATERIAL_ID_PATTERN.test(frame.materialId)) {
        if (frame.t === 'upload-dedup') {
          result = { kind: 'dedup', materialId: frame.materialId }
        } else if (frame.t === 'upload-ticket' && typeof frame.url === 'string' &&
          /^\/v1\/transfer\/[A-Za-z0-9_-]+$/.test(frame.url)) {
          result = { kind: 'ticket', url: frame.url, materialId: frame.materialId }
        }
      }
      if (result) {
        clearTimeout(pending.timeout)
        this.pendingUpload = null
        pending.resolve(result)
      }
      return
    }
    if (frame.t !== 'out') return
    const result = parseEnvelope(frame.env)
    if (!result.ok) return
    if (result.env.kind === 'ack') {
      const pending = this.pending.get(result.env.id)
      if (!pending) return
      clearTimeout(pending.timeout)
      this.pending.delete(result.env.id)
      if (!pending.settled) pending.resolve(result.env)
      // The teacher let the board go: stay away until the phone is used again,
      // or the server's lease check would close and the reconnect take it back.
      if (pending.env.type === 'lease.end' && result.env.ok) this.standby(socket, 'ended')
      return
    }
    if (result.env.kind !== 'state') return
    const env = result.env
    if ('snapshot' in env) {
      const snapshot = checkedSnapshot(env.snapshot, env.rev)
      if (snapshot) this.changeState(snapshot)
      return
    }
    if (!this.state || env.rev !== this.state.rev + 1) {
      this.sendFrame({ t: 'sync' })
      return
    }
    const patched = patchedState(this.state, env.patch, env.rev)
    if (patched) this.changeState(patched)
    else this.sendFrame({ t: 'sync' })
  }

  /** Keeps only the newest frame; an older or broken one is dropped. */
  private receiveFrame(data: ArrayBuffer): void {
    const parsed = parseFrame(data)
    if (!parsed || parsed.seq <= this.frameSeq) return
    this.frameSeq = parsed.seq
    const url = URL.createObjectURL(new Blob([parsed.jpeg], { type: 'image/jpeg' }))
    if (this.shownFrame) URL.revokeObjectURL(this.shownFrame.url)
    this.shownFrame = this.frame
    this.frame = { seq: parsed.seq, url, at: Date.now() }
    for (const subscription of this.frameSubscriptions) subscription(this.frame)
  }

  private async auth(socket: WebSocket, nonce: string): Promise<void> {
    try {
      const keys = await deviceKey()
      const devicePublicKey = await publicKeyBase64(keys)
      const signature = await signChallenge(keys, nonce)
      if (this.socket === socket && socket.readyState === WebSocket.OPEN) {
        this.sendFrame({ t: 'auth', devicePublicKey, signature })
      }
    } catch {
      if (socket.readyState === WebSocket.OPEN) socket.close()
    }
  }

  private resendPending(): void {
    const now = Date.now()
    for (const [id, entry] of this.pending) {
      if (now - entry.createdAt > 30000) {
        clearTimeout(entry.timeout)
        this.pending.delete(id)
        if (!entry.settled) entry.reject(new Error(strings.connection.noAck))
      } else {
        // The server lets a wish go once the phone has given up on it.
        this.sendFrame({ t: 'intent', env: entry.env, waited: Math.ceil((now - entry.createdAt) / 1000) })
      }
    }
  }

  private standby(socket: WebSocket, reason: 'replaced' | 'ended'): void {
    if (this.standbyReason === reason) return
    this.standbyReason = reason
    this.ready = false
    this.changeStatus('standby')
    if (reason === 'replaced') this.replacedCallback?.()
    else this.endedCallback?.()
    if (socket.readyState === WebSocket.OPEN) socket.close()
  }

  private closed(socket: WebSocket, code: number): void {
    if (this.socket !== socket) return
    this.socket = null
    this.ready = false
    this.stopWaiting()
    if (this.heartbeat !== undefined) {
      clearInterval(this.heartbeat)
      this.heartbeat = undefined
    }
    if (code === 4401) {
      this.forgotten = true
      this.changeStatus('offline')
      this.forgottenCallback?.()
      return
    }
    if (code === 4409) {
      this.standby(socket, 'replaced')
      return
    }
    if (code === 4410) {
      this.standby(socket, 'ended')
      return
    }
    if (this.standbyReason) {
      this.changeStatus('standby')
      return
    }
    this.changeStatus('offline')
    const seconds = Math.min(2 ** this.backoffAttempt, 10)
    this.backoffAttempt++
    const delay = seconds * (0.8 + Math.random() * 0.4) * 1000
    this.reconnectTimer = setTimeout(() => this.connect(), delay)
  }
}
