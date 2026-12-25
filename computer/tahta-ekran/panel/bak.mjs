// Looks at the management screen with its example data, in a Chrome nobody sees.
//   node bak.mjs kare <folder> <width> <height> <page>...   one picture of each page
//   node bak.mjs olc  <folder> <width> <height>             every page's words, where they stand and what is behind them
// The example server must run: pnpm --filter @tahtapilot/yonetim dev --port 5175
// With DOLU=1 in the environment the board is nearly full and hot, so that the warnings are seen.
// `olc` reports pages that scroll sideways and script errors, and leaves the rest to olcum.py.
import { mkdirSync, writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { join } from 'node:path'

const { DOLU, PUPPETEER = 'C:/Users/tayla/Kalem/ses/package.json', CHROME = 'C:/Program Files/Google/Chrome/Application/chrome.exe' } = process.env
const puppeteer = createRequire(PUPPETEER)('puppeteer-core')
const PAGES = ['Genel bakış', 'Canlı ekran', 'Dosyalar', 'Kur ve kaldır', 'Açılış programları', 'Güncellemeler', 'Senaryolar', 'Otomatik görevler', 'Zamanlanmış görevler', 'Ses ve ekran', 'Görünüm', 'Yazıcı ve Bluetooth', 'Kilit ve güç', 'Kullanıcılar', 'Sistem ve saat', 'Bağlantılar', 'Tarayıcılar', 'Güvenlik duvarı', 'Sağlık ve donanım', 'Olaylar', 'Depolama', 'İşlemler', 'Hizmetler', 'Günlükler', 'Terminal']
const [what, folder, width, height, ...asked] = process.argv.slice(2)
if (!['kare', 'olc'].includes(what) || !folder || !+width || !+height) throw new Error('node bak.mjs kare|olc <folder> <width> <height> [page]...')
mkdirSync(folder, { recursive: true })
const wait = (ms) => new Promise((done) => setTimeout(done, ms))

/** Runs in the page: each piece of text that can be seen, with its place, colour and size. */
function words() {
  const canvas = document.createElement('canvas')
  canvas.width = canvas.height = 1
  const g = canvas.getContext('2d', { willReadFrequently: true })
  const rgba = (colour) => {
    g.clearRect(0, 0, 1, 1)
    g.fillStyle = colour
    g.fillRect(0, 0, 1, 1)
    return [...g.getImageData(0, 0, 1, 1).data]
  }
  const out = []
  const save = (e, text, r) => {
    if (r.width < 3 || r.height < 5) return
    const top = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)
    if (!top || !(e.contains(top) || top.contains(e))) return
    const s = getComputedStyle(e)
    const off = Boolean(e.closest(':disabled, label:has(input:disabled)'))
    out.push({ text: text.slice(0, 40), x: r.x, y: r.y, w: r.width, h: r.height, colour: rgba(s.color), size: Number.parseFloat(s.fontSize), off, body: e.closest('[data-body]')?.dataset.body ?? '-', where: `${e.className || e.tagName} < ${e.parentElement?.className || e.parentElement?.tagName}` })
  }
  const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT)
  while (walk.nextNode()) {
    const e = walk.currentNode.parentElement, text = walk.currentNode.textContent.trim()
    if (!text || !e || e.closest('.y-lcd, .y-unseen, style, script, option') || !e.checkVisibility()) continue
    const range = document.createRange()
    range.selectNodeContents(walk.currentNode)
    save(e, text, range.getBoundingClientRect())
  }
  // The closed select paints its selected option without a visible DOM text node.
  for (const e of document.querySelectorAll('select')) {
    const text = e.selectedOptions[0]?.textContent.trim()
    if (!text || !e.checkVisibility()) continue
    const s = getComputedStyle(e)
    const r = e.getBoundingClientRect()
    const left = Number.parseFloat(s.paddingLeft) + Number.parseFloat(s.borderLeftWidth)
    const right = Number.parseFloat(s.paddingRight) + Number.parseFloat(s.borderRightWidth)
    g.font = `${s.fontWeight} ${s.fontSize} ${s.fontFamily}`
    const metrics = g.measureText(text)
    const h = metrics.fontBoundingBoxAscent + metrics.fontBoundingBoxDescent
    const w = Math.min(metrics.width, r.width - left - right)
    save(e, text, { x: r.x + left, y: r.y + (r.height - h) / 2, width: w, height: h })
  }
  return out
}

