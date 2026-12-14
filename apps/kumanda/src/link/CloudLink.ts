import { applyPatch } from '@tahtapilot/core'
import { LIMITS, MATERIAL_ID_PATTERN, MEDIA, PAIRING_ID_PATTERN, ZOOM_LEVELS, newIntentId, parseEnvelope, type AckEnvelope, type BoardState, type IntentEnvelope, type IntentType } from '@tahtapilot/protocol'
import { strings } from '@tahtapilot/theme'
import { deviceKey, publicKeyBase64, signChallenge } from './deviceKey.ts'
import type { BoardLink, LinkStatus, UploadMeta, UploadOffer } from './BoardLink.ts'

type Subscription = {
  state: (state: BoardState) => void
  status: (status: LinkStatus) => void
}

type PendingIntent = {
  env: IntentEnvelope
  createdAt: number
  resolve: (ack: AckEnvelope) => void
  reject: (error: Error) => void
  timeout: ReturnType<typeof setTimeout>
  settled: boolean
}

type PendingUpload = {
  meta: UploadMeta
  resolve: (offer: UploadOffer) => void
  timeout: ReturnType<typeof setTimeout>
}

type Obj = Record<string, unknown>
const isObj = (value: unknown): value is Obj =>
  typeof value === 'object' && value !== null && !Array.isArray(value)
const isInt = (value: unknown, min: number, max = Number.MAX_SAFE_INTEGER): value is number =>
  Number.isSafeInteger(value) && (value as number) >= min && (value as number) <= max
const onlyKeys = (value: Obj, keys: string[]) => Object.keys(value).every((key) => keys.includes(key))

// Keep the same strict snapshot validation as the stage IPC receiver.
function parseBoardState(raw: unknown): BoardState | null {
  if (!isObj(raw) || !onlyKeys(raw, ['rev', 'scene', 'overlays', 'controller', 'approval', 'incoming']) ||
    !('incoming' in raw) || !isInt(raw.rev, 0)) return null
  if (!validScene(raw.scene)) return null
  const overlays = raw.overlays
  if (!isObj(overlays) || !onlyKeys(overlays, ['timer', 'screen'])) return null
  const screen = overlays.screen
  if (screen !== undefined && screen !== null) {
    if (!isObj(screen)) return null
    if (screen.mode === 'blank') {
      if (!onlyKeys(screen, ['mode'])) return null
    } else if (screen.mode === 'freeze') {
      if (!onlyKeys(screen, ['mode', 'scene']) || !validScene(screen.scene)) return null
    } else return null
  }
  const timer = overlays.timer
  if (timer !== null) {
    if (!isObj(timer) || !isInt(timer.durationMs, LIMITS.timerMinMs, LIMITS.timerMaxMs)) return null
    if (timer.status === 'running') {
      if (!onlyKeys(timer, ['status', 'durationMs', 'endsAt']) || !isInt(timer.endsAt, 0)) return null
    } else if (timer.status === 'paused') {
      if (!onlyKeys(timer, ['status', 'durationMs', 'remainingMs']) || !isInt(timer.remainingMs, 0)) return null
    } else if (timer.status === 'done') {
      if (!onlyKeys(timer, ['status', 'durationMs'])) return null
    } else return null
  }
  const controller = raw.controller
  if (controller !== null) {
    if (!isObj(controller) || !onlyKeys(controller, ['name', 'since']) ||
      typeof controller.name !== 'string' || controller.name.length < 1 ||
      controller.name.length > LIMITS.controllerNameMax ||
      typeof controller.since !== 'string' || Number.isNaN(Date.parse(controller.since))) return null
  }
  const approval = raw.approval
  if (approval !== null) {
    if (!isObj(approval) || !onlyKeys(approval, ['pairingId', 'deviceName']) ||
      typeof approval.pairingId !== 'string' || !PAIRING_ID_PATTERN.test(approval.pairingId) ||
      typeof approval.deviceName !== 'string' || approval.deviceName.length < 1 ||
      approval.deviceName.length > LIMITS.deviceNameMax) return null
  }
  const incoming = raw.incoming
  if (incoming !== null) {
    if (!isObj(incoming) || typeof incoming.materialId !== 'string' ||
      !MATERIAL_ID_PATTERN.test(incoming.materialId)) return null
    if (incoming.status === 'failed') {
      if (!onlyKeys(incoming, ['materialId', 'status', 'reason']) ||
        !['download', 'checksum', 'convert', 'unsupported'].includes(incoming.reason as string)) return null
    } else if (incoming.status === 'downloading' || incoming.status === 'converting') {
      if (!onlyKeys(incoming, ['materialId', 'status'])) return null
    } else return null
  }
  return raw as BoardState
}

