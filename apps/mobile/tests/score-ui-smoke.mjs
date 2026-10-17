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
  await page.getByRole('button', { name: /Takım puanı/ }).click()
  await page.locator('.score-panel').waitFor({ timeout: 5_000 })

  await page.locator('.score-team-blue button').nth(1).click()
  await page.locator('.score-team-green button').nth(1).click()
  await page.locator('.score-team-blue button').nth(0).click()
  await page.getByRole('button', { name: 'Puanları sıfırla' }).click()

  console.log(JSON.stringify({
    ok: true,
    panel: await page.locator('.score-panel').isVisible(),
    status: await page.locator('.status-card strong').innerText(),
  }))
} finally {
  await browser.close()
}
