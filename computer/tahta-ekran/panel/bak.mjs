// Looks at the management screen with its example data, in a Chrome nobody sees.
//   node bak.mjs kare <folder> <width> <height> <page>...   one picture of each page
//   node bak.mjs olc  <folder> <width> <height>             every page's words, where they stand and what is behind them
//   node bak.mjs pencere <folder> <width> <height>        what floats over a page: a picture and its words, as `olc`; also where a focus ring is missing
//   node bak.mjs hiz  <folder> <width> <height>            how soon each page opens, long lists, memory (hiz.mjs)
//   node bak.mjs bas  <folder> <width> <height> [page]...   presses every control and writes what came of it (bas.mjs)
// The browser's driver is no package of the repository; pnpm hands it over. `node bak.mjs` here is short for
//   pnpm --package=puppeteer-core@26.3.0 dlx node computer/tahta-ekran/panel/bak.mjs
// The example server must run: pnpm --filter @tahtapilot/yonetim dev --port 5175
// `hiz` is for the page as it is shipped, with the example still in it:
//   NODE_ENV=development pnpm exec vite build --mode development --outDir <out>, then vite preview --port 5176 --outDir <out>, and BASE=http://localhost:5176/
// With DOLU=1 in the environment the board is nearly full and hot, so that the warnings are seen.
// With TAHTALAR=12 this computer manages twelve boards.
// `olc` reports pages that scroll sideways and script errors, and leaves the rest to olcum.py.
import { existsSync, mkdirSync, writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { delimiter, join } from 'node:path'

const { DOLU, TAHTALAR, BASE = 'http://localhost:5175/', CHROME = 'C:/Program Files/Google/Chrome/Application/chrome.exe' } = process.env
const handed = (process.env.PATH ?? '').split(delimiter).map((bin) => join(bin, '..', 'puppeteer-core')).find((at) => existsSync(at))
if (!handed) throw new Error('pnpm --package=puppeteer-core@26.3.0 dlx node computer/tahta-ekran/panel/bak.mjs ...')
const puppeteer = createRequire(join(handed, 'package.json'))('puppeteer-core')
const PAGES = ['Genel bakış', 'Bütün tahtalar', 'Canlı ekran', 'Dosyalar', 'Kur ve kaldır', 'Açılış programları', 'Güncellemeler', 'Senaryolar', 'Otomatik görevler', 'Zamanlanmış görevler', 'Ses ve ekran', 'Görünüm', 'Yazıcı ve Bluetooth', 'Kilit ve güç', 'Kullanıcılar', 'Sistem ve saat', 'Bağlantılar', 'Tarayıcılar', 'Güvenlik duvarı', 'Sağlık ve donanım', 'Olaylar', 'Depolama', 'İşlemler', 'Hizmetler', 'Günlükler', 'İleri ayarlar', 'Terminal']
const [what, folder, width, height, ...asked] = process.argv.slice(2)
if (!['kare', 'olc', 'pencere', 'bas', 'hiz'].includes(what) || !folder || !+width || !+height) throw new Error('node bak.mjs kare|olc|pencere|bas|hiz <folder> <width> <height> [page]...')
mkdirSync(folder, { recursive: true })
const EXAMPLE = `${BASE}?${new URLSearchParams({ ...(DOLU && { dolu: '' }), ...(TAHTALAR && { tahtalar: TAHTALAR }) })}`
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
    // Half behind the foot roll: its ground is not the one it is read on.
    const body = e.closest('.y-body')?.getBoundingClientRect()
    if (body && (r.y < body.y || r.y + r.height > body.bottom)) return
    const s = getComputedStyle(e)
    const off = Boolean(e.closest(':disabled, label:has(input:disabled)'))
    out.push({ text: text.slice(0, 40), x: r.x, y: r.y, w: r.width, h: r.height, colour: rgba(s.color), size: Number.parseFloat(s.fontSize), off, body: e.closest('[data-body]')?.dataset.body ?? '-', where: `${e.className || e.tagName} < ${e.parentElement?.className || e.parentElement?.tagName}` })
  }
  const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT)
  while (walk.nextNode()) {
    const e = walk.currentNode.parentElement, text = walk.currentNode.textContent.trim()
    if (!text || !e || e.closest('.y-lcd, .y-unseen, style, script, option') || !e.checkVisibility({ opacityProperty: true })) continue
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

const BARE = '*, *::placeholder { color: transparent !important; text-shadow: none !important; transition: none !important; }'
const launch = () => puppeteer.launch({ executablePath: CHROME, headless: true, args: ['--enable-gpu', '--use-angle=d3d11', '--ignore-gpu-blocklist'] })

async function visit(pages) {
  const browser = await launch()
  const seen = []
  try {
    const p = await browser.newPage()
    await p.setViewport({ width: +width, height: +height, deviceScaleFactor: 1 })
    p.on('pageerror', (e) => console.log('HATA', e.message))
    await p.goto(EXAMPLE)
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
          const bare = what === 'olc' ? await p.addStyleTag({ content: BARE }) : null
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
      const bare = await p.addStyleTag({ content: BARE })
      await wait(400)
      await p.screenshot({ path: join(folder, shot) })
      await bare.evaluate((e) => e.remove())
      await wait(150)
      seen.push({ name, shot, texts })
    }
  } finally { await browser.close() }
  return seen
}

