const baseUrl = process.env.RELAY_URL ?? 'http://127.0.0.1:8787'
const room = '0123456789abcdef0123456789abcdef'

const health = await fetch(`${baseUrl}/health`)
if (!health.ok) throw new Error(`Relay health failed: ${health.status}`)

const wsBase = baseUrl.replace(/^http/, 'ws')
const board = new WebSocket(`${wsBase}/relay/${room}?role=board&protocol=1`)
const controller = new WebSocket(`${wsBase}/relay/${room}?role=controller&protocol=1`)

const waitForOpen = (socket) => new Promise((resolve, reject) => {
  const timeout = setTimeout(() => reject(new Error('WebSocket open timeout')), 8_000)
  socket.addEventListener('open', () => {
    clearTimeout(timeout)
    resolve()
  }, { once: true })
  socket.addEventListener('error', () => reject(new Error('WebSocket open error')), { once: true })
})

const waitForKind = (socket, kind) => new Promise((resolve, reject) => {
  const timeout = setTimeout(() => reject(new Error(`Message timeout: ${kind}`)), 8_000)
  const listener = (event) => {
    const data = JSON.parse(String(event.data))
    if (data.kind !== kind) return
    clearTimeout(timeout)
    socket.removeEventListener('message', listener)
    resolve(data)
  }
  socket.addEventListener('message', listener)
})

try {
  await Promise.all([waitForOpen(board), waitForOpen(controller)])

  controller.send(JSON.stringify({
    kind: 'command',
    requestId: 'smoke-1',
    command: { type: 'attention', payload: 'Bana bakın' },
  }))

  const command = await waitForKind(board, 'command')
  if (command.command?.type !== 'attention') throw new Error('Relay command mismatch')

  const pongPromise = waitForKind(controller, 'pong')
  controller.send(JSON.stringify({ kind: 'ping', requestId: 'ping-1' }))
  const pong = await pongPromise
  if (pong.requestId !== 'ping-1') throw new Error('Relay pong mismatch')

  console.log(JSON.stringify({ ok: true, command: command.command.type, ping: 'pong' }))
} finally {
  board.close()
  controller.close()
}
