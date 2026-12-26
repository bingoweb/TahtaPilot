// Presses everything on the pages of the management screen, with its example data, and says what came of it.
// Every control has the page to itself, newly opened, so that no press is judged by what another one left:
//   olağan  pressed with the mouse; a question is first answered with "Vazgeç", then with yes
//   geç     the answer takes a second and the control is pressed twice in quick succession
//   ret     pressed with the keyboard, and refused
//   bağsız  pressed while the board is away
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const LATE = 1200
const CHANGES = new Set(Object.entries(JSON.parse(readFileSync(new URL('../../../contracts/yonetim-istekler.json', import.meta.url), 'utf8'))).filter(([, r]) => r.changes).map(([name]) => name))
/** What the page tells the window by itself. */
// The preview reads by itself, a moment after a file was chosen.
const TOLD = /^pc\.(ready|page|folder)$|^term\.(size|drawn)$|^files.read$/
/** How many controls of one name are pressed on a page: the rows of a list all do the same. */
const SAME = 2
const DEEP = 3
/** What is written into a field, by its name; the rest gets a word. */
const WORDS = [[/yeniden|parola/i, 'deneme-1234'], [/adresi$|^Adres$/i, '192.168.1.60'], [/IP adresi/, '192.168.1.60/24'], [/Ağ geçidi/, '192.168.1.1'], [/DNS/, '8.8.8.8'], [/site$/i, 'ornek.com'], [/Web adresi|Açılış sayfası|yer iminin adresi/i, 'eba.gov.tr'], [/Belleğin/, 'DENEME'], [/ara$|^Bu klasörde ara/i, 'e'], [/hesap adı|kullanıcı adı/i, 'deneme']]

const wait = (ms) => new Promise((done) => setTimeout(done, ms))