/** What floats, each opened on a page of its own: [name, page, how it is opened, what is measured]. */
const FLOATS = [
  ['soru', 'Kilit ve güç', (p) => press(p, '.y-main button', 'Yeniden başlat'), 'dialog[open]'],
  ['tehlikeli-soru', 'Dosyalar', async (p) => {
    for (const box of (await p.$$('.y-row input[type="checkbox"]')).slice(2, 8)) await box.click()
    await press(p, '.y-files button[title="Sil"]', '')
  }, 'dialog[open]'],
  ['listeli-soru', 'Dosyalar', async (p) => {
    await press(p, '.y-places button', 'Çöp kutusu')
    await wait(800)
    for (const box of await p.$$('.y-row input[type="checkbox"]')) await box.click()
    await press(p, '.y-files .y-button--danger', '')
    await p.waitForSelector('dialog ul')
  }, 'dialog[open]'],
  ['mesaj', 'Genel bakış', (p) => press(p, '.y-main button', 'Mesaj göster'), 'dialog[open]'],
  ['izinler', 'Dosyalar', async (p) => {
    await menu(p)
    await press(p, '.y-menu button', 'İzinler')
    await p.waitForSelector('.y-rights')
  }, 'dialog[open]'],
  ['duzenleyici', 'Dosyalar', async (p) => {
    await menu(p)
    await press(p, '.y-menu button', 'Metni düzenle')
    await p.waitForSelector('.y-edit__text')
  }, 'dialog[open]'],
  ['geri-sayim', 'Ses ve ekran', async (p) => {
    const picture = await p.evaluateHandle(() => [...document.querySelectorAll('.y-main select')].find((e) => [...e.options].some((o) => o.text.includes('×'))))
    await picture.evaluate((e) => {
      e.selectedIndex = [...e.options].findIndex((o) => !o.selected)
      e.dispatchEvent(new Event('change', { bubbles: true }))
    })
    await wait(300)
    await press(p, '.y-main button', 'Uygula')
    await wait(400)
    await press(p, 'dialog button', 'Dene')
    await p.waitForSelector('#trial')
  }, 'dialog[open]'],
  ['dosya-menusu', 'Dosyalar', menu, '.y-menu'],
  ['acik-liste', 'Otomatik görevler', (p) => p.click('.y-main select'), 'select:open'],
  ['acik-liste-gumus', 'Günlükler', (p) => p.click('.y-main select'), 'select:open'],
  ['arama', 'Genel bakış', search, 'dialog[open]'],
  ['arama-dolu', 'Genel bakış', async (p) => {
    await search(p)
    await p.type('.y-palette input', 'ses')
    await p.keyboard.press('ArrowDown')
  }, 'dialog[open]'],
  ['ileti-suruyor', 'Genel bakış', (p) => say(p, { tone: 'busy', text: '“Deney Videosu.mp4” gönderiliyor: 56 / 141 MB', part: 0.4, buttons: ['İptal'] }), '.y-messages'],
  ['ileti-bitti', 'Genel bakış', (p) => say(p, { tone: 'done', text: '3 dosya tahtanın masaüstüne gönderildi.', part: null, buttons: ['Klasörü aç'] }), '.y-messages'],
  ['ileti-canli', 'Canlı ekranı aç', (p) => say(p, { tone: 'done', text: '3 dosya tahtanın masaüstüne gönderildi.', part: null, buttons: ['Klasörü aç'] }), '.y-messages'],
  ['ileti-olmadi', 'Sistem ve saat', (p) => say(p, { tone: 'failed', text: '“Deney Videosu.mp4” gönderilemedi: tahtada yeterli yer yok.', part: null, buttons: ['Yeniden dene', 'Kapat'] }), '.y-messages'],
]
// On the page of all boards, with everything chosen.
const CHOSEN = (word) => async (p) => {
  await wait(800)
  await press(p, '.y-main button', 'Tümünü seç')
  await wait(200)
  await press(p, '.y-fleet__strip button', word)
}
FLOATS.push(['tahtalar-mesaj', 'Bütün tahtalar', CHOSEN('Mesaj göster'), 'dialog[open]'], ['tahtalar-senaryo', 'Bütün tahtalar', CHOSEN('Senaryo'), 'dialog[open]'], ['tahtalar-kapat', 'Bütün tahtalar', CHOSEN('Kapat'), 'dialog[open]'], ['tahtalar-kur', 'Bütün tahtalar', CHOSEN('Program kur'), 'dialog[open]'], ['tahtalar-kur-soru', 'Bütün tahtalar', async (p) => {
  await CHOSEN('Program kur')(p)
  await wait(1200)
  await press(p, 'dialog .y-install button:enabled', 'Kur')
  await wait(300)
}, 'dialog[open]'], ['tahtalar-guncelle', 'Bütün tahtalar', CHOSEN('Güncelle'), 'dialog[open]'])
// Copied to other boards: everything chosen, then what came of it.
const COPIED = (go) => async (p) => {
  await wait(800)
  await press(p, '.y-main button', 'Başka tahtalara')
  await wait(900)
  await p.evaluate(() => { for (const b of document.querySelectorAll('dialog .y-boards__new button')) b.click() })
  if (!go) return
  await wait(300)
  await press(p, 'dialog button', 'Kopyala')
  await wait(4000)
}
FLOATS.push(['kopya-senaryo', 'Senaryolar', COPIED(false), 'dialog[open]'], ['kopya-gorev', 'Otomatik görevler', COPIED(false), 'dialog[open]'], ['kopya-tarayici', 'Tarayıcılar', COPIED(false), 'dialog[open]'], ['kopya-sonuc', 'Senaryolar', COPIED(true), 'dialog[open]'])
async function press(p, where, word) {
  const found = await p.evaluateHandle((where, word) => [...document.querySelectorAll(where)].find((b) => b.textContent.trim().startsWith(word)), where, word)
  if (!found.asElement()) throw new Error(`tuş yok: ${word}`)
  await found.asElement().click()
}
async function menu(p) {
  const row = await p.evaluateHandle(() => [...document.querySelectorAll('.y-row')].find((r) => r.textContent.includes('.txt')))
  await row.asElement().click({ button: 'right' })
  await p.waitForSelector('.y-menu')
}
async function search(p) {
  await p.keyboard.down('Control')
  await p.keyboard.press('k')
  await p.keyboard.up('Control')
  await p.waitForSelector('.y-palette li')
}
const say = (p, strip) => p.evaluate((strip) => globalThis.mock({ strip }), strip)

