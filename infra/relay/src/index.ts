import { DurableObject } from 'cloudflare:workers'

type RelayRole = 'board' | 'controller'

interface Env {
  RELAY_ROOMS: DurableObjectNamespace<RelayRoom>
  TRANSFERS: R2Bucket
  ALLOWED_ORIGIN?: string
}

interface SocketAttachment {
  role: RelayRole
  connectedAt: number
}

interface RelayEnvelope {
  kind: 'command' | 'board-status' | 'ack' | 'ping' | 'pong'
  requestId?: string
  command?: {
    type: string
    payload?: string
  }
  payload?: unknown
}

interface TransferEntry {
  key: string
  expiresAt: number
}

interface RemoteSharePayload {
  id: string
  displayName: string
  contentType: string
  url: string
  expiresAtUtc: string
}

const ROOM_PATTERN = /^[a-f0-9]{32}$/
const MAX_MESSAGE_BYTES = 16 * 1024
const MAX_COMMAND_TYPE_LENGTH = 64
const MAX_COMMAND_PAYLOAD_LENGTH = 8 * 1024
const PROTOCOL_VERSION = '1'
const MAX_FILE_BYTES = 15 * 1024 * 1024
const TRANSFER_TTL_MS = 30 * 60 * 1000

const ALLOWED_UPLOADS = new Map<string, Set<string>>([
  ['image/jpeg', new Set(['.jpg', '.jpeg'])],
  ['image/png', new Set(['.png'])],
  ['application/pdf', new Set(['.pdf'])],
])

export default {
  async fetch(request, env): Promise<Response> {
    const url = new URL(request.url)

    if (url.pathname === '/health') {
      return Response.json({ ok: true, product: 'TahtaPilot Relay', protocol: PROTOCOL_VERSION })
    }

    const uploadMatch = url.pathname.match(/^\/api\/relay\/([a-f0-9]{32})\/file$/)
    if (uploadMatch && request.method === 'POST') {
      return handleTransferUpload(request, env, uploadMatch[1])
    }

    const downloadMatch = url.pathname.match(/^\/transfer\/([a-f0-9]{32})\/([a-f0-9]{32})$/)
    if (downloadMatch && request.method === 'GET') {
      return handleTransferDownload(env, downloadMatch[1], downloadMatch[2])
    }

    const match = url.pathname.match(/^\/relay\/([a-f0-9]{32})$/)
    if (!match) {
      return new Response('Not found', { status: 404 })
    }

    if (request.headers.get('Upgrade')?.toLowerCase() !== 'websocket') {
      return new Response('WebSocket upgrade required', { status: 426 })
    }

    const roomId = match[1]
    if (!ROOM_PATTERN.test(roomId)) {
      return new Response('Invalid room', { status: 400 })
    }

    const role = url.searchParams.get('role')
    if (role !== 'board' && role !== 'controller') {
      return new Response('Invalid role', { status: 400 })
    }

    if (url.searchParams.get('protocol') !== PROTOCOL_VERSION) {
      return new Response('Unsupported protocol', { status: 400 })
    }

    if (env.ALLOWED_ORIGIN && role === 'controller') {
      const origin = request.headers.get('Origin')
      if (origin && origin !== env.ALLOWED_ORIGIN) {
        return new Response('Origin not allowed', { status: 403 })
      }
    }

    const stub = env.RELAY_ROOMS.get(env.RELAY_ROOMS.idFromName(roomId))
    return stub.fetch(request)
  },
} satisfies ExportedHandler<Env>