/** In the page: the part that is looked at, what can be pressed there and how it looks. */
function tools() {
  const seen = (e) => { const r = e.getBoundingClientRect(); return r.width > 0 && r.height > 0 && e.checkVisibility({ visibilityProperty: true }) }
  const flat = (text) => (text ?? '').replaceAll(/\s+/g, ' ').trim()
  const root = (frame) => {
    const over = [...document.querySelectorAll('dialog[open], .y-menu')].at(-1)
    return over ? [over] : [...document.querySelectorAll(frame ? '.y-side, .y-prompt, .y-window, .y-messages' : '.y-main')]
  }
  const inFrame = '.y-prompt, .y-messages, .y-hold--away, .y-trace, .xterm'
  const nameOf = (e) => {
    const label = e.closest('label')
    return flat(e.getAttribute('aria-label') || (e.matches('button, [role=option], [role=row]') && e.textContent) || e.title || (label && [...label.childNodes].filter((n) => !(n instanceof Element && n.matches('select'))).map((n) => n.textContent).join(' ')) || e.placeholder || e.className).slice(0, 70)
  }
  const kindOf = (e) => e.matches('select') ? 'liste' : e.matches('input[type=checkbox][role=switch]') ? 'anahtar' : e.matches('input[type=checkbox]') ? 'kutu' : e.matches('input[type=radio]') ? 'seçenek' : e.matches('input[type=range]') ? 'sürgü' : e.matches('input, textarea') ? 'alan' : e.matches('[role=option]') ? 'bulunan' : e.matches('.y-row') ? 'satır' : 'tuş'
  const controls = (frame) => {
    const count = new Map()
    return root(frame).flatMap((r) => [...r.querySelectorAll('button, input, select, textarea, [role=option], .y-row')])
      .filter((e) => seen(e.matches('input[type=checkbox], input[type=radio]') ? e.closest('label') ?? e : e) && (frame || !e.closest(inFrame)))
      .map((e) => {
        const same = `${kindOf(e)} ${nameOf(e)}`
        const n = count.get(same) ?? 0
        count.set(same, n + 1)
        return { e, key: `${same} #${n}`, kind: kindOf(e), name: nameOf(e), n, now: e.matches('[aria-selected=true][role=tab], [aria-current]'), off: e.matches(':disabled') || !!e.closest('[inert]'), stop: e.tabIndex < 0 }
      })
  }
  const find = (key, frame) => controls(frame).find((c) => c.key === key)
  const has = (key, frame) => controls(frame).some((c) => c.key === key)
  /** `own`: also what the pressed control itself shows; a switch turns before anyone answered. */
  const looks = (own = true) => {
    const copy = (e) => {
      const out = []
      for (const one of e.querySelectorAll('*')) {
        if (one.closest('.y-messages, .y-trace, .y-lcd, .y-gauge, .y-load, svg, .xterm, time, .y-processes td')) continue
        const text = [...one.childNodes].filter((n) => n.nodeType === 3).map((n) => n.data).join('')
        out.push(text, (own || one !== globalThis.used) && one.matches('input, select, textarea') ? `${one.value}|${one.checked}` : '', one.disabled ? 'off' : '', ['aria-selected', 'aria-current', 'aria-pressed', 'aria-expanded', 'aria-sort'].map((a) => one.getAttribute(a) ?? '').join(), one.matches('i, li') ? one.className : '')
      }
      return out.join('¦')
    }
    return copy(document.querySelector('.y-app'))
  }
  const said = () => flat([...document.querySelectorAll('.y-messages > *')].map((m) => m.textContent).join(' / '))
  const wrong = () => flat([...document.querySelectorAll('dialog[open] .y-wrong, .y-state p, .y-fleet__result')].map((m) => m.textContent).join(' / '))
  // The same control may have another name by now: "Açık" became "Kapalı".
  const state = (key, frame) => { const c = controls(frame).find((c) => c.e === globalThis.used) ?? (globalThis.used?.isConnected ? undefined : find(key, frame)); return c && (['anahtar', 'kutu', 'seçenek'].includes(c.kind) ? c.e.checked : ['liste', 'sürgü', 'alan'].includes(c.kind) ? c.e.value : c.off ? 'kapalı' : c.name) }
  const question = () => { const d = [...document.querySelectorAll('dialog[open]')].at(-1); return d?.matches('[aria-labelledby=question]') ? flat(d.querySelector('h2').textContent) : '' }
  globalThis.bas = { controls, find, has, looks, said, wrong, state, question, seen, flat }
}

