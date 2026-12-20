// What the page lays out, as shapes of the scene: where each stands, how high, of what material.
export interface Shape {
  x: number, y: number, w: number, h: number
  radius: number, bevel: number, height: number
  /** A scanned material, or -1 for one colour. */
  scan: number
  colour: [number, number, number]
  rough: number, metal: number, coat: number, glow: number, tile: number
  clip: [number, number, number, number]
  anchorX: number, anchorY: number
}

const WOOD = 0, LEATHER = 1, BLACK_LEATHER = 2, METAL = 3, BAKELITE = 4, PLAIN = -1
/** Page pixels one tile of each scan covers: the grain's true size. */
const TILE = [640, 420, 420, 300, 320]

const PLATE = '.y-panel, .y-alert, .y-files, .y-health'
const KEY = '.y-button:not(.y-button--plain, .y-button--main), .y-acts-row button, .y-scene-buttons button, .y-link-state button, select.y-field, .y-tabs button[aria-selected="true"], .y-window button, .y-ready'
const MAIN_KEY = '.y-button--main'
const WELL = '.y-prompt > button, .y-tree li [aria-current="page"], input.y-field, textarea.y-field, .y-search input, .y-count, .y-tag, .y-tabs, .y-scene-buttons .tp-icon, .y-alert > .tp-icon, kbd'
const GLASS = '.y-glass, .y-readout, .y-trace > div + div, .y-terminal__box'
const LAMP = '.y-tree__area, .y-acts-row button, .y-tag, .y-link-state i'
const SCROLLS = '.y-body, .y-tree, .y-places, .y-list, .y-preview, .y-thumbs'
const ABOVE = 'dialog, .y-menu'

/** The page's own paint for what the scene now makes. */
export const HIDDEN = `
html.is-real body, html.is-real :is(.y-side, .y-tree button, .y-brand, .y-main, .y-prompt, ${PLATE}, ${KEY}, ${MAIN_KEY}, ${WELL}, ${GLASS}, .y-picture, .y-switch span, .y-prompt p b):not(:is(${ABOVE}) *) { background: none !important; box-shadow: none !important; border-color: transparent !important; border-image: none !important; animation: none !important; transform: none !important; filter: none !important; }
html.is-real :is(.y-tree__area, .y-tag, .y-panel__head h2)::before, html.is-real .y-acts-row button::after, html.is-real .y-brand::before, html.is-real .y-brand::after, html.is-real .y-switch span::after { visibility: hidden !important; }
html.is-real .y-link-state i { background: none !important; box-shadow: none !important; }
html.is-real input[type='range']:not(:is(${ABOVE}) *) { background: none !important; }
html.is-real input[type='range']:not(:is(${ABOVE}) *)::-webkit-slider-thumb { background: none !important; box-shadow: none !important; }
.y-relief { position: fixed; inset: 0; z-index: 0; width: 100%; height: 100%; pointer-events: none; }
html.is-real .y-app { position: relative; z-index: 1; }
`

const eased = new WeakMap<Element, Map<string, number>>()
let busy = false
/** A value that goes to its place over a few frames: a key's travel, a cap's slide. */
const still = globalThis.matchMedia('(prefers-reduced-motion: reduce)')
function ease(e: Element, name: string, to: number, rate = 0.34): number {
  if (still.matches) return to
  let own = eased.get(e)
  if (!own) eased.set(e, own = new Map())
  const from = own.get(name)
  if (from === undefined) { own.set(name, to); return to }
  const next = Math.abs(to - from) < 0.02 ? to : from + (to - from) * rate
  own.set(name, next)
  if (next !== to) busy = true
  return next
}

const NO_CLIP: Shape['clip'] = [-1e5, -1e5, 1e5, 1e5]
function clipOf(e: Element): Shape['clip'] | undefined {
  let clip = NO_CLIP
  for (let box = e.parentElement?.closest(SCROLLS); box; box = box.parentElement?.closest(SCROLLS)) {
    const r = box.getBoundingClientRect()
    clip = [Math.max(clip[0], r.left), Math.max(clip[1], r.top), Math.min(clip[2], r.right), Math.min(clip[3], r.bottom)]
  }
  return clip
}

