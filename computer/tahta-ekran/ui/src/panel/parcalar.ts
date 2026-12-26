// What the page lays out, as shapes of the scene: where each stands, how high, of what material.
import { BODIES, type Body, bodyOf, onLightOf } from './govde.ts'

type Colour = [number, number, number]
export interface Shape {
  x: number, y: number, w: number, h: number
  radius: number, bevel: number, height: number
  /** A scanned material, or -1 for one colour. */
  scan: number
  colour: Colour
  rough: number, metal: number, coat: number, glow: number, tile: number
  clip: [number, number, number, number]
  /** The edge: 0 rounded over, 1 a soft swell, 2 a chamfer. */
  profile: number
  /** 0 a box with round corners, 6 a hexagon, more a wheel with that many teeth. */
  sides: number
  /** How deep the middle is hollowed; below zero it is domed. */
  dish: number
  turn: number, aboutX: number, aboutY: number
  anchorX: number, anchorY: number
}
interface Box { x: number, y: number, w: number, h: number }

const LEATHER = 0, METAL = 1, PLASTIC = 2, PLAIN = -1
/** Page pixels one tile of each scan covers: the grain's true size. */
const TILE = [470, 320, 210]

const PLATE = '.y-panel, .y-alert, .y-files, .y-health, .y-trial, .y-message'
/** What a device or a dialog is called: lit letters in a dark slot. */
const NAME = '.y-panel__head h2, .y-dialog > h2, .y-dialog form > h2'
const WELL = '.y-prompt > button, .y-tree li [aria-current="page"], .y-places [aria-current], input.y-field:not([type="time"]), textarea.y-field, .y-edit__text, .y-show__text, .y-search input, .y-count, .y-tag, .y-tabs, .y-chip, .y-initial, .y-scene-buttons .tp-icon, .y-alert > .tp-icon, .y-palette__line, .y-dialog ul, .y-boards ul, .y-dialog__picture, .y-preview__picture'
const GLASS = '.y-glass, .y-readout, .y-trace > div + div, .y-terminal__box, input[type="time"].y-field, .y-strip__day'
const ROUND = '.y-window button, .y-button--icon:not(.y-button--plain), .y-way .y-way__direction, .y-chip button'
const WORD = '.y-button:not(.y-button--plain, .y-button--icon), .y-link-state button, select.y-field, .y-tabs button[aria-selected="true"], .y-ready, .y-scene-buttons button, .y-tree__area, .y-acts-row button'
const KEY = `${ROUND}, ${WORD}`
const SCROLLS = '.y-body, .y-tree, .y-places, .y-list, .y-preview, .y-thumbs, .y-dialog ul, .y-palette ul, .y-dialog__body'
/** What floats over the page has a scene of its own. */
export const ABOVE = 'dialog, .y-menu'