async function floats() {
  const browser = await launch()
  const seen = []
  const one = async ([name, page, open, over]) => {
    const p = await (await browser.createBrowserContext()).newPage()
    await p.setViewport({ width: +width, height: +height, deviceScaleFactor: 1 })
    p.on('pageerror', (e) => console.log('HATA', name, e.message))
    await p.goto(EXAMPLE)
    await p.waitForSelector('.y-panel')
    await search(p)
    await p.type('.y-palette input', page)
    await wait(250)
    await p.keyboard.press('Enter')
    await wait(1200)
    try {
      await open(p)
    } catch (e) {
      console.log('HATA', name, 'açılmadı:', e.message)
      return p.close()
    }
    await wait(1200)
    await p.waitForFunction(() => !document.documentElement.hasAttribute('data-lighting'), { timeout: 20000 }).catch(() => console.log('HATA', 'sahne durulmadı', name))
    const box = await p.evaluate((over) => {
      const e = document.querySelector(over)
      if (!e) return null
      // The plate of an open list is no element: its rows stand for it.
      const all = (e.matches('select') ? [...e.options] : [e]).map((one) => one.getBoundingClientRect())
      return { left: Math.min(...all.map((r) => r.left)), top: Math.min(...all.map((r) => r.top)), right: Math.max(...all.map((r) => r.right)), bottom: Math.max(...all.map((r) => r.bottom)) }
    }, over)
    if (!box) console.log('HATA', name, 'görünmüyor')
    else if (box.left < 0 || box.top < 0 || box.right > +width || box.bottom > +height) console.log('KESİK', name, box)
    const shot = `${name}.png`
    await p.screenshot({ path: join(folder, `${name}-yazili.png`) })
    const texts = (await p.evaluate(words)).filter((t) => box && t.x + t.w > box.left && t.x < box.right && t.y + t.h > box.top && t.y < box.bottom)
    // The page under an open list is not measured, only the list.
    if (over === 'select:open') texts.splice(0, texts.length, ...await p.evaluate(() => [...document.querySelectorAll('select:open option')].map((o) => {
      const g = new OffscreenCanvas(1, 1).getContext('2d')
      const r = o.getBoundingClientRect(), s = getComputedStyle(o)
      return { text: o.text, x: r.x + 10, y: r.y + 8, w: r.width - 40, h: r.height - 16, colour: [...(g.fillStyle = s.color, g.fillRect(0, 0, 1, 1), g.getImageData(0, 0, 1, 1).data)], size: Number.parseFloat(s.fontSize), off: o.disabled, body: 'liste', where: 'option' }
    })))
    // Every stop of the Tab key inside must show where it is.
    const rings = over === 'dialog[open]' ? await p.evaluate((over) => [...document.querySelector(over).querySelectorAll('button:enabled, input:enabled, select:enabled, textarea')].length, over) : 0
    for (let i = 0; i < rings; i++) {
      await p.keyboard.press('Tab')
      const bad = await p.evaluate(() => {
        const e = document.activeElement
        if (!e || e === document.body || e.matches('dialog')) return null
        const drawn = (one) => { const s = getComputedStyle(one); return s.outlineStyle !== 'none' && Number.parseFloat(s.outlineWidth) >= 2 }
        return drawn(e) || (e.nextElementSibling && drawn(e.nextElementSibling)) || (e.parentElement && drawn(e.parentElement)) ? null : `${e.className || e.tagName} ${e.textContent.slice(0, 20)}`
      })
      if (bad) console.log('ODAK GÖRÜNMÜYOR', name, bad)
    }
    const bare = await p.addStyleTag({ content: BARE })
    await wait(500)
    await p.screenshot({ path: join(folder, shot) })
    await bare.evaluate((e) => e.remove())
    seen.push({ name, shot, texts })
    console.log(name, texts.length, 'yazı')
    await p.close()
  }
  try {
    for (const float of FLOATS.filter(([name]) => !asked.length || asked.includes(name))) await one(float)
  } finally { await browser.close() }
  return seen
}

if (what === 'bas') {
  const { bas, places } = await import('./bas.mjs')
  const browser = await launch()
  try {
    await bas({ browser, folder, width: +width, height: +height, base: BASE, pages: places(asked) })
  } finally { await browser.close() }
} else if (what === 'hiz') {
  const { hiz } = await import('./hiz.mjs')
  const browser = await launch()
  try {
    await hiz({ browser, folder, width: +width, height: +height, base: BASE })
  } finally { await browser.close() }
} else if (what === 'kare') await visit(asked.length ? asked : PAGES)
else if (what === 'pencere') writeFileSync(join(folder, 'yazilar.json'), JSON.stringify(await floats()))
else {
  const pages = asked.length ? asked : [...PAGES, 'Tahtalar']
  const thirds = [0, 1, 2].map((n) => pages.filter((_, i) => i % 3 === n))
  const all = (await Promise.all(thirds.map(visit))).flat()
  writeFileSync(join(folder, 'yazilar.json'), JSON.stringify(all))
  console.log(all.length, 'sayfa', all.reduce((n, page) => n + page.texts.length, 0), 'yazı')
}
