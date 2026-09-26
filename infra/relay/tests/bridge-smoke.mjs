import { HubConnectionBuilder, HubConnectionState } from '@microsoft/signalr'

const relayBase = process.env.RELAY_URL ?? 'http://127.0.0.1:8787'
const gatewayBase = process.env.GATEWAY_URL ?? 'http://127.0.0.1:7147'

const sessionResponse = await fetch(`${gatewayBase}/api/board/session`)
if (!sessionResponse.ok) throw new Error(`Board session failed: ${sessionResponse.status}`)
const session = await sessionResponse.json()

const localHub = new HubConnectionBuilder()
  .withUrl(`${gatewayBase}/hubs/board`)
  .build()

await localHub.start()
if (localHub.state !== HubConnectionState.Connected) throw new Error('Local SignalR not connected')
await localHub.invoke('JoinSession', session.sessionId)

const localCommand = new Promise((resolve, reject) => {
  const timeout = setTimeout(() => reject(new Error('Local command timeout')), 10_000)
  localHub.on('command', (command) => {
    clearTimeout(timeout)
    resolve(command)
  })
})

const wsBase = relayBase.replace(/^http/, 'ws')
const controller = new WebSocket(`${wsBase}/relay/${session.sessionId}?role=controller&protocol=1`)

const waitForOpen = new Promise((resolve, reject) => {
  const timeout = setTimeout(() => reject(new Error('Relay controller open timeout')), 10_000)
  controller.addEventListener('open', () => {
    clearTimeout(timeout)
    resolve()
  }, { once: true })
})

const ack = new Promise((resolve, reject) => {
  const timeout = setTimeout(() => reject(new Error('Relay ack timeout')), 10_000)
  controller.addEventListener('message', (event) => {
    const message = JSON.parse(String(event.data))
    if (message.kind !== 'ack') return
    clearTimeout(timeout)
    resolve(message)
  })
})

try {
  await waitForOpen
  controller.send(JSON.stringify({
    kind: 'command',
    requestId: 'bridge-smoke-1',
    command: { type: 'attention', payload: 'Relay test' },
  }))

  const [command, relayAck] = await Promise.all([localCommand, ack])
  if (command.type !== 'attention') throw new Error('Unexpected local command type')
  if (relayAck.requestId !== 'bridge-smoke-1') throw new Error('Unexpected relay ack')

  console.log(JSON.stringify({ ok: true, localCommand: command.type, relayAck: true }))
} finally {
  controller.close()
  await localHub.stop()
}