/** The page's own paint for what the scene now makes. */
export const HIDDEN = `
html.is-real body, html.is-real :is(.y-side, .y-tree li button, .y-brand, .y-main, .y-prompt, ${PLATE}, ${NAME}, ${WELL}, ${GLASS}, ${KEY}, .y-picture, .y-mark, .y-switch span, .y-prompt p b, .y-link-state i, .y-gauge, .y-places, .y-foot, :is(${ABOVE}):has(> .y-relief)) { background-color: transparent !important; background-image: none !important; box-shadow: none !important; border-color: transparent !important; animation: none !important; }
html.is-real :is(.y-panel__head h2, .y-brand, .y-tag, .y-tree__area)::before, html.is-real .y-brand::after, html.is-real .y-switch span::after, html.is-real .y-acts-row button::after { visibility: hidden !important; }
html.is-real input[type='range'] { background: none !important; }
html.is-real input[type='range']::-webkit-slider-thumb { background: none !important; box-shadow: none !important; border-color: transparent !important; }
.y-relief { position: fixed; inset: 0; z-index: 0; width: 100%; height: 100%; pointer-events: none; }
:is(${ABOVE}) > .y-relief { position: absolute; z-index: -1; border-radius: inherit; }
.y-ground { position: absolute; z-index: -1; inset: 0 0 auto; overflow: clip; pointer-events: none; }
.y-ground > .y-relief { position: absolute; inset: 0 auto auto 0; }
html.is-real .y-body { position: relative; z-index: 0; margin-inline-start: 18px; padding-inline: 14px 32px; background: #111214 !important; scrollbar-color: #5A616B #111214; }
html.is-real .y-body:not([data-long]) { padding-inline-end: calc(32px + var(--slot, 0px)); scrollbar-gutter: auto; }
/* The rolls at the head and foot stand higher than the page that goes under them. */
html.is-real .y-body::before, html.is-real .y-body[data-long]::after { content: ''; display: block; position: sticky; z-index: 2; height: 14px; margin-inline: -14px -32px; pointer-events: none; }
html.is-real .y-body::before { top: -18px; margin-block: -18px 4px; background: linear-gradient(rgb(0 0 0 / .62), rgb(0 0 0 / .2) 45%, transparent); }
html.is-real .y-body[data-long]::after { bottom: -40px; height: 9px; margin-block: 31px -40px; background: linear-gradient(transparent, rgb(0 0 0 / .45)); }
/* Known to be opaque, so that the letters over it keep ClearType. */
html.is-real { background: #15181B !important; }
html.is-real :is(${ABOVE}):has(> .y-relief) { background-color: #2B2E33 !important; }
html.is-real .y-app { position: relative; z-index: 1; }
`

const eased = new WeakMap<Element, Map<string, { at: number }>>()
let busy = false
const still = globalThis.matchMedia?.('(prefers-reduced-motion: reduce)')
function moved(e: Element, name: string, start: number): { at: number } {
  let own = eased.get(e)
  if (!own) eased.set(e, own = new Map())
  let value = own.get(name)
  if (!value) own.set(name, value = { at: start })
  return value
}
/** A value that goes to its place over a few frames: a key's travel, a cap's slide. */
function ease(e: Element, name: string, to: number, rate = 0.36): number {
  const value = moved(e, name, to)
  if (still?.matches || Math.abs(to - value.at) < 0.02) value.at = to
  else { value.at += (to - value.at) * rate; busy = true }
  return value.at
}

/** How high the padded roll at the head of a page stands. */
const HEAD = 9
const HIDE: Colour = [0.135, 0.136, 0.142]
const NO_CLIP: Shape['clip'] = [-1e5, -1e5, 1e5, 1e5]
const GREY: Colour = [0.75, 0.8, 0.86]
const WARN: Record<string, Colour> = { green: [0.2, 0.85, 0.3], amber: [1, 0.34, 0.03], red: [1, 0.2, 0.14] }
const toneOf = (e: Element): Colour | undefined => {
  const c = e.classList
  return c.contains('is-green') || c.contains('is-on') ? WARN.green : c.contains('is-amber') || c.contains('is-wait') || c.contains('is-near') ? WARN.amber : c.contains('is-red') || c.contains('is-off') || c.contains('is-high') ? WARN.red : undefined
}

/** What each selector found: a page that only scrolls is the same page, and a long one takes long to look through. */
let known = new WeakMap<ParentNode, Map<string, HTMLElement[]>>()
/** What the scene itself changes on the page, and no selector asks for. */
const OWN = new Set(['style', 'data-body', 'data-long'])
/** The page was changed: what was found is looked for anew. */
export function rebuilt(records: Pick<MutationRecord, 'type' | 'attributeName' | 'addedNodes' | 'removedNodes'>[]): void {
  const own = (node: Node) => node instanceof Element && node.matches('.y-relief, .y-ground')
  const same = records.every((r) => r.type === 'characterData' || (r.type === 'attributes' ? OWN.has(r.attributeName ?? '') : [...r.addedNodes, ...r.removedNodes].every(own)))
  if (!same) known = new WeakMap()
}

