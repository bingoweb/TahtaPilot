import { HubConnectionBuilder } from '@microsoft/signalr'

const gatewayBase = process.env.GATEWAY_URL ?? 'http://127.0.0.1:7147'
const sessionResponse = await fetch(`${gatewayBase}/api/board/session`)
if (!sessionResponse.ok) throw new Error(`Board session failed: ${sessionResponse.status}`)
const session = await sessionResponse.json()

const connection = new HubConnectionBuilder()
  .withUrl(`${gatewayBase}/hubs/board`)
  .build()

try {
  await connection.start()
  await connection.invoke('JoinSession', session.sessionId)
  await connection.invoke('SendCommand', session.sessionId, {
    type: 'attention',
    payload: 'Bana bakın',
  })
  await new Promise((resolve) => setTimeout(resolve, 350))
  await connection.invoke('SendCommand', session.sessionId, {
    type: 'timer',
    payload: '05:00',
  })
  await new Promise((resolve) => setTimeout(resolve, 350))
  console.log(JSON.stringify({ ok: true, commands: ['attention', 'timer'] }))
} finally {
  await connection.stop()
}
