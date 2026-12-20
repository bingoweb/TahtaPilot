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

import { BODIES, bodyOf, onLightOf } from './govde.ts'
const BLACK_LEATHER = 0, METAL = 1, PLAIN = -1
/** Page pixels one tile of each scan covers: the grain's true size. */
const TILE = [420, 300]

const onLightFor = (e: Element): [number, number, number] => onLightOf(BODIES.find((b) => b.name === e.closest<HTMLElement>('[data-body]')?.dataset.body) ?? BODIES[0]!)
const PLATE = '.y-panel, .y-alert, .y-files, .y-health'
const WELL = '.y-prompt > button, .y-tree li [aria-current="page"], input.y-field:not([type="time"]), textarea.y-field, .y-edit__text, .y-search input, .y-count, .y-tag, .y-tabs, .y-scene-buttons .tp-icon, .y-alert > .tp-icon, kbd'
const GLASS = '.y-glass, .y-readout, .y-trace > div + div, .y-terminal__box, input[type="time"].y-field, .y-strip__day'
const SCROLLS = '.y-body, .y-tree, .y-places, .y-list, .y-preview, .y-thumbs'
const ABOVE = 'dialog, .y-menu'

/** The page's own paint for what the scene now makes. */
export const HIDDEN = `
html.is-real body, html.is-real :is(.y-side, .y-tree li button, .y-brand, .y-main, .y-prompt, ${PLATE}, ${WELL}, ${GLASS}, .y-picture, .y-switch span, .y-prompt p b):not(:is(${ABOVE}) *) { background: none !important; box-shadow: none !important; border-color: transparent !important; border-image: none !important; animation: none !important; transform: none !important; filter: none !important; }
html.is-real .y-panel__head h2::before, html.is-real .y-brand::before, html.is-real .y-brand::after, html.is-real .y-switch span::after { visibility: hidden !important; }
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
    add(disc(x, y, 3.2), base + 1.1, METAL, { radius: 3.2, bevel: 1.6, metal: 0.5, rough: 0.3, colour: [0.42, 0.45, 0.49], anchorX: x * 7, anchorY: y * 3 })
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

  // The body is black leather, all of it; a matt metal strip parts the rack at the left from the rest.
  add({ x: 0, y: 0, w: innerWidth, h: innerHeight }, 0, BLACK_LEATHER)
  each('.y-side', (_, r) => {
    add(box(r), 1.2, BLACK_LEATHER, { bevel: 1, colour: [0.8, 0.8, 0.82], anchorX: 0, anchorY: 0 })
    add({ x: r.right - 1.5, y: r.top, w: 3, h: r.height }, 2, METAL, { metal: 0.5, rough: 0.3, colour: [0.3, 0.32, 0.35], bevel: 1.2, radius: 1.5 })
  })
  // The nameplate: a matt black window let into the bay, the emblem and the name lit in it.
  each('.y-brand', (_, r) => {
    add(box(r, 3), 2.6, METAL, { metal: 0.7, rough: 0.28, colour: [0.66, 0.69, 0.73], radius: 16, bevel: 1.8 })
    plain(box(r, -1), 1.5, [0.014, 0.015, 0.017], { radius: 13, bevel: 1.1, rough: 0.6 })
  })
  // Plates of matt anodised aluminium, screwed down at the corners.
  each(PLATE, (e, r) => {
    // Each unit on the panel is its own device, as the pedals on a board are: its own body colour, its own light.
    const body = bodyOf(e.querySelector(':scope > .y-panel__head h2')?.textContent ?? '', e.dataset.kind)
    if (e.dataset.body !== body.name) e.dataset.body = body.name
    // A device's case is pressed, not cut: its corners are round, and the screws sit inside the curve.
    const corner = Math.min(16, r.height / 2)
    add(box(r), 5, METAL, { radius: corner, bevel: 1.8, metal: 0.25, rough: 0.3, colour: body.colour, anchorX: r.left, anchorY: r.top })
    if (r.width > 90 && r.height > 60) for (const x of [r.left + 12, r.right - 12]) for (const y of [r.top + 12, r.bottom - 12]) screw(x, y, 5)
  })
  each('.y-panel__head h2', (_, r, base) => plain(box(r), base - 2.2, [0.01, 0.011, 0.013], { radius: r.height / 2, bevel: 1.2, rough: 0.5 }))
  // A dial of the cluster: a matt ring let into the case, the black face sunk inside it.
  each('.y-gauge', (_, r, base) => {
    const x = r.left + r.width / 2, y = r.top + r.height / 2, R = r.width / 2
    add(disc(x, y, R + 4), base + 1.6, METAL, { metal: 0.6, rough: 0.3, colour: [0.3, 0.32, 0.35], radius: R + 4, bevel: 2.4 })
    plain(disc(x, y, R), base - 2.8, [0.012, 0.013, 0.015], { radius: R, bevel: 2, rough: 0.35, coat: 0.25 })
  })
  each(WELL, (e, r, base) => plain(box(r), base - 2.4, [0.03, 0.033, 0.037], { radius: Math.max(round(e), 2), bevel: 1.3, rough: 0.7 }))
  each(GLASS, (e, r, base) => plain(box(r), base - 2.6, [0.012, 0.013, 0.015], { radius: Math.max(round(e), 2), bevel: 1.4, rough: 0.35, coat: 0.25 }))
  each('.y-picture', (_, r, base) => plain(box(r, 5), base - 2.6, [0.012, 0.012, 0.012], { radius: 5, bevel: 1.4, rough: 0.3 }))
  // A fader: a groove, lit up to a metal cap.
  each('input[type="range"]', (e, r, base) => {
    const input = e as HTMLInputElement
    const part = (Number(input.value) - Number(input.min)) / ((Number(input.max) - Number(input.min)) || 1)
    const y = r.top + r.height / 2, x = r.left + 9 + part * (r.width - 18)
    plain({ x: r.left + 2, y: y - 3, w: r.width - 4, h: 6 }, base - 2.6, [0.02, 0.018, 0.016], { radius: 3, bevel: 1.2 })
    plain({ x: r.left + 3, y: y - 1.5, w: Math.max(0, x - r.left - 3), h: 3 }, base - 2.2, input.disabled ? [0.12, 0.12, 0.12] : onLightFor(e), { glow: input.disabled ? 0 : 0.8, radius: 1.5, bevel: 0.5 })
    const held = ease(e, 'held', e.matches(':active') ? 7.5 : 9)
    add(disc(x, y, 11), base + held, METAL, { metal: 0.5, rough: 0.3, colour: input.disabled ? [0.24, 0.24, 0.24] : [0.62, 0.65, 0.69], radius: 11, bevel: 3.2, anchorX: x, anchorY: y })
    plain({ x: x - 8, y: y - 0.75, w: 16, h: 1.5 }, base + held - 1.2, [0.05, 0.04, 0.03], { bevel: 0.6 })
  })
  // A rocker: a slot, green when on, and a metal cap thrown across it.
  each('.y-switch span', (e, r, base) => {
    const input = e.previousElementSibling as HTMLInputElement | null
    const on = input?.checked ?? false
    const at = ease(e, 'at', on ? 1 : 0, 0.3), cap = r.width * 0.5
    plain(box(r), base - 2.6, [0.02, 0.018, 0.016], { radius: r.height / 2, bevel: 1.3 })
    if (at > 0.02) plain({ x: r.left + 3, y: r.top + 3, w: (r.width - cap) * at, h: r.height - 6 }, base - 2.2, input?.disabled ? [0.12, 0.12, 0.12] : onLightFor(e), { glow: input?.disabled ? 0 : 0.6 * at, radius: (r.height - 6) / 2, bevel: 0.6 })
    const x = r.left + at * (r.width - cap)
    add({ x, y: r.top - 2, w: cap, h: r.height + 4 }, base + 7, METAL, { metal: 0.5, rough: 0.3, colour: input?.disabled ? [0.24, 0.24, 0.24] : [0.62, 0.65, 0.69], radius: Math.min(cap, r.height + 4) / 2, bevel: 3, anchorX: r.left, anchorY: r.top })
    for (const dx of [-3.5, 0, 3.5]) plain({ x: x + cap / 2 + dx - 0.6, y: r.top + 2, w: 1.2, h: r.height - 4 }, base + 5.6, [0.05, 0.04, 0.03], { bevel: 0.5 })
  })
  // The knob that says who is signed in: a metal ring round a matt dome.
  each('.y-prompt p b', (_, r, base) => {
    const x = r.left + r.width / 2, y = r.top + r.height / 2, R = r.width / 2
    add(disc(x, y, R + 3), base + 6, METAL, { metal: 0.5, rough: 0.3, colour: [0.5, 0.53, 0.57], radius: R + 3, bevel: 3 })
    plain(disc(x, y, R - 1), base + 9, [0.15, 0.166, 0.186], { radius: R, bevel: R * 0.45, coat: 0.08, rough: 0.62 })
  })
  return { parts, busy }
}
