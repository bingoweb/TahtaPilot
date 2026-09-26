import { chromium } from 'playwright'

const browser = await chromium.launch({ channel: 'chrome', headless: true })
const qrPage = await browser.newPage({ viewport: { width: 430, height: 900 } })

try {
  const sessionResponse = await fetch('http://127.0.0.1:7147/api/board/session')
  if (!sessionResponse.ok) throw new Error('Board session alınamadı')
  const session = await sessionResponse.json()

  await qrPage.goto(`http://127.0.0.1:7147/?session=${encodeURIComponent(session.sessionId)}`, { waitUntil: 'networkidle' })
  await qrPage.getByText(/3\/D Akıllı Tahta bağlı/).waitFor({ timeout: 10_000 })
  await qrPage.getByRole('button', { name: /Dikkat modu/ }).click()
  await qrPage.getByText('Komut gönderildi ✓').waitFor({ timeout: 10_000 })

  const codePage = await browser.newPage({ viewport: { width: 430, height: 900 } })
  await codePage.goto('http://127.0.0.1:7147/', { waitUntil: 'networkidle' })
  await codePage.getByLabel('Eşleştirme kodu').fill(session.pairingCode)
  await codePage.getByRole('button', { name: 'Tahtaya bağlan' }).click()
  await codePage.getByText(/3\/D Akıllı Tahta bağlı/).waitFor({ timeout: 10_000 })

  console.log(JSON.stringify({
    ok: true,
    qr: await qrPage.locator('.status-card strong').innerText(),
    code: await codePage.locator('.status-card strong').innerText(),
  }))
} finally {
  await browser.close()
}
