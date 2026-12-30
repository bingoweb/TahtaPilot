import { TAP_STEPS } from '@tahtapilot/protocol'

// The geometry of the enlarged board picture (ADR 0062). Everything is in CSS pixels of the stage,
// the area the picture is shown in; a place on the picture is a fraction of its width and height.

export type Point = { x: number; y: number }
export type Size = { w: number; h: number }
/** How large the picture is (1: all of it fits) and where its top left corner lies. */
export type View = { scale: number; x: number; y: number }

const MAX_SCALE = 6
/** A button 40 pixels wide on a page of the board is about 20 on the phone at this size. */
export const OPEN_SCALE = 2.5
/** One press of "Büyüt" or "Küçült". */
export const ZOOM_STEP = 1.5
/** The second tap of a double tap on the small picture is not meant for the board. */
export const DEAF_MS = 500
/** A finger that moves less than this has tapped, not dragged. */
const SLOP = 10
const LONGEST_TAP_MS = 700

/** The picture when all of it fits. */
export function fitted(stage: Size, aspect: number): Size {
  return stage.w / aspect <= stage.h ? { w: stage.w, h: stage.w / aspect } : { w: stage.h * aspect, h: stage.h }
}

/** No gap beside a picture larger than the stage; a smaller one stays in the middle. */
function kept(offset: number, picture: number, stage: number): number {
  return picture <= stage ? (stage - picture) / 2 : Math.min(0, Math.max(stage - picture, offset))
}

export function clamped(view: View, stage: Size, aspect: number): View {
  const scale = Math.min(MAX_SCALE, Math.max(1, view.scale))
  const { w, h } = fitted(stage, aspect)
  return { scale, x: kept(view.x, w * scale, stage.w), y: kept(view.y, h * scale, stage.h) }
}

/** Opens enlarged, with the place the teacher pointed at in the middle; the whole picture without one. */
export function openedAt(place: Point | null, stage: Size, aspect: number): View {
  if (!place) return clamped({ scale: 1, x: 0, y: 0 }, stage, aspect)
  const { w, h } = fitted(stage, aspect)
  return clamped({
    scale: OPEN_SCALE,
    x: stage.w / 2 - place.x * w * OPEN_SCALE,
    y: stage.h / 2 - place.y * h * OPEN_SCALE,
  }, stage, aspect)
}

/** The same part of the picture at the same size after the stage has changed (a turned phone). */
export function resized(view: View, from: Size, to: Size, aspect: number): View {
  const old = fitted(from, aspect)
  const { w, h } = fitted(to, aspect)
  return clamped({
    scale: view.scale,
    x: to.w / 2 - (from.w / 2 - view.x) * (w / old.w),
    y: to.h / 2 - (from.h / 2 - view.y) * (h / old.h),
  }, to, aspect)
}

/** What a stage of this size shows: first the place that was pointed at, later what it showed before. */
export function shownIn(stage: Size, before: { view: View; stage: Size } | null, place: Point | null, aspect: number): View {
  return before ? resized(before.view, before.stage, stage, aspect) : openedAt(place, stage, aspect)
}

/** The picture under `from` goes to `to`, `factor` times as large. */
export function moved(view: View, from: Point, to: Point, factor: number, stage: Size, aspect: number): View {
  const scale = Math.min(MAX_SCALE, Math.max(1, view.scale * factor))
  const real = scale / view.scale
  return clamped({ scale, x: to.x - (from.x - view.x) * real, y: to.y - (from.y - view.y) * real }, stage, aspect)
}

/** The place on the picture under a point of the stage; `null` beside the picture. */
export function placeAt(point: Point, view: View, stage: Size, aspect: number): Point | null {
  const { w, h } = fitted(stage, aspect)
  const place = { x: (point.x - view.x) / (w * view.scale), y: (point.y - view.y) / (h * view.scale) }
  return place.x >= 0 && place.x < 1 && place.y >= 0 && place.y < 1 ? place : null
}

/** A place as `screen.tap` names it. */
export function steps(place: Point): Point {
  return { x: Math.floor(place.x * TAP_STEPS), y: Math.floor(place.y * TAP_STEPS) }
}

const middle = (a: Point, b: Point): Point => ({ x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 })
const apart = (a: Point, b: Point): number => Math.max(1, Math.hypot(a.x - b.x, a.y - b.y))

/** The fingers on the picture: one drags it, two enlarge it, a short touch that stays in place is a tap. */
export class Fingers {
  private readonly down = new Map<number, Point>()
  /** Where and when a touch that may still be a tap began. */
  private start: (Point & { at: number }) | null = null

  press(id: number, point: Point, now: number): void {
    this.start = this.down.size === 0 ? { ...point, at: now } : null
    this.down.set(id, point)
  }

  move(id: number, point: Point, view: View, stage: Size, aspect: number): View {
    const before = this.down.get(id)
    if (!before) return view
    if (this.start) {
      if (Math.hypot(point.x - this.start.x, point.y - this.start.y) < SLOP) return view
      this.start = null
    }
    this.down.set(id, point)
    const other = [...this.down].find(([finger]) => finger !== id)?.[1]
    if (!other) return moved(view, before, point, 1, stage, aspect)
    return moved(view, middle(before, other), middle(point, other), apart(point, other) / apart(before, other), stage, aspect)
  }

  /** Whether lifting this finger ends a tap. */
  lift(id: number, now: number): boolean {
    const start = this.start
    this.start = null
    return this.down.delete(id) && start !== null && now - start.at <= LONGEST_TAP_MS
  }

  /** The browser took the touch away. */
  drop(id: number): void {
    this.start = null
    this.down.delete(id)
  }
}

/** A picture older than this may no longer be what is on the board: it is renewed instead of clicked. */
export const STALE_MS = 15_000
const LOOK_EVERY_MS = 5_000
/** The board's own picture comes 0.6 s after a click; what the click opened is often drawn later. */
const LOOK_AFTER_TAP_MS = 2_000
/** Nobody has touched the picture for this long: it is no longer renewed. */
const REST_AFTER_MS = 180_000

/** Whether to ask the board for a new picture now. All times are of this phone's clock. */
export function isLookDue(now: number, { looked, tapped, used }: { looked: number; tapped: number | null; used: number }): boolean {
  if (now - used > REST_AFTER_MS) return false
  if (tapped !== null && looked < tapped + LOOK_AFTER_TAP_MS) return now >= tapped + LOOK_AFTER_TAP_MS
  return now - looked >= LOOK_EVERY_MS
}
