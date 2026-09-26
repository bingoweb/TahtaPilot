import { chromium } from 'playwright'

const browser = await chromium.launch({ channel: 'chrome', headless: true })
const page = await browser.newPage({ viewport: { width: 430, height: 900 } })

try {
  await page.goto('http://127.0.0.1:5175', { waitUntil: 'networkidle' })
  await page.getByRole('button', { name: 'Tahtaya bağlan' }).click()
  await page.getByText(/3\/D Akıllı Tahta bağlı/).waitFor({ timeout: 10_000 })
  await page.getByRole('button', { name: /Dikkat modu/ }).click()
  await page.getByText('Komut gönderildi ✓').waitFor({ timeout: 10_000 })

  console.log(JSON.stringify({
    ok: true,
    title: await page.locator('h1').innerText(),
    status: await page.locator('.status-card strong').innerText(),
  }))
} finally {
  await browser.close()
}
