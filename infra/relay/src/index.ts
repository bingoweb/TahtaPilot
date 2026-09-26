import { DurableObject } from 'cloudflare:workers'

type RelayRole = 'board' | 'controller'

interface Env {
  RELAY_ROOMS: DurableObjectNamespace<RelayRoom>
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

const ROOM_PATTERN = /^[a-f0-9]{32}$/
const MAX_MESSAGE_BYTES = 16 * 1024
const MAX_COMMAND_TYPE_LENGTH = 64
const MAX_COMMAND_PAYLOAD_LENGTH = 8 * 1024
const PROTOCOL_VERSION = '1'

export default {
  async fetch(request, env): Promise<Response> {
    const url = new URL(request.url)

    if (url.pathname === '/health') {
      return Response.json({ ok: true, product: 'TahtaPilot Relay', protocol: PROTOCOL_VERSION })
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
