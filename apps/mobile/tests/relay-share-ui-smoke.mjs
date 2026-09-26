import { chromium } from 'playwright'

const relayBase = process.env.RELAY_URL ?? 'http://127.0.0.1:8787'
const gatewayBase = process.env.GATEWAY_URL ?? 'http://127.0.0.1:7147'

const sessionResponse = await fetch(`${gatewayBase}/api/board/session`)
if (!sessionResponse.ok) throw new Error(`Board session failed: ${sessionResponse.status}`)
const session = await sessionResponse.json()

const browser = await chromium.launch({ channel: 'chrome', headless: true })
const page = await browser.newPage({ viewport: { width: 430, height: 900 } })

try {
  await page.goto(`${relayBase}/?relay=${encodeURIComponent(session.sessionId)}`, { waitUntil: 'networkidle' })
  await page.getByText(/Tahta relay üzerinden bağlı/).waitFor({ timeout: 10_000 })
  await page.getByRole('button', { name: /Tahtaya gönder/ }).click()

  await page.locator('#share-file').setInputFiles({
    name: 'remote-ui.png',
    mimeType: 'image/png',
    buffer: Buffer.from(
      'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAusB9Y9Z4GQAAAAASUVORK5CYII=',
      'base64',
    ),
  })
  await page.getByRole('button', { name: 'Dosyayı tahtaya gönder' }).click()
  await page.getByText('Komut tahtaya ulaştı ✓').waitFor({ timeout: 12_000 })

  console.log(JSON.stringify({
    ok: true,
    transport: 'r2-relay',
    status: await page.locator('.status-card strong').innerText(),
  }))
} finally {
  await browser.close()
}