interface Box { x: number, y: number, w: number, h: number }
const LAMPS: Record<string, [[number, number, number], number]> = {
  off: [[0.13, 0.11, 0.1], 0], green: [[0.14, 0.7, 0.36], 0.3], amber: [[0.9, 0.5, 0.1], 0.32], red: [[0.85, 0.16, 0.12], 0.32], white: [[0.95, 0.92, 0.84], 0.3],
}

export function collect(): { parts: Shape[], busy: boolean } {
  busy = false
  const parts: Shape[] = []
  let clip = NO_CLIP
  const add = (b: Box, height: number, scan: number, more: Partial<Shape> = {}): void => {
    if (b.w <= 0 || b.h <= 0 || b.x > clip[2] || b.y > clip[3] || b.x + b.w < clip[0] || b.y + b.h < clip[1]) return
    parts.push({ ...b, radius: 0, bevel: 1.2, height, scan, colour: [1, 1, 1], rough: 0, metal: 0, coat: 0, glow: 0, tile: TILE[scan] ?? 1, clip, anchorX: b.x, anchorY: b.y, ...more })
  }
  const plain = (b: Box, height: number, colour: Shape['colour'], more: Partial<Shape> = {}): void => add(b, height, PLAIN, { colour, rough: 0.5, ...more })
  const disc = (x: number, y: number, r: number): Box => ({ x: x - r, y: y - r, w: 2 * r, h: 2 * r })
  const screw = (x: number, y: number, base: number): void => {
    add(disc(x, y, 3.2), base + 1.3, METAL, { radius: 3.2, bevel: 1.6, metal: 1, anchorX: x * 7, anchorY: y * 3 })
    plain({ x: x - 2.4, y: y - 0.5, w: 4.8, h: 1 }, base + 0.4, [0.03, 0.03, 0.03], { bevel: 0.5 })
  }
  const each = (selector: string, make: (e: HTMLElement, r: DOMRect, base: number) => void): void => {
    for (const e of document.querySelectorAll<HTMLElement>(selector)) {
      if (e.closest(ABOVE)) continue
      const r = e.getBoundingClientRect()
      if (!r.width || !r.height || !e.checkVisibility({ opacityProperty: true, visibilityProperty: true })) continue
      clip = clipOf(e) ?? NO_CLIP
      make(e, r, e.closest(PLATE) ? 5 : e.closest('.y-side') ? 1.2 : 0)
    }
    clip = NO_CLIP
  }
  const box = (r: DOMRect, grow = 0): Box => ({ x: r.left - grow, y: r.top - grow, w: r.width + 2 * grow, h: r.height + 2 * grow })
  const round = (e: Element): number => Number.parseFloat(getComputedStyle(e).borderTopLeftRadius) || 0

  // The body: brown leather; the rack at the left: black leather behind a chrome strip.
  add({ x: 0, y: 0, w: innerWidth, h: innerHeight }, 0, LEATHER)
  each('.y-side', (_, r) => {
    add(box(r), 1.2, BLACK_LEATHER, { bevel: 1, anchorX: 0, anchorY: 0 })
    add({ x: r.right - 1.5, y: r.top, w: 3, h: r.height }, 2.2, METAL, { metal: 1, bevel: 1.2, radius: 1.5 })
  })
  // The nameplate: ivory enamel in a chrome frame, held by two screws.
  each('.y-brand', (_, r) => {
    add(box(r), 6.2, METAL, { metal: 1, radius: 5, bevel: 1.6 })
    plain(box(r, -3), 6.9, [0.93, 0.885, 0.77], { radius: 3, bevel: 0.9, rough: 0.22, coat: 1 })
    if (r.width > 120) for (const x of [r.left + 10, r.right - 10]) screw(x, r.top + r.height / 2, 6.9)
  })
  // Plates of lacquered walnut, each cut from another part of the sheet, screwed down at the corners.
  let sheet = 0
  each(PLATE, (_, r) => {
    sheet += 1
    add(box(r), 5, WOOD, { radius: 4, bevel: 1.5, coat: 1, rough: -0.06, colour: [0.5, 0.44, 0.4], anchorX: r.left - sheet * 173, anchorY: r.top - sheet * 291 })
    if (r.width > 90 && r.height > 60) for (const x of [r.left + 9, r.right - 9]) for (const y of [r.top + 9, r.bottom - 9]) screw(x, y, 5)
  })
  // Labels are black engraved plates, as on a switchboard: a module's name pinned at both ends,
  // and one beside each row for what the row is about.
  const label = (r: DOMRect, base: number): void => plain(box(r), base + 1, [0.05, 0.048, 0.05], { radius: 2.5, bevel: 1, rough: 0.3, coat: 0.3 })
  each('.y-panel__head h2', (_, r, base) => {
    label(r, base)
    for (const x of [r.left + 5, r.right - 5]) add(disc(x, r.top + r.height / 2, 1.4), base + 1.8, METAL, { radius: 1.4, bevel: 1.1, metal: 1 })
  })
  each('.y-rows__text', (_, r, base) => label(r, base))
  // What is only read (an address, a name) is on a black engraved plate let into the wood.
  each('.y-facts', (_, r, base) => plain(box(r), base - 1.5, [0.028, 0.027, 0.03], { radius: 3, bevel: 1.1, rough: 0.34, coat: 0.25 }))
  each(WELL, (e, r, base) => plain(box(r), base - 2.4, [0.035, 0.03, 0.027], { radius: Math.max(round(e), 2), bevel: 1.3, rough: 0.6 }))
  each(GLASS, (e, r, base) => plain(box(r), base - 2.6, [0.012, 0.013, 0.015], { radius: Math.max(round(e), 2), bevel: 1.4, rough: 0.05, coat: 1 }))
  each('.y-picture', (_, r, base) => plain(box(r, 5), base - 2.6, [0.012, 0.012, 0.012], { radius: 5, bevel: 1.4, rough: 0.3 }))
  // Keys of black bakelite: a pressed one sits lower, a dead one is flush and dull.
  each(KEY, (e, r, base) => {
    const dead = (e as HTMLButtonElement).disabled === true
    const up = ease(e, 'up', dead ? 1.4 : e.matches(':active') ? 1 : 4.2)
    const lift = ease(e, 'lift', dead ? 0.72 : e.matches(':hover') ? 1.35 : 1, 0.25)
    add(box(r), base + up, BAKELITE, { radius: Math.max(round(e), 3), bevel: 1.7, coat: dead ? 0 : 0.55, rough: dead ? 0.2 : -0.1, colour: [lift, lift, lift], anchorX: r.left * 3, anchorY: r.top * 5 })
  })
  // The rack's keys, one for each area: the one that is open stays down.
  each('.y-tree__area', (e, r, base) => {
    const open = e.matches('[aria-current="page"], [aria-expanded="true"]')
    const up = ease(e, 'up', e.matches(':active') ? 0.8 : open ? 1.3 : 3.8)
    const lift = ease(e, 'lift', e.matches(':hover') && !open ? 1.4 : open ? 0.8 : 1.05, 0.25)
    add(box(r), base + up, BAKELITE, { radius: 4, bevel: 1.7, coat: 0.6, rough: -0.1, colour: [lift, lift, lift], anchorX: r.left * 3, anchorY: r.top * 5 })
  })
  each(MAIN_KEY, (e, r, base) => {
    const dead = (e as HTMLButtonElement).disabled === true
    const up = ease(e, 'up', dead ? 1.4 : e.matches(':active') ? 1 : 4.2)
    plain(box(r), base + up, dead ? [0.3, 0.24, 0.16] : [0.96, 0.64, 0.2], { radius: Math.max(round(e), 3), bevel: 1.7, coat: 0.6, rough: 0.3, glow: dead ? 0 : e.matches(':hover') ? 0.3 : 0.2 })
  })
  // A fader: a groove, lit up to a metal cap.
  each('input[type="range"]', (e, r, base) => {
    const input = e as HTMLInputElement
    const part = (Number(input.value) - Number(input.min)) / ((Number(input.max) - Number(input.min)) || 1)
    const y = r.top + r.height / 2, x = r.left + 9 + part * (r.width - 18)
    plain({ x: r.left + 2, y: y - 3, w: r.width - 4, h: 6 }, base - 2.6, [0.02, 0.018, 0.016], { radius: 3, bevel: 1.2 })
    plain({ x: r.left + 4, y: y - 1, w: Math.max(0, x - r.left - 4), h: 2 }, base - 2.2, [1, 0.62, 0.16], { glow: 0.6, bevel: 0.6 })
    const held = ease(e, 'held', e.matches(':active') ? 7.5 : 9)
    add({ x: x - 8, y: y - 15, w: 16, h: 30 }, base + held, METAL, { metal: 1, radius: 2.5, bevel: 2.2, anchorX: x, anchorY: y })
    plain({ x: x - 8, y: y - 0.75, w: 16, h: 1.5 }, base + held - 1.2, [0.05, 0.04, 0.03], { bevel: 0.6 })
  })
  // A rocker: a slot, green when on, and a metal cap thrown across it.
  each('.y-switch span', (e, r, base) => {
    const on = (e.previousElementSibling as HTMLInputElement | null)?.checked ?? false
    const at = ease(e, 'at', on ? 1 : 0, 0.3), cap = r.width * 0.5
    plain(box(r), base - 2.6, [0.02, 0.018, 0.016], { radius: 3, bevel: 1.3 })
    if (at > 0.02) plain({ x: r.left + 3, y: r.top + 3, w: (r.width - cap) * at, h: r.height - 6 }, base - 2.2, [0.12, 0.62, 0.32], { glow: 0.22 * at, radius: 2, bevel: 0.6 })
    const x = r.left + at * (r.width - cap)
    add({ x, y: r.top - 2, w: cap, h: r.height + 4 }, base + 7, METAL, { metal: 1, radius: 2.5, bevel: 2, anchorX: r.left, anchorY: r.top })
    for (const dx of [-3.5, 0, 3.5]) plain({ x: x + cap / 2 + dx - 0.6, y: r.top + 2, w: 1.2, h: r.height - 4 }, base + 5.6, [0.05, 0.04, 0.03], { bevel: 0.5 })
  })
  // The knob that says who is signed in: a chrome ring round a bakelite dome.
  each('.y-prompt p b', (_, r, base) => {
    const x = r.left + r.width / 2, y = r.top + r.height / 2, R = r.width / 2
    add(disc(x, y, R + 3), base + 8, METAL, { metal: 1, radius: R + 3, bevel: 3 })
    add(disc(x, y, R - 1), base + 12, BAKELITE, { radius: R, bevel: R * 0.55, coat: 0.6, colour: [1.5, 1.4, 1.3] })
  })
  // Lamps: a lens in a chrome ring; the mark of a module's name is a lit bar.
  each(LAMP, (e, r, base) => {
    const has = (name: string): boolean => e.classList.contains(name)
    let x = r.left + r.width / 2, y = r.top + r.height / 2, colour = 'green'
    if (e.matches('.y-tree__area')) { x = r.left + 13; colour = e.matches('[aria-current="page"], [aria-expanded="true"]') ? 'amber' : 'off' }
    else if (e.matches('.y-acts-row button')) { x = r.right - 10.5; y = r.top + 9.5; colour = (e as HTMLButtonElement).disabled ? 'off' : 'green' }
    else if (e.matches('.y-tag')) { x = r.left + 14; colour = has('is-green') ? 'green' : has('is-red') ? 'red' : has('is-amber') ? 'amber' : 'white' }
    const [tone, glow] = LAMPS[colour] ?? LAMPS.off!
    const top = e.matches('.y-acts-row button') ? base + ease(e, 'up', 4.2) : e.matches('.y-tree__area') ? base + ease(e, 'up', 3.8) : e.matches('.y-tag') ? base - 2.4 : base
    add(disc(x, y, 4.6), top + 1.2, METAL, { metal: 1, radius: 4.6, bevel: 1.4 })
    plain(disc(x, y, 3), top + 2.4, tone, { radius: 3, bevel: 2.6, glow, rough: 0.2, coat: 0.8 })
  })
  return { parts, busy }
}