export class RelayRoom extends DurableObject<Env> {
  async fetch(request: Request): Promise<Response> {
    const url = new URL(request.url)

    if (url.pathname === '/internal/register-transfer' && request.method === 'POST') {
      const boardSockets = this.ctx.getWebSockets().filter((socket) => {
        const attachment = socket.deserializeAttachment() as SocketAttachment | null
        return attachment?.role === 'board'
      })

      if (boardSockets.length === 0) {
        return new Response('Board offline', { status: 409 })
      }

      const body = await request.json<{
        transferId: string
        entry: TransferEntry
        payload: RemoteSharePayload
      }>()

      await this.ctx.storage.put(`transfer:${body.transferId}`, body.entry)
      const currentAlarm = await this.ctx.storage.getAlarm()
      if (currentAlarm === null || body.entry.expiresAt < currentAlarm) {
        await this.ctx.storage.setAlarm(body.entry.expiresAt)
      }

      const message = JSON.stringify({
        kind: 'command',
        requestId: `transfer-${body.transferId}`,
        command: {
          type: 'share-remote',
          payload: JSON.stringify(body.payload),
        },
      })

      for (const socket of boardSockets) {
        socket.send(message)
      }

      return Response.json({ ok: true })
    }

    const role = url.searchParams.get('role') as RelayRole | null

    if ((role !== 'board' && role !== 'controller') || request.headers.get('Upgrade')?.toLowerCase() !== 'websocket') {
      return new Response('Bad request', { status: 400 })
    }

    const pair = new WebSocketPair()
    const [client, server] = Object.values(pair) as [WebSocket, WebSocket]
    const boardOnline = this.ctx.getWebSockets().some((socket) => {
      const attachment = socket.deserializeAttachment() as SocketAttachment | null
      return attachment?.role === 'board'
    })

    this.ctx.acceptWebSocket(server)
    server.serializeAttachment({ role, connectedAt: Date.now() } satisfies SocketAttachment)
    server.send(JSON.stringify({ kind: 'ready', role, protocol: PROTOCOL_VERSION, boardOnline }))

    return new Response(null, { status: 101, webSocket: client })
  }

  webSocketMessage(socket: WebSocket, message: string | ArrayBuffer): void {
    const attachment = socket.deserializeAttachment() as SocketAttachment | null
    if (!attachment) {
      socket.close(1011, 'Missing socket metadata')
      return
    }

    const text = typeof message === 'string' ? message : new TextDecoder().decode(message)
    if (new TextEncoder().encode(text).byteLength > MAX_MESSAGE_BYTES) {
      socket.close(1009, 'Message too large')
      return
    }

    let envelope: RelayEnvelope
    try {
      envelope = JSON.parse(text) as RelayEnvelope
    } catch {
      socket.close(1007, 'Invalid JSON')
      return
    }

    if (envelope.kind === 'ping') {
      socket.send(JSON.stringify({ kind: 'pong', requestId: envelope.requestId }))
      return
    }

    if (!this.isAllowedMessage(attachment.role, envelope)) {
      socket.close(1008, 'Message not allowed for role')
      return
    }

    if (envelope.kind === 'command' && !this.isValidCommand(envelope)) {
      socket.close(1008, 'Invalid command')
      return
    }

    const targetRole: RelayRole = attachment.role === 'board' ? 'controller' : 'board'
    for (const peer of this.ctx.getWebSockets()) {
      if (peer === socket) continue
      const peerAttachment = peer.deserializeAttachment() as SocketAttachment | null
      if (peerAttachment?.role === targetRole) {
        peer.send(text)
      }
    }
  }

  webSocketClose(socket: WebSocket, code: number, reason: string): void {
    const safeCode = code >= 1000 && code < 5000 && ![1005, 1006, 1015].includes(code)
      ? code
      : 1000
    socket.close(safeCode, reason || 'Closed')
  }

  webSocketError(socket: WebSocket): void {
    socket.close(1011, 'Relay socket error')
  }

  async alarm(): Promise<void> {
    const now = Date.now()
    const transfers = await this.ctx.storage.list<TransferEntry>({ prefix: 'transfer:' })
    let nextAlarm: number | null = null

    for (const [storageKey, entry] of transfers) {
      if (entry.expiresAt <= now) {
        await this.env.TRANSFERS.delete(entry.key)
        await this.ctx.storage.delete(storageKey)
      } else if (nextAlarm === null || entry.expiresAt < nextAlarm) {
        nextAlarm = entry.expiresAt
      }
    }

    if (nextAlarm !== null) {
      await this.ctx.storage.setAlarm(nextAlarm)
    }
  }

