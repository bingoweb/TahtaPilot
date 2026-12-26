// How soon the pages open and whether they stay quick; run by bak.mjs hiz.
//   Each page twice: ms from the press to the first picture, and until it is filled.
//   Two lists of 500 rows: the longest stop while they are scrolled and filtered.
//   200 changes of page: what stays in the memory.
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'

/** What the board and the way to it take. */
const LATE = 400
const FILLED = 100
const STOP = 50
const wait = (ms) => new Promise((done) => setTimeout(done, ms))

/** Runs in the page: opens another one by the rail, or an area that opens it, and looks at every picture until it rests. */
async function visit(title, area = title) {
  const { example } = globalThis
  const press = (where, word) => {
    const found = [...document.querySelectorAll(where)].find((b) => b.firstElementChild?.nextSibling?.textContent === word || b.textContent === word)
    found?.click()
    return !!found
  }
  const frame = () => new Promise((done) => requestAnimationFrame(done))
  const looks = []
  const begun = performance.now()
  if (document.querySelector('.y-tree [aria-current="page"]')?.textContent === title) throw new Error(`zaten açık: ${title}`)
  if (!press('.y-tree li button', title) && !press('.y-tree__area', area)) throw new Error(`tuş yok: ${title}`)
  let rests = 0
  while (rests < 300) {
    await frame()
    const main = document.querySelector('.y-main')
    const now = performance.now()
    looks.push({ at: now - begun, waits: !!main.querySelector('.tp-spin'), size: main.querySelectorAll('*').length })
    const last = looks.at(-2)
    rests = example.open || looks.at(-1).size !== last?.size ? 0 : rests + now - begun - last.at
    if (now - begun > 5000) break
  }
  const whole = looks.at(-1).size
  const filled = looks.findIndex((one, i) => looks.slice(i).every((l) => !l.waits && l.size >= whole * 0.95))
  // What a frame finds is on the screen when the next one begins.
  return { first: Math.round(looks[1].at), filled: filled < 0 ? null : Math.round((looks[filled + 1] ?? looks[filled]).at) }
}

/** Every page there is, by the areas of the rail. */
async function titles(p) {
  return p.evaluate(async () => {
    const all = []
    for (const area of document.querySelectorAll('.y-tree__area')) {
      area.click()
      await new Promise((done) => setTimeout(done, 60))
      const inside = [...document.querySelectorAll('.y-tree li button')].map((b) => b.textContent)
      const own = [...area.childNodes].find((n) => n.nodeType === Node.TEXT_NODE)?.textContent ?? ''
      all.push({ area: own, pages: inside.length ? inside : [own] })
    }
    return all
  })
}

async function open(browser, address, width, height) {
  const p = await (await browser.createBrowserContext()).newPage()
  await p.setViewport({ width, height, deviceScaleFactor: 1 })
  p.on('pageerror', (e) => console.log('HATA', e.message))
  p.on('console', (e) => e.type() === 'error' && console.log('HATA', e.text()))
  await p.goto(address)
  await p.waitForSelector('.y-panel')
  await wait(1500)
  return p
}

/** The area opens a page itself: until that one is lit, the next would be measured with it. */
const enter = (p, area) => p.evaluate(async (area) => {
  [...document.querySelectorAll('.y-tree__area')].find((b) => [...b.childNodes].some((n) => n.textContent === area))?.click()
  await new Promise((done) => setTimeout(done, 1000))
}, area)

async function pages(browser, base, width, height) {
  // Its areas are read in a page of their own: here no page may have been open.
  const reader = await open(browser, base, width, height)
  const areas = await titles(reader)
  await reader.close()
  const p = await open(browser, base, width, height)
  await p.evaluate((late) => { globalThis.example.late = late }, LATE)
  const rows = new Map()
  const note = async (turn, name, area) => rows.set(name, { ...rows.get(name), [turn]: await p.evaluate(visit, name, area) })
  // The first time an area opens its first page; the program itself has opened the very first one.
  for (const [i, { area, pages: names }] of areas.entries()) {
    if (i) await note('ilk', names[0], area)
    else rows.set(names[0], {})
    for (const name of names.slice(1)) await note('ilk', name)
  }
  // The second time from another page of the area, or from another area where it has only one.
  for (const { area, pages: names } of areas) {
    if (names.length > 1) await enter(p, area)
    for (const name of names) await note('ikinci', name, area)
  }
  await p.close()
  return rows
}

/** The longest time in which nothing else could be done while `act` ran. */
async function stop(p, act) {
  await p.evaluate(() => {
    globalThis.stops = []
    globalThis.watch = new PerformanceObserver((list) => globalThis.stops.push(...list.getEntries().map((e) => e.duration)))
    globalThis.watch.observe({ type: 'longtask' })
  })
  await act()
  await wait(700)
  return p.evaluate(() => {
    globalThis.watch.disconnect()
    return Math.round(Math.max(0, ...globalThis.stops))
  })
}

async function lists(browser, base, width, height) {
  const out = []
  for (const [area, name, box] of [['Dosyalar', 'Dosyalar', '.y-list'], ['Bakım', 'İşlemler', '.y-body']]) {
    const p = await open(browser, `${base}?cok`, width, height)
    await enter(p, area)
    await p.evaluate(visit, name)
    // A table draws only what is near the view, and says how many there are.
    const count = () => p.evaluate(() => (document.querySelector('.y-main table')?.ariaRowCount ?? 1) - 1 || document.querySelectorAll('.y-row').length)
    await wait(500)
    const rows = await count()
    const scrolled = await stop(p, () => p.evaluate(async (box) => {
      const list = [...document.querySelectorAll(`${box}, ${box} *`)].find((e) => e.scrollHeight > e.clientHeight + 200 && getComputedStyle(e).overflowY !== 'visible') ?? document.querySelector(box)
      for (let i = 0; i < 60; i++) {
        list.scrollTop += 300
        await new Promise((done) => requestAnimationFrame(done))
      }
      if (list.scrollTop < 5000) console.error('kaymadı', list.className)
    }, box))
    let few = rows
    const filtered = await stop(p, async () => {
      await p.click('.y-main input[type="search"]')
      for (const key of ['4', '9', 'Backspace', 'Backspace']) {
        await p.keyboard.press(key)
        await wait(250)
        if (key === '9') few = await count()
      }
    })
    if (few >= rows / 2) console.log('HATA', name, 'süzülmedi', few)
    out.push({ name, rows, scrolled, filtered })
    await p.close()
  }
  return out
}