async function visit(pages) {
  const browser = await puppeteer.launch({ executablePath: CHROME, headless: true, args: ['--enable-gpu', '--use-angle=d3d11', '--ignore-gpu-blocklist'] })
  const seen = []
  try {
    const p = await browser.newPage()
    await p.setViewport({ width: +width, height: +height, deviceScaleFactor: 1 })
    p.on('pageerror', (e) => console.log('HATA', e.message))
    await p.goto(`http://localhost:5175/${DOLU ? '?dolu' : ''}`)
    await p.waitForSelector('.y-panel')
    await wait(3000)
    for (const name of pages) {
      if (name === 'Tahtalar') {
        await p.click('.y-now button')
        await p.waitForSelector('dialog.y-boards[open]')
        await wait(1500)
        for (const shown of ['liste', 'kod', 'soru']) {
          if (shown === 'soru') {
            await p.click('dialog.y-boards [title="Listeden çıkar"]')
            await p.waitForSelector('dialog[aria-labelledby="question"][open]')
            await wait(400)
          }
          if (shown === 'kod') {
            await p.evaluate(() => [...document.querySelectorAll('dialog.y-boards button')].find((b) => b.textContent.trim() === 'Ekranda göster').click())
            await p.waitForFunction(() => [...document.querySelectorAll('dialog.y-boards [role="status"]')].some((e) => e.textContent.includes('kodu tahtanın ekranında gösterildi.')))
            await wait(400)
          }
          const bounds = await p.evaluate(() => ({
            button: document.querySelector('dialog.y-boards .y-dialog__foot button').getBoundingClientRect().bottom,
            dialog: document.querySelector('dialog.y-boards').getBoundingClientRect().bottom,
            window: window.innerHeight,
          }))
          if (bounds.button > bounds.dialog || bounds.button > bounds.window) console.log('HATA', 'Tahtalar', bounds)
          console.log('Tahtalar', shown, bounds)
          const file = shown === 'liste' ? 'Tahtalar.png' : `Tahtalar-${shown}.png`
          const shot = join(folder, file)
          const texts = what === 'olc' ? await p.evaluate(words) : []
          const bare = what === 'olc' ? await p.addStyleTag({ content: '*, *::placeholder { color: transparent !important; text-shadow: none !important; transition: none !important; }' }) : null
          if (bare) await wait(400)
          await p.screenshot({ path: shot })
          if (bare) await bare.evaluate((e) => e.remove())
          if (what === 'olc') seen.push({ name: file.slice(0, -4), shot: file, texts })
          console.log(shot)
          if (shown === 'soru') await p.click('dialog[aria-labelledby="question"] .y-dialog__foot button')
        }
        await p.click('dialog.y-boards .y-dialog__foot button')
        continue
      }
      await p.keyboard.down('Control')
      await p.keyboard.press('k')
      await p.keyboard.up('Control')
      await p.waitForSelector('.y-palette input', { timeout: 5000 })
      await p.type('.y-palette input', name)
      await wait(250)
      await p.keyboard.press('Enter')
      await wait(500)
      // Until every sheet has been exposed to the end.
      await p.waitForFunction(() => !document.documentElement.hasAttribute('data-lighting'), { timeout: 20000 }).catch(() => console.log('HATA', 'sahne durulmadı', name))
      if (await p.evaluate(() => [...document.querySelectorAll('.y-body, .y-main, .y-side, .y-panel')].some((m) => m.scrollWidth > m.clientWidth + 1))) console.log('YATAY TAŞMA', name)
      const shot = `${name.replaceAll(' ', '-')}.png`
      if (what === 'kare') {
        await p.screenshot({ path: join(folder, shot) })
        console.log(join(folder, shot))
        continue
      }
      const texts = await p.evaluate(words)
      // The same page without its letters: the ground they really stand on.
      const bare = await p.addStyleTag({ content: '*, *::placeholder { color: transparent !important; text-shadow: none !important; transition: none !important; }' })
      await wait(400)
      await p.screenshot({ path: join(folder, shot) })
      await bare.evaluate((e) => e.remove())
      await wait(150)
      seen.push({ name, shot, texts })
    }
  } finally { await browser.close() }
  return seen
}

if (what === 'kare') await visit(asked.length ? asked : PAGES)
else {
  const pages = asked.length ? asked : [...PAGES, 'Tahtalar']
  const thirds = [0, 1, 2].map((n) => pages.filter((_, i) => i % 3 === n))
  const all = (await Promise.all(thirds.map(visit))).flat()
  writeFileSync(join(folder, 'yazilar.json'), JSON.stringify(all))
  console.log(all.length, 'sayfa', all.reduce((n, page) => n + page.texts.length, 0), 'yazı')
}