  private isAllowedMessage(role: RelayRole, envelope: RelayEnvelope): boolean {
    if (role === 'controller') {
      return envelope.kind === 'command'
    }

    return envelope.kind === 'board-status' || envelope.kind === 'ack'
  }

  private isValidCommand(envelope: RelayEnvelope): boolean {
    const command = envelope.command
    if (!command || typeof command.type !== 'string' || command.type.length < 1 || command.type.length > MAX_COMMAND_TYPE_LENGTH) {
      return false
    }

    if (command.payload !== undefined &&
        (typeof command.payload !== 'string' || command.payload.length > MAX_COMMAND_PAYLOAD_LENGTH)) {
      return false
    }

    return true
  }
}

async function handleTransferUpload(request: Request, env: Env, roomId: string): Promise<Response> {
  if (!ROOM_PATTERN.test(roomId)) {
    return Response.json({ error: 'Invalid room' }, { status: 400 })
  }

  const form = await request.formData()
  const value = form.get('file')
  if (!(value instanceof File)) {
    return Response.json({ error: 'file alanı gerekli' }, { status: 400 })
  }

  if (value.size <= 0 || value.size > MAX_FILE_BYTES) {
    return Response.json({ error: 'Dosya boş veya 15 MB sınırını aşıyor' }, { status: 400 })
  }

  const extension = extensionOf(value.name)
  const allowedExtensions = ALLOWED_UPLOADS.get(value.type.toLowerCase())
  if (!allowedExtensions?.has(extension)) {
    return Response.json({ error: 'Yalnız JPEG, PNG ve PDF kabul edilir' }, { status: 400 })
  }

  const transferId = crypto.randomUUID().replaceAll('-', '')
  const key = `${roomId}/${transferId}`
  const expiresAt = Date.now() + TRANSFER_TTL_MS
  const expiresAtUtc = new Date(expiresAt).toISOString()
  const safeDisplayName = value.name.slice(0, 180)

  await env.TRANSFERS.put(key, value.stream(), {
    httpMetadata: {
      contentType: value.type,
      cacheControl: 'private, no-store, max-age=0',
    },
    customMetadata: {
      displayName: safeDisplayName,
      expiresAt: String(expiresAt),
    },
  })

  const origin = new URL(request.url).origin
  const payload: RemoteSharePayload = {
    id: transferId,
    displayName: safeDisplayName,
    contentType: value.type,
    url: `${origin}/transfer/${roomId}/${transferId}`,
    expiresAtUtc,
  }

  const entry: TransferEntry = { key, expiresAt }
  const room = env.RELAY_ROOMS.get(env.RELAY_ROOMS.idFromName(roomId))
  const registration = await room.fetch(new Request('https://relay.internal/internal/register-transfer', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ transferId, entry, payload }),
  }))

  if (!registration.ok) {
    await env.TRANSFERS.delete(key)
    return Response.json({ error: 'Tahta relay bağlantısı hazır değil' }, { status: 409 })
  }

  return Response.json({ ok: true, transfer: payload })
}

async function handleTransferDownload(env: Env, roomId: string, transferId: string): Promise<Response> {
  const key = `${roomId}/${transferId}`
  const object = await env.TRANSFERS.get(key)
  if (!object) {
    return new Response('Not found', { status: 404 })
  }

  const expiresAt = Number(object.customMetadata?.expiresAt ?? '0')
  if (!Number.isFinite(expiresAt) || expiresAt <= Date.now()) {
    await env.TRANSFERS.delete(key)
    return new Response('Expired', { status: 404 })
  }

  const headers = new Headers()
  object.writeHttpMetadata(headers)
  headers.set('ETag', object.httpEtag)
  headers.set('Cache-Control', 'private, no-store, max-age=0')
  headers.set('Content-Length', String(object.size))
  headers.set('X-Content-Type-Options', 'nosniff')

  return new Response(object.body, { headers })
}

function extensionOf(fileName: string): string {
  const dot = fileName.lastIndexOf('.')
  return dot >= 0 ? fileName.slice(dot).toLowerCase() : ''
}
