import { HubConnectionBuilder } from '@microsoft/signalr'

const relayBase = process.env.RELAY_URL ?? 'http://127.0.0.1:8787'
const gatewayBase = process.env.GATEWAY_URL ?? 'http://127.0.0.1:7147'

const sessionResponse = await fetch(`${gatewayBase}/api/board/session`)
if (!sessionResponse.ok) throw new Error(`Board session failed: ${sessionResponse.status}`)
const session = await sessionResponse.json()

for (let attempt = 0; attempt < 20; attempt++) {
  const relayStatus = await (await fetch(`${gatewayBase}/api/board/relay`)).json()
  if (relayStatus.connected && relayStatus.roomId === session.sessionId) break
  if (attempt === 19) throw new Error('Gateway relay bridge did not connect')
  await new Promise((resolve) => setTimeout(resolve, 250))
}

const connection = new HubConnectionBuilder()
  .withUrl(`${gatewayBase}/hubs/board`)
  .build()
await connection.start()
await connection.invoke('JoinSession', session.sessionId)

const localShare = new Promise((resolve, reject) => {
  const timeout = setTimeout(() => reject(new Error('Local share-content timeout')), 12_000)
  const handler = (command) => {
    if (command.type !== 'share-content') return
    clearTimeout(timeout)
    connection.off('command', handler)
    resolve(command)
  }
  connection.on('command', handler)
})

const wsBase = relayBase.replace(/^http/, 'ws')
const controller = new WebSocket(`${wsBase}/relay/${session.sessionId}?role=controller&protocol=1`)
await new Promise((resolve, reject) => {
  const timeout = setTimeout(() => reject(new Error('Controller socket timeout')), 8_000)
  controller.addEventListener('open', () => {
    clearTimeout(timeout)
    resolve()
  }, { once: true })
})

const ack = new Promise((resolve, reject) => {
  const timeout = setTimeout(() => reject(new Error('Remote share ACK timeout')), 12_000)
  controller.addEventListener('message', (event) => {
    const message = JSON.parse(String(event.data))
    if (message.kind !== 'ack' || !String(message.requestId).startsWith('transfer-')) return
    clearTimeout(timeout)
    resolve(message)
  })
})

try {
  const png = Buffer.from(
    'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAusB9Y9Z4GQAAAAASUVORK5CYII=',
    'base64',
  )
  const form = new FormData()
  form.append('file', new Blob([png], { type: 'image/png' }), 'remote-pixel.png')

  const upload = await fetch(`${relayBase}/api/relay/${session.sessionId}/file`, {
    method: 'POST',
    body: form,
  })
  if (!upload.ok) throw new Error(`R2 upload failed: ${upload.status} ${await upload.text()}`)

  const [command, relayAck] = await Promise.all([localShare, ack])
  if (relayAck.payload?.accepted !== true) throw new Error(`Gateway rejected transfer: ${JSON.stringify(relayAck)}`)

  const localInfo = JSON.parse(command.payload)
  const localDownload = await fetch(localInfo.url)
  if (!localDownload.ok) throw new Error(`Local relay copy unavailable: ${localDownload.status}`)
  if (localDownload.headers.get('content-type') !== 'image/png') throw new Error('Unexpected local relay content type')

  const badForm = new FormData()
  badForm.append('file', new Blob(['bad'], { type: 'application/octet-stream' }), 'bad.exe')
  const bad = await fetch(`${relayBase}/api/relay/${session.sessionId}/file`, {
    method: 'POST',
    body: badForm,
  })
  if (bad.status !== 400) throw new Error(`Disallowed R2 upload was not rejected: ${bad.status}`)

  console.log(JSON.stringify({
    ok: true,
    remote: 'r2',
    localKind: localInfo.kind,
    ack: true,
    rejected: bad.status,
  }))
} finally {
  controller.close()
  await connection.stop()
}