export async function bas({ browser, folder, width, height, pages, base }) {
  const rows = [], faults = []
  const fault = (page, what, why) => { faults.push({ page, what, why }); console.log('SORUN', page, '|', what, '|', why) }

  async function open(page) {
    const p = await (await browser.createBrowserContext()).newPage()
    await p.setViewport({ width, height, deviceScaleFactor: 1 })
    await p.emulateMediaFeatures([{ name: 'prefers-reduced-motion', value: 'reduce' }])
    // The lit panel is a picture behind the page; without it many pages can be open at once.
    await p.evaluateOnNewDocument(() => {
      const own = HTMLCanvasElement.prototype.getContext
      HTMLCanvasElement.prototype.getContext = function (kind, ...rest) { return kind === 'webgl2' ? null : own.call(this, kind, ...rest) }
    })
    await p.evaluateOnNewDocument(tools)
    // What a page asks again every few seconds is not taken for a press.
    await p.evaluateOnNewDocument(() => {
      const own = globalThis.setInterval
      globalThis.setInterval = (run, every, ...rest) => every >= 3000 ? 0 : own(run, every, ...rest)
    })
    p.on('pageerror', (e) => fault(page.title, 'betik hatası', e.message))
    p.on('console', (m) => { if (m.type() === 'error' && !/ekran\.jpg|404/.test(m.text())) fault(page.title, 'konsol hatası', m.text()) })
    return p
  }

  /** The page anew, with everything asked for answered. */
  async function fresh(p, page) {
    await p.goto(`${base}${page.query ?? ''}`, { waitUntil: 'domcontentloaded' })
    await p.waitForSelector('.y-tree button')
    await quiet(p)
    if (!page.frame) {
      await p.evaluate(({ area, title }) => {
        const press = (word) => [...document.querySelectorAll('.y-tree button')].find((b) => bas.flat([...b.childNodes].filter((n) => n.nodeType === 3).map((n) => n.data).join('')) === word)?.click()
        press(area)
        return new Promise((done) => setTimeout(() => { if (title !== area) press(title.replace(" (Windows)", "")); done() }, 60))
      }, page)
      await quiet(p)
    }
  }
  const quiet = (p, most = 12_000) => p.evaluate(async (most) => {
    const from = performance.now()
    let still = 0
    while (still < 4 && performance.now() - from < most) {
      await new Promise((done) => setTimeout(done, 40))
      still = example.open ? 0 : still + 1
    }
  }, most)

  /** Goes to where a control is, through what opens it. */
  async function reach(p, page, path) {
    await fresh(p, page)
    for (const step of path.slice(0, -1)) {
      await use(p, page, step, 'mouse')
      await quiet(p)
    }
    const last = path.at(-1)
    if (last && await p.evaluate(({ last, frame }) => !!bas.find(last.key, frame)?.off || /submit/.test(bas.find(last.key, frame)?.e.type ?? ''), { last, frame: page.frame })) await fill(p, page, last)
  }
  /** Writes into the empty fields beside a control, as someone would who wants to press it. */
  async function fill(p, page, { key }) {
    const fields = await p.evaluate(({ key, frame }) => {
      const e = bas.find(key, frame)?.e
      const around = e?.closest('form, dialog, .y-panel') ?? document.querySelector('.y-main')
      return bas.controls(frame).filter((c) => c.kind === 'alan' && !c.off && !c.e.value && around.contains(c.e)).map(({ key, name, kind }) => ({ key, name, kind }))
    }, { key, frame: page.frame })
    for (const field of fields) await use(p, page, field, 'mouse')
    await wait(60)
  }

  /** What cannot be pressed with a mouse because something lies over it is said. */
  async function use(p, page, { key, write, menu }, how, twice = false) {
    if (write) return void await p.keyboard.type(write)
    if (menu) {
      const at = await p.evaluate((key) => { const r = bas.find(key)?.e.getBoundingClientRect(); return r && [r.x + r.width - 30, r.y + r.height / 2] }, menu)
      return void await p.mouse.click(...at, { button: 'right' })
    }
    const c = await p.evaluate(({ key, frame, how }) => {
      const c = bas.find(key, frame)
      if (!c) return null
      const e = c.e
      globalThis.used = e
      globalThis.others = bas.looks(false)
      const shown = e.matches('input[type=checkbox], input[type=radio]') ? e.closest('label') ?? e : e
      const byKey = how === 'key' || ['sürgü', 'alan', 'liste'].includes(c.kind)
      if (byKey) e.focus()
      // Whoever comes with the Tab key has to see where they are.
      const at = shown.getBoundingClientRect(), under = document.elementFromPoint(at.x + at.width / 2, at.y + at.height / 2)
      const unseen = byKey && document.activeElement === e && !(under && (shown.contains(under) || under.contains(shown)))
      shown.scrollIntoView({ block: 'center' })
      const r = shown.getBoundingClientRect()
      const [x, y] = c.kind === 'satır' ? [r.x + r.width - 30, r.y + r.height / 2] : [r.x + r.width / 2, r.y + r.height / 2]
      const top = document.elementFromPoint(x, y)
      return { unseen, kind: c.kind, name: c.name, type: e.type, off: c.off, x, y, max: e.type === 'range' && +e.value >= +e.max, covered: top && !shown.contains(top) && !top.contains(shown) ? top.className || top.tagName : '', focused: document.activeElement === e }
    }, { key, frame: page.frame, how })
    if (!c) return null
    if (c.unseen) fault(page.title, key, 'odaklanınca görünür yere gelmiyor')
    if (c.covered) fault(page.title, key, `üstü örtülü: ${c.covered}`)
    const again = twice ? 2 : 1
    if (c.kind === 'alan') {
      if (c.type === 'time') await p.evaluate(({ key, frame }) => {
        const { e } = bas.find(key, frame)
        Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(e, '07:35')
        e.dispatchEvent(new Event('input', { bubbles: true }))
        e.dispatchEvent(new Event('change', { bubbles: true }))
      }, { key, frame: page.frame })
      else {
        await p.keyboard.down('Control'); await p.keyboard.press('a'); await p.keyboard.up('Control')
        await p.keyboard.type(WORDS.find(([like]) => like.test(c.name))?.[1] ?? 'Deneme')
      }
    } else if (c.kind === 'sürgü') for (let i = 0; i < again; i++) await p.keyboard.press(c.max ? 'ArrowLeft' : 'ArrowRight')
    else if (c.kind === 'liste') await p.evaluate(({ key, frame }) => {
      const { e } = bas.find(key, frame)
      const at = [...e.options].findIndex((o, i) => i !== e.selectedIndex && !o.disabled && o.value)
      if (at < 0) return
      e.selectedIndex = at
      e.dispatchEvent(new Event('input', { bubbles: true }))
      e.dispatchEvent(new Event('change', { bubbles: true }))
    }, { key, frame: page.frame })
    // Under the mouse it is the chosen one, and Enter does it.
    else if (how === 'key' && c.kind === 'bulunan') { await p.mouse.move(c.x, c.y); await wait(60); await p.keyboard.press('Enter') }
    else if (how === 'key' && c.focused) for (let i = 0; i < again; i++) await p.keyboard.press(c.kind === 'tuş' ? 'Enter' : 'Space')
    // Two presses and not a double click: each stands for itself.
    else for (let i = 0; i < again; i++) await p.mouse.click(c.x, c.y, { delay: 5 })
    return c
  }
  const start = (p) => p.evaluate(() => { example.asked.length = 0; globalThis.used = undefined; globalThis.before = bas.looks() })
  const sent = async (p) => (await p.evaluate(() => example.asked.map((a) => ({ do: a.do, with: a.with })))).filter((a) => !TOLD.test(a.do))
  const changing = (all) => all.filter((a) => CHANGES.has(a.do))
  const say = (all) => all.map((a) => `${a.do} ${JSON.stringify(a.with).slice(0, 160)}`).join(' + ')
  const list = (p, page) => p.evaluate((frame) => bas.controls(frame).map(({ e: _, ...c }) => c), page.frame)

  async function one(p, page, path) {
    const { key, name, kind } = path.at(-1)
    const where = path.map((s) => s.key.replace(/ #0$/, '')).join(' › ')
    const row = { page: page.title, control: where, kind, request: '', result: '' }
    rows.push(row)
    await reach(p, page, path)
    await p.evaluate(() => { globalThis.used = undefined })
    const before = await p.evaluate(({ key, frame }) => ({ state: bas.state(key, frame), off: bas.find(key, frame)?.off, there: bas.has(key, frame), now: bas.find(key, frame)?.now, pressed: !!bas.find(key, frame)?.e.matches('[aria-pressed=true], [aria-sort]:not([aria-sort=none]) *'), single: !!bas.find(key, frame)?.e.matches('select') && bas.find(key, frame).e.options.length < 2 }), { key, frame: page.frame })
    if (!before.there) { row.result = 'bulunamadı'; fault(page.title, where, 'yeniden açılınca bulunamadı'); return [] }
    if (before.now || (kind === 'seçenek' && before.state)) { row.result = 'zaten seçili'; return [] }
    if (before.single) { row.result = 'tek seçenek'; return [] }
    if (before.off) { row.result = 'kapalı'; return [] }
    const had = new Set((await list(p, page)).filter((c) => !c.off).map((c) => c.key))
    await start(p)
    await use(p, page, path.at(-1), 'mouse')
    await quiet(p)
    let question = await p.evaluate(() => bas.question())
    if (question) {
      row.question = question
      await p.evaluate(() => [...document.querySelectorAll('dialog[open]')].at(-1).querySelector('.y-dialog__foot button').click())
      await quiet(p)
      const no = changing(await sent(p))
      // What was found or chosen from a menu went away with it.
      if (!await p.evaluate(({ key, frame }) => bas.has(key, frame), { key, frame: page.frame })) await reach(p, page, path)
      await use(p, page, path.at(-1), 'mouse')
      await quiet(p)
      await p.keyboard.press('Escape')
      await quiet(p)
      if (await p.evaluate(() => bas.question())) fault(page.title, where, 'soru Esc ile kapanmıyor')
      no.push(...changing(await sent(p)))
      if (no.length) fault(page.title, where, `"Vazgeç" ya da Esc yine de gönderdi: ${say(no)}`)
      const back = await p.evaluate(({ key, frame }) => bas.state(key, frame), { key, frame: page.frame })
      if (back !== undefined && back !== before.state) fault(page.title, where, `"Vazgeç"ten sonra ${before.state} yerine ${back}`)
      await reach(p, page, path)
      await start(p)
      await use(p, page, path.at(-1), 'mouse')
      await quiet(p)
      await yes(p)
      await quiet(p)
    }
    // Something may be answered later on, by the board's next word.
    await wait(80)
    const all = await sent(p), did = changing(all)
    const after = await p.evaluate(({ key, frame }) => ({ state: bas.state(key, frame), said: bas.said(), changed: globalThis.before !== bas.looks(), dialog: !!document.querySelector('dialog[open], .y-menu'), title: document.querySelector('.y-main h1')?.textContent ?? '' }), { key, frame: page.frame })
    row.request = say(all)
    row.result = [after.said, after.changed && 'sayfa değişti', after.dialog && 'kutu açıldı'].filter(Boolean).join('; ')
    if (!all.length && !after.changed && !after.said && !after.dialog && before.pressed) row.result = 'zaten seçili'
    else if (!all.length && !after.changed && !after.said && !after.dialog) { row.result = 'HİÇBİR ŞEY OLMADI'; fault(page.title, where, 'basınca hiçbir şey olmuyor') }
    if (!row.question && did.length !== new Set(did.map((d) => JSON.stringify(d))).size) fault(page.title, where, `tek basış iki kez gönderdi: ${say(did)}`)
    if (did.length && !after.said && !after.changed && !did.every((d) => d.do.startsWith('pc.') || d.do.startsWith('term.'))) fault(page.title, where, `gönderdi ama sayfada bir şey değişmedi: ${say(did)}`)
    const opened = did.length ? [] : (await list(p, page)).filter((c) => !c.off && !had.has(c.key) && c.kind !== 'bulunan')
    if (after.dialog && !did.length) {
      // In a search with something in it the first Esc only empties it.
      const twice = await p.evaluate(() => document.activeElement?.type === 'search' && !!document.activeElement.value)
      await p.keyboard.press('Escape')
      if (twice) await p.keyboard.press('Escape')
      await quiet(p)
      // A text that is not saved yet is asked about.
      if (await p.evaluate(() => !bas.question() && !!document.querySelector('dialog[open], .y-menu'))) fault(page.title, where, 'açılan kutu Esc ile kapanmıyor')
    }
    const samePlace = page.frame || after.title === page.heading || after.dialog
    if (all.some((a) => !a.do.startsWith('term.') && !/^pc\.(small|large|close|full|retry|upload|download|strip|boards\.(open|upload))$/.test(a.do)) && did.length) {
      await late(p, page, path, where, before)
      await refused(p, page, path, where, before)
    }
    return path.length < DEEP && samePlace ? opened.map((c) => [...path, c]) : []
  }
  const yes = (p, how = 'mouse') => p.evaluate((how) => {
    if (!bas.question()) return
    const b = [...[...document.querySelectorAll('dialog[open]')].at(-1).querySelectorAll('.y-dialog__foot button')].at(-1)
    b.click()
    if (how === 'twice') b.click()
  }, how)

  async function late(p, page, path, where, before) {
    const { key, kind } = path.at(-1)
    await reach(p, page, path)
    await p.evaluate((late) => { example.late = late }, LATE)
    await start(p)
    await use(p, page, path.at(-1), 'mouse', kind !== 'liste')
    await wait(60)
    if (await p.evaluate(() => !!bas.question())) await yes(p, 'twice')
    await wait(650)
    const mid = await p.evaluate(({ key, frame }) => ({ shown: globalThis.others !== bas.looks(false) || bas.said() !== '', open: example.open, state: bas.state(key, frame), foot: bas.flat(document.querySelector('.y-trace')?.textContent) }), { key, frame: page.frame })
    if (mid.open && !mid.shown) fault(page.title, where, 'beklerken hiçbir şey görünmüyor')
    // Reads that follow one another are waited for too.
    await quiet(p, LATE * 6)
    const did = changing(await sent(p))
    const count = new Map()
    for (const d of did) count.set(JSON.stringify(d), (count.get(JSON.stringify(d)) ?? 0) + 1)
    for (const [d, n] of count) if (n > 1) fault(page.title, where, `iki hızlı basış ${n} kez gönderdi: ${d.slice(0, 120)}`)
    // Switched there and back: the page has to show what was sent last.
    if (kind === 'anahtar' && did.length) {
      const end = await p.evaluate(({ key, frame }) => bas.state(key, frame), { key, frame: page.frame })
      const flips = did.filter((d) => d.do === did[0].do).length
      if (end !== undefined && end !== (flips % 2 ? !before.state : before.state)) fault(page.title, where, `${flips} kez değişti, ${before.state} iken ${end} görünüyor`)
    }
  }

  async function refused(p, page, path, where, before) {
    const { key, kind } = path.at(-1)
    await reach(p, page, path)
    // What the page reads again after a refusal is answered: else its error would be taken for the sentence.
    await p.evaluate((changes) => { example.spare = [...new Set(example.asked.map((a) => a.do))].filter((name) => !changes.includes(name)); example.refuse = 'press' }, [...CHANGES])
    await start(p)
    const used = await use(p, page, path.at(-1), 'key')
    if (used && !used.focused && !['bulunan', 'satır'].includes(kind)) fault(page.title, where, 'klavye odağı almıyor')
    await wait(60)
    await yes(p)
    await quiet(p)
    const all = await sent(p), did = changing(all)
    // Where something is asked before it is done, that was refused already.
    if (!all.length) fault(page.title, where, 'klavyeyle gönderilmedi')
    await p.evaluate(() => { example.refuse = false })
    const end = await p.evaluate(({ key, frame }) => ({ said: bas.said(), wrong: bas.wrong(), state: bas.state(key, frame) }), { key, frame: page.frame })
    if (all.length && !/tamamlanamadı/i.test(`${end.said} ${end.wrong}`)) fault(page.title, where, `reddedilince söylenmiyor: "${end.said || end.wrong}"`)
    if (['anahtar', 'kutu', 'seçenek', 'sürgü', 'liste'].includes(kind) && end.state !== undefined && end.state !== before.state) fault(page.title, where, `reddedilince ${before.state} yerine ${end.state} görünüyor`)
  }

  /** With the board away: what can still be pressed says why, or asks nothing of the board. */
  async function away(p, page) {
    await fresh(p, page)
    await p.evaluate(() => globalThis.mock({ down: 'Tahta yanıt vermiyor.', link: 'down' }))
    await quiet(p)
    const all = (await list(p, page)).filter((c) => !c.off && c.n < SAME && !['alan', 'bulunan'].includes(c.kind))
    let pressed = 0
    for (const c of all) {
      if (!await p.evaluate(({ key, frame }) => { const c = bas.find(key, frame); return !!c && !c.off }, { key: c.key, frame: page.frame })) {
        await fresh(p, page)
        await p.evaluate(() => globalThis.mock({ down: 'Tahta yanıt vermiyor.', link: 'down' }))
        await quiet(p)
      }
      await start(p)
      const old = await p.evaluate(({ key, frame }) => bas.state(key, frame), { key: c.key, frame: page.frame })
      if (!await use(p, page, c, 'mouse')) continue
      await wait(60)
      await yes(p)
      await quiet(p)
      pressed += 1
      const did = changing(await sent(p)).filter((d) => !d.do.startsWith('pc.') && !d.do.startsWith('term.'))
      const end = await p.evaluate(({ key, frame }) => ({ said: bas.said(), wrong: bas.wrong(), state: bas.state(key, frame) }), { key: c.key, frame: page.frame })
      if (did.length && !/bağlı değilsiniz/i.test(`${end.said} ${end.wrong}`)) fault(page.title, c.key, `bağlantı yokken gönderdi ve söylemedi: "${end.said}"`)
      if (did.length && ['anahtar', 'seçenek', 'sürgü', 'liste'].includes(c.kind) && end.state !== undefined && end.state !== old) fault(page.title, c.key, `bağlantı yokken ${old} yerine ${end.state} görünüyor`)
      await p.evaluate(() => { for (const d of document.querySelectorAll('dialog[open]')) d.close(); [...document.querySelectorAll('.y-messages button')].find((b) => b.textContent === 'Kapat')?.click() })
    }
    rows.push({ page: page.title, control: 'bağlantı yokken', kind: 'hepsi', request: '', result: `${pressed} denetime basıldı` })
  }

  async function whole(page) {
    const from = performance.now()
    const p = await open(page)
    try {
      await fresh(p, page)
      page.heading = await p.evaluate(() => document.querySelector('.y-main h1')?.textContent ?? '')
      const first = await list(p, page)
      const pressed = new Map()
      const waits = first.map((c) => [c])
      for (const at of page.menus ?? []) waits.push(...await at(p, page, { fresh, list, use, quiet }))
      let left = 0
      while (waits.length) {
        const path = waits.shift()
        const c = path.at(-1)
        const same = `${c.kind} ${c.kind === 'satır' || c.kind === 'kutu' ? '' : c.name}`
        // What was closed at first is pressed when something has opened it.
        const done = pressed.get(same) ?? 0
        if (done >= SAME) { left += 1; continue }
        if (!(c.off && path.length === 1)) pressed.set(same, done + 1)
        try {
          waits.push(...await one(p, page, path))
        } catch (e) { fault(page.title, path.map((s) => s.key).join(' › '), `denenemedi: ${e.message.split('\n')[0]}`) }
      }
      await away(p, page)
      console.log(`${page.title}: ${rows.filter((r) => r.page === page.title).length} satır, ${left} benzeri atlandı, ${Math.round((performance.now() - from) / 1000)} sn`)
    } finally { await p.browserContext().close() }
  }

  const waits = [...pages]
  await Promise.all(Array.from({ length: 6 }, async () => { while (waits.length) await whole(waits.shift()) }))
  const order = new Map(pages.map((page, i) => [page.title, i]))
  for (const all of [rows, faults]) all.sort((a, b) => order.get(a.page) - order.get(b.page))
  const cell = (text) => String(text ?? '').replaceAll('|', '¦').replaceAll('\n', ' ')
  const table = ['| Sayfa | Denetim | Soru | İstek | Sonuç |', '|---|---|---|---|---|', ...rows.map((r) => `| ${[r.page, r.control, r.question, r.request, r.result].map(cell).join(' | ')} |`)]
  writeFileSync(join(folder, 'denetimler.md'), `${table.join('\n')}\n\n${faults.map((f) => `- ${f.page} | ${f.what}: ${f.why}`).join('\n')}\n`)
  writeFileSync(join(folder, 'denetimler.json'), JSON.stringify({ rows, faults }, null, 1))
  const count = (what) => rows.filter(what).length
  console.log(`${rows.length} satır: ${count((r) => r.request && r.kind !== 'hepsi')} istek gönderen, ${count((r) => r.question)} soru soran, ${count((r) => r.result === 'kapalı')} kapalı; ${faults.length} sorun`)
}

const AREAS = { 'Genel': ['Genel bakış', 'Bütün tahtalar'], 'Dosyalar': ['Dosyalar'], 'Programlar': ['Kur ve kaldır', 'Güncellemeler', 'Açılış programları'], 'Görevler': ['Senaryolar', 'Otomatik görevler', 'Zamanlanmış görevler'], 'Ayarlar': ['Ses ve ekran', 'Görünüm', 'Yazıcı ve Bluetooth', 'Kullanıcılar', 'Kilit ve güç', 'İleri ayarlar', 'Sistem ve saat'], 'Ağ': ['Bağlantılar', 'Tarayıcılar', 'Güvenlik duvarı'], 'Bakım': ['Sağlık ve donanım', 'Olaylar', 'Depolama', 'İşlemler', 'Hizmetler', 'Günlükler'], 'Terminal': ['Terminal'] }
/** The menu of the right mouse button, on a folder and on a file. */
async function fileMenu(p, page, { fresh, list, use, quiet }) {
  await fresh(p, page)
  const all = (await list(p, page)).filter((c) => c.kind === 'satır')
  const paths = []
  for (const row of [all.at(0), all.at(-1)]) {
    const step = { key: `sağ tuş: ${row.name}`, menu: row.key }
    await fresh(p, page)
    await use(p, page, step, 'mouse')
    await quiet(p)
    paths.push(...(await list(p, page)).filter((c) => c.kind === 'tuş').map((c) => [step, { ...c, key: c.key }]))
  }
  return paths
}
const TYPED = ['canlı ekran', 'kilitle', 'dosya gönder', 'klasör gönder', 'mesaj göster', 'web sayfası aç', 'ekran görüntüsü', 'yeniden başlat', 'temizliği', 'derse başla', 'tahta değiştir', 'gimp', 'hizmetler', 'eba.gov.tr', '>ls', 'Merhaba çocuklar']
/** What the command line finds first for these. */
async function commands(p, page, { fresh, list, use, quiet }) {
  await fresh(p, page)
  const line = (await list(p, page)).find((c) => c.name.includes('komut arayın'))
  const paths = []
  for (const write of TYPED) {
    await fresh(p, page)
    await use(p, page, line, 'mouse')
    await quiet(p)
    await use(p, page, { write }, 'mouse')
    await quiet(p)
    const first = (await list(p, page)).find((c) => c.kind === 'bulunan')
    if (!first) throw new Error(`arama "${write}" için bir şey bulmuyor`)
    paths.push([line, { key: `“${write}”`, write }, first])
  }
  return paths
}

/** Every page, those only a Windows board has, and what stands around them. */
export function places(asked) {
  const all = Object.entries(AREAS).flatMap(([area, titles]) => titles.map((title) => ({ title, area, menus: title === 'Dosyalar' ? [fileMenu] : [] })))
  const windows = ['İleri ayarlar', 'Windows ayrıntıları'].map((title) => ({ title: `${title} (Windows)`, area: 'Ayarlar', query: '?windows' }))
  return [...all, ...windows, { title: 'Çerçeve', frame: true, menus: [commands] }].filter(({ title }) => !asked.length || asked.includes(title))
}