/** The shapes of the window, those of what `page` scrolls (from its own head on), or those of the one dialog or menu `over` it. */
export function collect(over?: HTMLElement, page?: HTMLElement): { parts: Shape[], busy: boolean } {
  busy = false
  const parts: Shape[] = []
  const home = (over ?? page)?.getBoundingClientRect()
  const left = home?.left ?? 0, top = (home?.top ?? 0) - (page?.scrollTop ?? 0)
  let clip = NO_CLIP
  const add = (b: Box, height: number, scan: number, more: Partial<Shape> = {}): void => {
    if (b.w <= 0 || b.h <= 0 || b.x > clip[2] || b.y > clip[3] || b.x + b.w < clip[0] || b.y + b.h < clip[1]) return
    parts.push({ ...b, radius: 0, bevel: 1.2, height, scan, colour: [1, 1, 1], rough: 0, metal: 0, coat: 0, glow: 0, tile: TILE[scan] ?? 1, clip, profile: 0, sides: 0, dish: 0, turn: 0, aboutX: 0, aboutY: 0, anchorX: b.x, anchorY: b.y, ...more })
  }
  const plain = (b: Box, height: number, colour: Colour, more: Partial<Shape> = {}): void => add(b, height, PLAIN, { colour, rough: 0.5, ...more })
  const disc = (x: number, y: number, r: number): Box => ({ x: x - r, y: y - r, w: 2 * r, h: 2 * r })
  /** A socket-head screw in its countersink. */
  const screw = (x: number, y: number, base: number, colour: Colour): void => {
    add(disc(x, y, 5.6), base - 1.4, METAL, { radius: 6, bevel: 1.5, profile: 2, metal: 0.4, rough: 0.2, colour })
    plain(disc(x, y, 4.3), base + 0.2, [0.46, 0.475, 0.5], { radius: 4.4, bevel: 1.5, metal: 0.8, rough: 0.4 })
    plain(disc(x, y, 2.1), base - 2.4, [0.02, 0.02, 0.022], { sides: 6, bevel: 0.5, turn: 0.4 + (Math.round(x) * 7 + Math.round(y) * 3) % 10 / 10, aboutX: x, aboutY: y })
  }
  /** A panel lamp: a dark collar and a domed lens. */
  const lamp = (x: number, y: number, base: number, colour: Colour | undefined, r = 3.9): void => {
    plain(disc(x, y, r + 2), base + 1.1, [0.1, 0.105, 0.115], { radius: r + 2, bevel: 1.3, metal: 0.5, rough: 0.4 })
    plain(disc(x, y, r + 0.3), base - 0.6, [0.01, 0.01, 0.01], { radius: r + 0.3, bevel: 0.6 })
    plain(disc(x, y, r), base + 1.2, colour ?? [0.17, 0.18, 0.19], { radius: r, bevel: r * 0.8, dish: -0.6, coat: 0.9, rough: 0.35, glow: colour ? 1 : 0 })
  }
  const scope: ParentNode = over ?? page ?? document
  const headed = !!document.querySelector('.y-body')
  /** How high the part an element stands on is. */
  const baseOf = (e: Element): number => over ? 0 : e.closest(PLATE) ? 9 : e.closest('.y-side') ? 3 : e.closest('.y-trace') ? 12 : !page && headed && e.closest('.y-main') ? HEAD : 0
  const clipOf = (e: Element): Shape['clip'] => {
    let found = NO_CLIP
    // A dialog can stand inside the page that opened it: what that page scrolls does not cut it.
    for (let box = e.parentElement?.closest(SCROLLS); box && box !== page && (!over || (box !== over && over.contains(box))); box = box.parentElement?.closest(SCROLLS)) {
      const r = box.getBoundingClientRect()
      found = [Math.max(found[0], r.left - left), Math.max(found[1], r.top - top), Math.min(found[2], r.right - left), Math.min(found[3], r.bottom - top)]
    }
    return found
  }
  const each = (selector: string, make: (e: HTMLElement, b: Box, base: number) => void): void => {
    const all = known.get(scope) ?? new Map<string, HTMLElement[]>()
    known.set(scope, all)
    let these = all.get(selector)
    if (!these) {
      these = [...scope.querySelectorAll<HTMLElement>(selector)].filter((e) => over ?? !(e.closest(ABOVE) ?? (!page && e.closest('.y-body') && !e.matches('.y-body'))))
      all.set(selector, these)
    }
    for (const e of these) {
      const r = e.getBoundingClientRect()
      if (!r.width || !r.height || !e.checkVisibility({ opacityProperty: true, visibilityProperty: true })) continue
      clip = clipOf(e)
      make(e, { x: r.left - left, y: r.top - top, w: r.width, h: r.height }, baseOf(e))
    }
    clip = NO_CLIP
  }
  const grown = (b: Box, by: number): Box => ({ x: b.x - by, y: b.y - by, w: b.w + 2 * by, h: b.h + 2 * by })
  const round = (e: Element): number => Number.parseFloat(getComputedStyle(e).borderTopLeftRadius) || 0
  const bodyFor = (e: Element): Body => BODIES.find((b) => b.name === e.closest<HTMLElement>('[data-body]')?.dataset.body) ?? BODIES[0]!

  /** A device: its case pressed into the leather, a bare milled edge, the coloured face, screws. */
  const device = (b: Box, body: Body, corner: number, base: number): void => {
    add(b, base, METAL, { radius: corner, bevel: 2.6, metal: 0.8, rough: 0.12, colour: body.colour.map((c) => Math.min(1, c * 0.55 + 0.3)) as Colour })
    add(grown(b, -1.6), base + 0.5, body.scan === 'metal' ? METAL : PLASTIC, { radius: corner - 1.6, bevel: 1.1, metal: body.scan === 'metal' ? 0.55 : 0, rough: body.scan === 'metal' ? 0.16 : 0.12, colour: body.colour, tile: body.scan === 'metal' ? TILE[METAL] : 150 })
    if (b.w > 90 && b.h > 60) for (const x of [b.x + 12, b.x + b.w - 12]) for (const y of [b.y + 12, b.y + b.h - 12]) screw(x, y, base + 0.5, body.colour)
  }

  if (over && home) {
    device({ x: 0, y: 0, w: home.width, h: home.height }, { ...BODIES[0]!, scan: 'paint', colour: [0.2, 0.212, 0.232] }, round(over), 0)
    if (over.matches('.y-menu')) parts.length = 2
  } else if (page) {
    // The same hide as under the window's own parts: at rest at its head the page shows no joint. One size for every page:
    // were it as tall as this one, each new row would light the whole page again.
    add({ x: -100, y: -100, w: page.clientWidth + 200, h: 200_000 }, 0, LEATHER, { colour: HIDE, rough: 0.06, anchorX: -left, anchorY: -(home?.top ?? 0) })
  } else {
    // The body is black leather, all of it.
    add({ x: 0, y: 0, w: innerWidth, h: innerHeight }, 0, LEATHER, { colour: HIDE, rough: 0.06, anchorX: 0, anchorY: 0 })
    // The rack is a padded roll of the same hide, sewn down along its edge.
    each('.y-side', (_, b) => {
      add({ x: b.x - 40, y: b.y - 40, w: b.w + 36, h: b.h + 80 }, 3, LEATHER, { bevel: 15, profile: 1, colour: [0.15, 0.151, 0.157], rough: 0.02, anchorX: 137, anchorY: 61 })
      plain({ x: b.x + b.w - 5, y: b.y - 4, w: 3, h: b.h + 8 }, -1.6, [0.05, 0.05, 0.055], { bevel: 1.4, profile: 1, rough: 0.9 })
      // Beside the live screen the rack is only as wide as its keys: no room for a sewn edge.
      if (b.w > 100) for (const [x, lean] of [[b.x + b.w - 11.5, 0.09], [b.x + b.w + 4.5, -0.09]] as const) {
        for (let y = b.y + 3; y < b.y + b.h; y += 12) stitch(x, y, lean)
      }
    })
    // So is its head: a scrolled page goes under it too.
    each('.y-body', (_, b) => {
      const x = (document.querySelector('.y-side')?.getBoundingClientRect().right ?? 0) + 8
      plain({ x, y: b.y - 1, w: innerWidth, h: 8 }, -2.5, [0.03, 0.03, 0.033], { bevel: 2, rough: 0.9 })
      add({ x, y: -60, w: innerWidth, h: b.y + 58 }, HEAD, LEATHER, { bevel: 12, colour: [0.15, 0.151, 0.157], rough: 0.02, anchorX: 0, anchorY: 0 })
    })
    // The foot of the page is a roll of its own: what the page scrolls goes under it.
    each('.y-app:not(.is-live) .y-trace', (_, b) => {
      plain({ x: b.x + 8, y: b.y - 9, w: b.w + 40, h: 8 }, -2.5, [0.03, 0.03, 0.033], { bevel: 2, rough: 0.9 })
      add({ x: b.x + 8, y: b.y - 6, w: b.w + 40, h: b.h + 50 }, 12, LEATHER, { bevel: 12, profile: 0, colour: [0.15, 0.151, 0.157], rough: 0.02, anchorX: 53, anchorY: 211 })
    })
    each('.y-brand', (_, b) => {
      add(grown(b, 3), 4.6, METAL, { metal: 0.85, rough: 0.14, colour: [0.5, 0.52, 0.55], radius: round(_) + 3, bevel: 2 })
      plain(b, 1, [0.03, 0.032, 0.036], { radius: round(_), bevel: 1.2, rough: 0.5, coat: 0.6 })
    })
  }
  function stitch(x: number, y: number, lean: number): void {
    const b = { x: x - 1.5, y, w: 3, h: 9 }, about = { aboutX: x, aboutY: y + 4.5, turn: lean }
    plain({ x: x - 2.4, y: y - 2, w: 4.8, h: 13 }, 0.6, [0.07, 0.07, 0.075], { radius: 2.4, bevel: 2.2, profile: 1, rough: 0.8, ...about })
    plain(b, 3.4, [0.34, 0.35, 0.37], { radius: 1.5, bevel: 1.5, rough: 0.75, ...about })
  }

  // Each unit on the panel is a device of its own, as the pedals on one board are: its own body, its own light.
  each(PLATE, (e, b) => {
    const body = bodyOf(e.querySelector(':scope > .y-panel__head h2')?.textContent ?? '', e.dataset.kind)
    if (e.dataset.body !== body.name) e.dataset.body = body.name
    // The hide gives way round what is screwed onto it.
    add(grown(b, 10), -2.2, LEATHER, { radius: 25, bevel: 11, profile: 1, colour: [0.14, 0.141, 0.147], rough: 0.02, anchorX: -left, anchorY: -(page ? home!.top : 0) })
    device(b, body, Math.min(16, b.h / 2), 8.5)
  })
  // The page draws thin lines between rows; on a case they are scored into the metal.
  each(NAME, (e, b, base) => plain(b, base - 2.4, [0.035, 0.037, 0.042], { radius: Math.min(round(e), b.h / 2), bevel: 1.3, rough: 0.5, coat: 0.5 }))
  // A dial of the cluster: a turned ring let into the case, a deep black face, and a hub that carries the digits.
  // The needle is the page's own (`Gauge`): it moves with every reading, and the scene would never come to rest.
  each('.y-gauge', (_, b, base) => {
    const x = b.x + b.w / 2, y = b.y + b.h / 2, R = b.w / 2
    add(disc(x, y, R + 4), base + 2.4, METAL, { metal: 0.85, rough: 0.12, colour: [0.42, 0.44, 0.47], radius: R + 4, bevel: 2.6 })
    plain(disc(x, y, R), base - 5, [0.05, 0.053, 0.06], { radius: R, bevel: 2.4, profile: 2, rough: 0.55 })
    plain(disc(x, y, R - 2.4), base - 5, [0.035, 0.037, 0.042], { radius: R, bevel: 0.6, rough: 0.6 })
    add(disc(x, y, R * 0.63), base + 1.4, METAL, { metal: 0.85, rough: 0.2, colour: [0.26, 0.275, 0.3], radius: R, bevel: 2 })
    plain(disc(x, y, R * 0.63 - 2.2), base + 0.4, [0.045, 0.048, 0.054], { radius: R, bevel: 1, rough: 0.5, coat: 0.7 })
  })
  each(WELL, (e, b, base) => plain(b, base - 2.8, [0.075, 0.079, 0.088], { radius: Math.max(round(e), 2), bevel: 1.5, rough: 0.75 }))
  each(GLASS, (e, b, base) => {
    if (!e.matches('.y-readout, input')) add(grown(b, 2.6), base + 1, PLASTIC, { radius: round(e) + 2.6, bevel: 1.8, colour: [0.13, 0.135, 0.145], rough: 0.05 })
    plain(b, base - 3, [0.035, 0.037, 0.042], { radius: Math.max(round(e), 2), bevel: 1.5, rough: 0.4, coat: 0.9 })
  })
  // The picture stands in the bezel of a monitor.
  each('.y-picture', (_, b, base) => {
    add(grown(b, 6), base + 2, PLASTIC, { radius: 11, bevel: 2.4, colour: [0.15, 0.155, 0.165], rough: 0.05 })
    plain(b, base - 2.6, [0.02, 0.02, 0.023], { radius: 6, bevel: 1.6, rough: 0.4, coat: 1 })
  })
  // A key: a slot cut into the case, and in it a cap of moulded plastic, hollowed for the finger, that goes down.
  each(KEY, (e, b, base) => {
    const button = e as HTMLButtonElement, off = button.disabled, disk = e.matches(ROUND)
    const down = !off && (e.matches(':active') || e.getAttribute('aria-pressed') === 'true'), latched = e.matches('.y-tree__area') && (e.getAttribute('aria-current') === 'page' || e.getAttribute('aria-expanded') === 'true')
    const high = ease(e, 'high', off ? 2.2 : down ? 0.6 : latched ? 2.6 : 5.2, 0.5)
    const warm = ease(e, 'warm', !off && e.matches(':hover') ? 1 : 0, 0.3)
    const radius = disk ? b.w / 2 : e.matches('.y-tabs button') ? 7 : Math.max(round(e), 8)
    const cap: Colour = e.matches('.y-button--main') ? [0.17, 0.295, 0.44] : e.matches('.y-tree__area') ? [0.175, 0.178, 0.186] : [0.19, 0.194, 0.203]
    plain(grown(b, 2.6), base - 3, [0.03, 0.031, 0.034], { radius: radius + 2.6, bevel: 1.4, rough: 0.8 })
    add(b, base + high + 0.8 * warm, PLASTIC, { radius, bevel: 3.6, colour: cap.map((c) => c * (off ? 0.62 : 1 + 0.13 * warm)) as Colour, rough: 0.1, dish: disk ? 1.4 : 1, anchorX: b.x - b.w * 37 % 160, anchorY: b.y - b.w * 53 % 160 })
    if (off) return
    if (e.matches('.y-acts-row button')) lamp(b.x + b.w - 15, b.y + 14, base + high - 0.6, onLightOf(bodyFor(e)))
  })
  each('.y-tree__area', (e, b) => {
    const live = b.w < 100, on = e.getAttribute('aria-current') === 'page' || e.getAttribute('aria-expanded') === 'true'
    lamp(b.x + (live ? 13 : 17), live ? b.y + 13 : b.y + b.h / 2, 3 + (on ? 2 : 4.4), on ? WARN.amber : undefined)
  })
  each('.y-message', (e, b, base) => lamp(b.x + 26, b.y + b.h / 2, base, e.matches('.is-done') ? WARN.green : e.matches('.is-failed') ? WARN.red : e.matches('.is-busy') ? WARN.amber : GREY, 4.4))
  each('.y-tag', (e, b, base) => lamp(b.x + 15, b.y + b.h / 2, base - 2.6, e.matches('.is-out') ? undefined : toneOf(e) ?? (e.closest('[data-body]') ? onLightOf(bodyFor(e)) : GREY)))
  each('.y-link-state i', (e, b, base) => lamp(b.x + b.w / 2, b.y + b.h / 2, base, toneOf(e.closest('.y-link-state')!), 4.4))
  // A number on a key is a small lit window.
  each('.y-mark', (e, b, base) => plain(b, base + 5.4, e.classList.contains('is-red') ? [0.9, 0.4, 0.34] : [0.9, 0.42, 0.12], { radius: b.h / 2, bevel: 2, rough: 0.4, coat: 0.5, glow: 0.12 }))
  // A fader: a groove lit up to a turned knob, over a scale scored into the case.
  each('input[type="range"]', (e, b, base) => {
    const input = e as HTMLInputElement, off = input.disabled
    const part = (Number(input.value) - Number(input.min)) / ((Number(input.max) - Number(input.min)) || 1)
    const y = b.y + b.h / 2, x = b.x + 11 + part * (b.w - 22)
    for (let i = 0; i <= 10; i++) plain({ x: b.x + 10.5 + i * (b.w - 22) / 10, y: y + 9, w: 1, h: i % 5 ? 3 : 5 }, base - 0.9, [0.06, 0.06, 0.065], { bevel: 0.4 })
    plain({ x: b.x + 4, y: y - 4, w: b.w - 8, h: 8 }, base - 4, [0.04, 0.041, 0.045], { radius: 4, bevel: 1.6, rough: 0.6 })
    plain({ x: b.x + 6, y: y - 2, w: Math.max(0, x - b.x - 6), h: 4 }, base - 2.8, off ? [0.16, 0.16, 0.17] : onLightOf(bodyFor(e)), { glow: off ? 0 : 0.85, radius: 2, bevel: 1.6 })
    const held = ease(e, 'held', e.matches(':active') ? 7 : 9), grey: Colour = off ? [0.26, 0.26, 0.27] : [0.56, 0.58, 0.61]
    plain(disc(x, y, 11), base + held - 1.6, grey, { radius: 12, sides: 36, bevel: 2.2, metal: 0.8, rough: 0.42 })
    add(disc(x, y, 8.4), base + held, METAL, { radius: 9, bevel: 1.3, dish: 1.1, metal: 0.8, rough: 0.12, colour: grey })
    plain({ x: x - 0.8, y: y - 8, w: 1.6, h: 7 }, base + held - 0.8, off ? [0.3, 0.3, 0.3] : [0.95, 0.96, 0.98], { radius: 0.8, bevel: 0.5 })
  })
  // A rocker: a slot, lit where the cap has left it free, and a turned cap thrown across it.
  each('.y-switch span', (e, b, base) => {
    const input = e.previousElementSibling as HTMLInputElement | null, off = input?.disabled ?? false
    const at = ease(e, 'at', input?.checked ? 1 : 0, 0.3), r = b.h / 2, light = onLightOf(bodyFor(e))
    plain(grown(b, 1), base - 3.6, [0.04, 0.041, 0.045], { radius: r + 1, bevel: 1.6, rough: 0.6 })
    if (at > 0.02) plain({ x: b.x + 4, y: b.y + 4, w: (b.w - b.h) * at + 4, h: b.h - 8 }, base - 2.6, off ? [0.16, 0.16, 0.17] : light, { glow: off ? 0 : 0.7 * at, radius: r - 4, bevel: 2 })
    const x = b.x + r + at * (b.w - b.h), grey: Colour = off ? [0.26, 0.26, 0.27] : [0.6, 0.62, 0.65]
    add(disc(x, b.y + r, r + 1), base + 6.5, METAL, { radius: r + 1, bevel: 2.8, dish: 1.6, metal: 0.8, rough: 0.12, colour: grey })
    for (const dx of [-3, 0, 3]) plain({ x: x + dx - 0.5, y: b.y + r - 5, w: 1, h: 10 }, base + 4.4, [0.1, 0.1, 0.11], { bevel: 0.4, radius: 0.5 })
  })
  // The knob that says who is signed in: a turned ring round a matt cap.
  each('.y-prompt p b', (_, b, base) => {
    const x = b.x + b.w / 2, y = b.y + b.h / 2, R = b.w / 2
    plain(disc(x, y, R + 3), base + 5, [0.5, 0.52, 0.55], { radius: 40, sides: 60, bevel: 2.6, metal: 0.85, rough: 0.4 })
    plain(disc(x, y, R - 0.5), base + 3, [0.03, 0.03, 0.033], { radius: R, bevel: 1 })
    add(disc(x, y, R - 2), base + 5.6, PLASTIC, { colour: [0.27, 0.285, 0.31], radius: R, bevel: 3.4, dish: 1.4, rough: 0.1 })
  })
  return { parts, busy }
}
