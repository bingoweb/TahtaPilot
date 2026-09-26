import { chromium } from 'playwright'

const gatewayBase = process.env.GATEWAY_URL ?? 'http://127.0.0.1:7147'
const sessionResponse = await fetch(`${gatewayBase}/api/board/session`)
if (!sessionResponse.ok) throw new Error(`Board session failed: ${sessionResponse.status}`)
const session = await sessionResponse.json()

const browser = await chromium.launch({ channel: 'chrome', headless: true })
const page = await browser.newPage({ viewport: { width: 430, height: 900 } })

try {
  await page.goto(`${gatewayBase}/?session=${encodeURIComponent(session.sessionId)}`, { waitUntil: 'networkidle' })
  await page.getByText(/3\/D Akıllı Tahta bağlı/).waitFor({ timeout: 10_000 })
  await page.getByRole('button', { name: /Tahtaya gönder/ }).click()

  await page.locator('#share-file').setInputFiles({
    name: 'pixel.png',
    mimeType: 'image/png',
    buffer: Buffer.from(
      'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAusB9Y9Z4GQAAAAASUVORK5CYII=',
      'base64',
    ),
  })
  await page.getByRole('button', { name: 'Dosyayı tahtaya gönder' }).click()
  await page.getByText('Dosya tahtaya gönderildi ✓').waitFor({ timeout: 10_000 })

  await page.locator('#share-link').fill('https://example.com/')
  await page.getByRole('button', { name: 'Gönder', exact: true }).click()
  await page.getByText('Bağlantı tahtaya gönderildi ✓').waitFor({ timeout: 10_000 })

  console.log(JSON.stringify({
    ok: true,
    status: await page.locator('.status-card strong').innerText(),
  }))
} finally {
  await browser.close()
}