async function memory(browser, base, width, height) {
  const p = await open(browser, base, width, height)
  const areas = await titles(p)
  const names = areas.flatMap(({ area, pages: inside }) => inside.map((name) => ({ area, name })))
  const session = await p.createCDPSession()
  const read = async () => {
    await wait(800)
    // What the example remembers of every question is not the page's.
    await p.evaluate(() => { globalThis.example.asked.length = 0 })
    for (let i = 0; i < 3; i++) await session.send('HeapProfiler.collectGarbage')
    const { JSHeapUsedSize, Nodes, JSEventListeners } = await p.metrics()
    return { heap: JSHeapUsedSize / 1_048_576, nodes: Nodes, listeners: JSEventListeners }
  }
  const walk = async (times) => {
    for (let i = 0; i < times; i++) {
      const { area, name } = names[i % names.length]
      await p.evaluate(async (area, name) => {
        const by = (where, word) => [...document.querySelectorAll(where)].find((b) => [...b.childNodes].some((n) => n.textContent === word))
        by('.y-tree__area', area)?.click()
        await new Promise((done) => setTimeout(done, 20))
        by('.y-tree li button', name)?.click()
        await new Promise((done) => setTimeout(done, 150))
      }, area, name)
    }
    // Where it is read must be the same page each time.
    await enter(p, names[0].area)
  }
  // The first round fills what is kept.
  await walk(names.length * 2)
  const before = await read()
  await walk(200)
  const after = await read()
  await p.close()
  return { before, after }
}

/** On a second visit the question before a danger comes only after the new answer; over a refused one it never comes. */
async function danger(browser, base, width, height) {
  const p = await open(browser, base, width, height)
  await enter(p, 'Ayarlar')
  await p.evaluate(visit, 'Yazıcı ve Bluetooth')
  await p.evaluate(visit, 'Ses ve ekran')
  const press = (refuse) => p.evaluate(async (refuse) => {
    Object.assign(globalThis.example, { late: 600, refuse })
    const by = (where, word) => [...document.querySelectorAll(where)].find((b) => b.textContent === word)
    by('.y-tree li button', 'Yazıcı ve Bluetooth').click()
    await new Promise((done) => setTimeout(done, 200))
    const key = by('.y-main .y-button--danger', 'Kaldır') ?? by('.y-main .y-button--danger', 'Unut')
    if (!key) throw new Error('eski bilgiyle dolu sayfada tehlikeli tuş yok')
    key.click()
    await new Promise((done) => setTimeout(done, 200))
    const early = !!document.querySelector('dialog[open]')
    await new Promise((done) => setTimeout(done, 1000))
    const late = !!document.querySelector('dialog[open]')
    by('dialog[open] button', 'Vazgeç')?.click()
    Object.assign(globalThis.example, { late: 120, refuse: false })
    by('.y-tree li button', 'Ses ve ekran').click()
    await new Promise((done) => setTimeout(done, 800))
    return { early, late }
  }, refuse)
  const [answered, refused] = [await press(false), await press(true)]
  await p.close()
  return !answered.early && answered.late && !refused.early && !refused.late
}

export async function hiz({ browser, folder, width, height, base }) {
  // One after the other: beside each other they would slow each other down.
  const rows = await pages(browser, base, width, height)
  console.log(`${'Sayfa'.padEnd(24)} ilk: görüntü, dolu   ikinci: görüntü, dolu (ms)`)
  const over = []
  for (const [name, { ilk, ikinci }] of rows) {
    const slow = ikinci.filled === null || ikinci.filled > FILLED
    if (slow) over.push(name)
    console.log(`${slow ? '✗' : '✓'} ${name.padEnd(24)} ${ilk ? `${ilk.first} ${ilk.filled}` : '-'}   ${ikinci.first} ${ikinci.filled}`)
  }
  const long = await lists(browser, base, width, height)
  for (const { name, rows: many, scrolled, filtered } of long) {
    if (many < 500 || scrolled > STOP || filtered > STOP) over.push(`${name} listesi`)
    console.log(`${name}: ${many} satır, en uzun duraklama kaydırırken ${scrolled} ms, süzerken ${filtered} ms`)
  }
  const waits = await danger(browser, base, width, height)
  if (!waits) over.push('tehlikeli soru')
  console.log(`Tehlikeli soru taze yanıtı ${waits ? 'bekliyor, yanıt gelmezse açılmıyor' : 'BEKLEMİYOR'}`)
  const { before, after } = await memory(browser, base, width, height)
  const said = (m) => `${m.heap.toFixed(1)} MB, ${m.nodes} düğüm, ${m.listeners} dinleyici`
  console.log(`200 sayfa değişiminden önce ${said(before)}; sonra ${said(after)}`)
  writeFileSync(join(folder, 'hiz.json'), JSON.stringify({ pages: [...rows], lists: long, before, after }))
  console.log(over.length ? `Sınırın üstünde: ${over.join(', ')}` : `${rows.size} sayfanın hepsi ikinci açılışta ${FILLED} ms içinde dolu`)
}