function validScene(scene: unknown): boolean {
  if (!isObj(scene)) return false
  if (scene.kind === 'idle') {
    if (!onlyKeys(scene, ['kind'])) return false
  } else if (scene.kind === 'attention') {
    if (!onlyKeys(scene, ['kind', 'message']) || typeof scene.message !== 'string' ||
      scene.message.length < 1 || scene.message.length > LIMITS.attentionMessageMax) return false
  } else if (scene.kind === 'content') {
    if (!onlyKeys(scene, ['kind', 'materialId', 'media', 'page', 'pageCount', 'zoom', 'playing']) ||
      typeof scene.materialId !== 'string' || !MATERIAL_ID_PATTERN.test(scene.materialId) ||
      !MEDIA.some((media) => media === scene.media) || !isInt(scene.page, 1) ||
      !isInt(scene.pageCount, 0, LIMITS.pageCountMax) || !ZOOM_LEVELS.some((level) => level === scene.zoom) ||
      typeof scene.playing !== 'boolean') return false
  } else return false
  return true
}

function lastState(): BoardState | null {
  try {
    const raw = localStorage.getItem('tp.lastState')
    if (raw === null) return null
    const state = parseBoardState(JSON.parse(raw))
    if (state) return state
  } catch {
    // Invalid storage is never used as a board snapshot.
  }
  try {
    localStorage.removeItem('tp.lastState')
  } catch {
    // Storage can be blocked by the browser.
  }
  return null
}

export class CloudLink implements BoardLink {
  private socket: WebSocket | null = null
  private readonly subscriptions = new Set<Subscription>()
  private readonly pending = new Map<string, PendingIntent>()
  private pendingUpload: PendingUpload | null = null
  private state: BoardState | null = lastState()
  private status: LinkStatus = 'connecting'
  private online = false
  private ready = false
  private clockOffset = 0
  private currentBoardName: string | null = null
  private backoffAttempt = 0
  private reconnectTimer: ReturnType<typeof setTimeout> | undefined
  private heartbeat: ReturnType<typeof setInterval> | undefined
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

  subscribe(onState: (state: BoardState) => void, onStatus: (status: LinkStatus) => void): () => void {
    const subscription = { state: onState, status: onStatus }
    this.subscriptions.add(subscription)
    onStatus(this.status)
    if (this.state) onState(this.state)
    return () => { this.subscriptions.delete(subscription) }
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

  send(type: IntentType, args: Record<string, unknown> = {}): Promise<AckEnvelope> {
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
      if (this.ready) this.sendFrame({ t: 'intent', env })
      else this.connect()
    })
  }

  requestUpload(meta: UploadMeta): Promise<UploadOffer> {
    if (this.pendingUpload) return Promise.resolve({ kind: 'error', code: 'timeout' })
    return new Promise((resolve) => {
      const timeout = setTimeout(() => {
        this.pendingUpload = null
        resolve({ kind: 'error', code: 'timeout' })
      }, 15_000)
      this.pendingUpload = { meta, resolve, timeout }
      if (this.ready) this.sendFrame({ t: 'upload', ...meta })
      else this.connect()
    })
  }

  private changeStatus(status: LinkStatus): void {
    if (this.status === status) return
    this.status = status
    for (const subscription of this.subscriptions) subscription.status(status)
  }

  private changeState(state: BoardState): void {
    this.state = state
    try {
      localStorage.setItem('tp.lastState', JSON.stringify(state))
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
    if (this.forgotten) return
    const state = this.socket?.readyState
    if (state === WebSocket.OPEN || state === WebSocket.CONNECTING) return
    this.backoffAttempt = 0
    this.connect()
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
    this.changeStatus('connecting')
    const socket = new WebSocket(this.url)
    this.socket = socket
    socket.onmessage = (event) => this.receive(socket, event.data)
    socket.onclose = (event) => this.closed(socket, event.code)
  }

  private receive(socket: WebSocket, data: unknown): void {
    if (this.socket !== socket || typeof data !== 'string') return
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
      this.backoffAttempt = 0
      this.changeStatus(this.online ? 'board-online' : 'board-waiting')
      this.sendFrame({ t: 'sync' })
      this.resendPending()
      if (this.pendingUpload) this.sendFrame({ t: 'upload', ...this.pendingUpload.meta })
      if (this.heartbeat !== undefined) clearInterval(this.heartbeat)
      this.heartbeat = setInterval(() => this.sendFrame({ t: 'ping' }), 25000)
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
      return
    }
    if (result.env.kind !== 'state') return
    const env = result.env
    if ('snapshot' in env) {
      const snapshot = parseBoardState(env.snapshot)
      if (snapshot && snapshot.rev === env.rev) this.changeState(snapshot)
      return
    }
    if (!this.state || env.rev !== this.state.rev + 1) {
      this.sendFrame({ t: 'sync' })
      return
    }
    const patched = applyPatch(this.state, env.patch, env.rev)
    if (parseBoardState(patched)) this.changeState(patched)
    else this.sendFrame({ t: 'sync' })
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
        this.sendFrame({ t: 'intent', env: entry.env })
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
