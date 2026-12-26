// The panel is a real scene, lit while the program runs. Every part the page lays out (a case, a key, a well, a
// fader) is a raised or sunk shape of a scanned material (parcalar.ts), lit in isik.ts. The page keeps the words,
// digits and icons, and lies on top. A dialog or a menu has a scene of its own under its words.
import { ABOVE, HIDDEN, collect, rebuilt } from './parcalar.ts'
import { type Sheet, light } from './isik.ts'
import { wheel } from './kaydir.ts'

/** A long page lies on sheets of this height; each is lit before it comes into view. */
const TILE = 640
/** Round a sheet as far as a lamp reaches. */
const PAD = 64

/** Puts the scene behind the page. Without WebGL 2 the page keeps its drawn look. */
export async function install(): Promise<void> {
  const lit = await light(), base = lit?.sheet()
  if (!lit || !base) return
  const root = document.documentElement
  document.body.prepend(base.canvas)
  const style = document.createElement('style')
  style.textContent = HIDDEN
  document.head.append(style)
  root.classList.add('is-real')

  let waiting = false, lost = false, working = false
  const ask = (): void => {
    if (waiting) return
    waiting = true
    requestAnimationFrame(tick)
  }
  const develop = (): void => {
    working = !lost && lit.work()
    root.toggleAttribute('data-lighting', working)
    if (working) requestAnimationFrame(develop)
  }
  const roll = wheel(ask)
  let moving = false
  // A window pulled by its edge is lit anew at every step; one step alone (made full size) is lit fine at once.
  let coarse = false, sized = -1e4, rest: ReturnType<typeof setTimeout> | undefined

  // The page's own ground: it lies inside what scrolls, so the browser moves it together with the words.
  let page: { body: HTMLElement, ground: HTMLElement, tiles: Map<number, Sheet> } | undefined
  const leavePage = (): void => {
    for (const tile of page?.tiles.values() ?? []) tile.drop()
    page?.ground.remove()
    page = undefined
  }
  const layPage = (): boolean => {
    const body = document.querySelector<HTMLElement>('.y-body')
    if (page && page.body !== body) leavePage()
    if (!body?.clientWidth) return false
    if (!page) {
      const ground = document.createElement('div')
      ground.className = 'y-ground'
      ground.setAttribute('aria-hidden', 'true')
      body.append(ground)
      page = { body, ground, tiles: new Map() }
    }
    // The slot of the scroll bar is there only when there is something to scroll.
    const head = document.querySelector<HTMLElement>('.y-head'), slot = `${head ? head.offsetWidth - head.clientWidth : 0}px`
    if (root.style.getPropertyValue('--slot') !== slot) root.style.setProperty('--slot', slot)
    const { ground, tiles } = page, { left, top } = body.getBoundingClientRect(), at = body.scrollTop, view = body.clientHeight
    // How long the page is without its ground.
    let end = 0
    for (const e of body.children) if (e !== ground) end = Math.max(end, e.getBoundingClientRect().bottom - top + at)
    const tall = Math.max(view, Math.ceil(end + (Number.parseFloat(getComputedStyle(body).paddingBottom) || 0))), wide = body.clientWidth
    body.toggleAttribute('data-long', tall > view)
    if (ground.style.height !== `${tall}px`) ground.style.height = `${tall}px`
    const { parts, busy } = collect(undefined, body)
    for (const [i, tile] of tiles) if (i * TILE >= tall || (i + 1) * TILE < at - 2 * view - TILE || i * TILE > at + 3 * view + TILE) { tile.drop(); tiles.delete(i) }
    for (let i = Math.max(0, Math.floor((at - view) / TILE)); i * TILE < Math.min(tall, at + 2 * view); i++) {
      let tile = tiles.get(i)
      const y0 = i * TILE, height = Math.min(TILE, tall - y0)
      if (!tile) {
        tile = lit.sheet()
        if (!tile) break
        tile.canvas.style.top = `${y0}px`
        ground.append(tile.canvas)
        tiles.set(i, tile)
      }
      const own = parts.filter((s) => s.y - s.h - PAD < y0 + height && s.y + 2 * s.h + PAD > y0)
        .map((s) => ({ ...s, y: s.y - y0, anchorY: s.anchorY - y0, aboutY: s.aboutY - y0, clip: [s.clip[0], s.clip[1] - y0, s.clip[2], s.clip[3] - y0] as typeof s.clip }))
      tile.lay(own, { width: wide, height, pad: PAD, x: left, y: top + y0, across: innerWidth, down: innerHeight, long: true, seen: y0 < at + view && y0 + height > at, coarse }, moving)
      if (tile.canvas.style.width !== `${wide}px`) tile.canvas.style.width = `${wide}px`
      if (tile.canvas.style.height !== `${height}px`) tile.canvas.style.height = `${height}px`
    }
    return busy
  }

  // Whatever floats over the page has a sheet of its own; a question can lie over a dialog, so there may be two.
  const above = new Map<HTMLElement, Sheet>()
  const leave = (host: HTMLElement): void => { above.get(host)?.drop(); above.delete(host) }
  const layAbove = (): boolean => {
    const hosts = [...document.querySelectorAll<HTMLElement>(ABOVE)].filter((e) => (!(e instanceof HTMLDialogElement) || e.open) && e.clientWidth > 0)
    let any = false
    for (const host of above.keys()) if (!hosts.includes(host)) leave(host)
    for (const host of hosts) {
      let own = above.get(host)
      if (!own) {
        own = lit.sheet()
        if (!own) break
        host.append(own.canvas)
        above.set(host, own)
      }
      const { parts, busy } = collect(host), width = host.clientWidth, height = host.clientHeight
      own.lay(parts, { width, height, pad: 0, x: 0, y: 0, across: width, down: height, long: false, seen: true, coarse }, moving)
      any ||= busy
    }
    return any
  }

  const tick = (): void => {
    waiting = false
    // First what the wheel moves goes on, then its scene is laid out: both are seen in the same frame.
    moving = roll()
    if (lost) {
      if (moving) ask()
      return
    }
    const { parts, busy } = collect()
    base.lay(parts, { width: innerWidth, height: innerHeight, pad: 0, x: 0, y: 0, across: innerWidth, down: innerHeight, long: false, seen: true, coarse }, moving)
    const more = [busy, layPage(), layAbove()].includes(true)
    if (more || moving) ask()
    if (!working) develop()
  }
  globalThis.addEventListener('resize', () => {
    const now = performance.now()
    coarse ||= now - sized < 500
    sized = now
    clearTimeout(rest)
    rest = setTimeout(() => { coarse = false; ask() }, 350)
  })
  new MutationObserver((records) => {
    rebuilt(records)
    ask()
  }).observe(document.body, { subtree: true, childList: true, characterData: true, attributes: true })
  new ResizeObserver(ask).observe(root)
  for (const event of ['scroll', 'input', 'change', 'pointerdown', 'pointerup', 'pointercancel', 'pointerover', 'pointerout', 'keydown', 'keyup', 'transitionend', 'animationend', 'resize', 'focusin', 'focusout']) {
    globalThis.addEventListener(event, ask, { capture: true, passive: true })
  }
  // The card can take the scene away (a new driver, a wake from sleep): the drawn machine comes back until it returns.
  lit.card.addEventListener('webglcontextlost', (e) => {
    e.preventDefault()
    lost = true
    base.canvas.style.display = 'none'
    style.remove()
    leavePage()
    for (const host of above.keys()) leave(host)
    root.classList.remove('is-real')
  })
  lit.card.addEventListener('webglcontextrestored', () => globalThis.location.reload())
  void document.fonts.ready.then(ask)
  setInterval(ask, 700)
  ask()
}
