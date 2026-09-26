import { HubConnectionBuilder } from '@microsoft/signalr'

const gatewayBase = process.env.GATEWAY_URL ?? 'http://127.0.0.1:7147'

const sessionResponse = await fetch(`${gatewayBase}/api/board/session`)
if (!sessionResponse.ok) throw new Error(`Board session failed: ${sessionResponse.status}`)
const session = await sessionResponse.json()

const connection = new HubConnectionBuilder()
  .withUrl(`${gatewayBase}/hubs/board`)
  .build()

await connection.start()
await connection.invoke('JoinSession', session.sessionId)

const waitForCommand = (type) => new Promise((resolve, reject) => {
  const timeout = setTimeout(() => reject(new Error(`Command timeout: ${type}`)), 10_000)
  const handler = (command) => {
    if (command.type !== type) return
    clearTimeout(timeout)
    connection.off('command', handler)
    resolve(command)
  }
  connection.on('command', handler)
})

try {
  const pngBytes = Buffer.from(
    'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAusB9Y9Z4GQAAAAASUVORK5CYII=',
    'base64',
  )

  const form = new FormData()
  form.append('file', new Blob([pngBytes], { type: 'image/png' }), 'pixel.png')

  const fileCommandPromise = waitForCommand('share-content')
  const uploadResponse = await fetch(`${gatewayBase}/api/share/file?sessionId=${session.sessionId}`, {
    method: 'POST',
    body: form,
  })
  if (!uploadResponse.ok) throw new Error(`Upload failed: ${uploadResponse.status}`)

  const fileCommand = await fileCommandPromise
  const shared = JSON.parse(fileCommand.payload)
  const downloadResponse = await fetch(shared.url)
  if (!downloadResponse.ok) throw new Error(`Shared file download failed: ${downloadResponse.status}`)
  if (downloadResponse.headers.get('content-type') !== 'image/png') throw new Error('Unexpected shared file content type')

  const linkCommandPromise = waitForCommand('share-link')
  const linkResponse = await fetch(`${gatewayBase}/api/share/link`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ sessionId: session.sessionId, url: 'https://example.com/' }),
  })
  if (!linkResponse.ok) throw new Error(`Link share failed: ${linkResponse.status}`)
  const linkCommand = await linkCommandPromise
  if (linkCommand.payload !== 'https://example.com/') throw new Error('Link payload mismatch')

  const badForm = new FormData()
  badForm.append('file', new Blob(['not allowed'], { type: 'application/octet-stream' }), 'bad.exe')
  const badResponse = await fetch(`${gatewayBase}/api/share/file?sessionId=${session.sessionId}`, {
    method: 'POST',
    body: badForm,
  })
  if (badResponse.status !== 400) throw new Error(`Disallowed file was not rejected: ${badResponse.status}`)

  console.log(JSON.stringify({
    ok: true,
    file: shared.kind,
    link: linkCommand.type,
    rejected: badResponse.status,
  }))
} finally {
  await connection.stop()
}
