import { describe, expect, it } from 'vitest'
import { checkIntentV2 } from '@tahtapilot/protocol'
import { Fingers, OPEN_SCALE, clamped, fitted, isLookDue, moved, openedAt, placeAt, resized, shownIn, steps, type View } from './touch.ts'

const WIDE = 16 / 9
/** A phone held upright: the picture is as wide as the stage. */
const stage = { w: 360, h: 480 }
const whole: View = { scale: 1, x: 0, y: (480 - 202.5) / 2 }

describe('the enlarged picture', () => {
  it('fits by width upright and by height on its side', () => {
    expect(fitted(stage, WIDE)).toEqual({ w: 360, h: 202.5 })
    expect(fitted({ w: 800, h: 270 }, WIDE)).toEqual({ w: 480, h: 270 })
  })

  it('starts with the pointed place in the middle, or whole without one', () => {
    const view = openedAt({ x: .5, y: .5 }, stage, WIDE)
    expect(view.scale).toBe(OPEN_SCALE)
    const place = placeAt({ x: 180, y: 240 }, view, stage, WIDE)
    expect(place?.x).toBeCloseTo(.5)
    expect(place?.y).toBeCloseTo(.5)
    expect(openedAt(null, stage, WIDE)).toEqual(whole)
  })

  it('never leaves a gap beside a picture larger than the stage', () => {
    expect(openedAt({ x: 0, y: 0 }, stage, WIDE).x).toBe(0)
    expect(openedAt({ x: 1, y: 1 }, stage, WIDE).x).toBe(360 - 360 * OPEN_SCALE)
    expect(clamped({ scale: .2, x: 50, y: 50 }, stage, WIDE)).toEqual(whole)
    expect(clamped({ scale: 90, x: 0, y: 0 }, stage, WIDE).scale).toBe(6)
  })

  it('keeps the same place under the fingers while it grows', () => {
    const view = openedAt({ x: .5, y: .5 }, stage, WIDE)
    const point = { x: 200, y: 230 }
    const before = placeAt(point, view, stage, WIDE)
    const after = placeAt(point, moved(view, point, point, 1.5, stage, WIDE), stage, WIDE)
    expect(after?.x).toBeCloseTo(before?.x ?? -1)
    expect(after?.y).toBeCloseTo(before?.y ?? -1)
  })

  it('shows the same part when the stage changes', () => {
    const view = openedAt({ x: .3, y: .6 }, stage, WIDE)
    const centre = placeAt({ x: 180, y: 240 }, view, stage, WIDE)
    const side = { w: 640, h: 290 }
    const turned = resized(view, stage, side, WIDE)
    expect(turned.scale).toBe(view.scale)
    const now = placeAt({ x: 320, y: 145 }, turned, side, WIDE)
    expect(now?.x).toBeCloseTo(centre?.x ?? -1)
    expect(resized(view, stage, stage, WIDE)).toEqual(view)
    // The teacher has moved on from the place that opened the view: that place does not come back.
    const elsewhere = openedAt({ x: .7, y: .5 }, stage, WIDE)
    expect(shownIn(stage, null, { x: .3, y: .6 }, WIDE)).toEqual(view)
    expect(shownIn(stage, { view: elsewhere, stage }, { x: .3, y: .6 }, WIDE)).toEqual(elsewhere)
  })

  it('knows no place beside the picture', () => {
    expect(placeAt({ x: 180, y: 20 }, whole, stage, WIDE)).toBeNull()
    expect(placeAt({ x: 360, y: 240 }, whole, stage, WIDE)).toBeNull()
    expect(placeAt({ x: 0, y: whole.y }, whole, stage, WIDE)).toEqual({ x: 0, y: 0 })
  })

  it('names every place as the protocol does', () => {
    expect(steps({ x: .42, y: .99999 })).toEqual({ x: 4200, y: 9999 })
    expect(checkIntentV2('screen.tap', steps({ x: 0, y: .9999999 })).ok).toBe(true)
  })
})

describe('fingers', () => {
  const view = openedAt({ x: .5, y: .5 }, stage, WIDE)

  it('tap even when they tremble', () => {
    const fingers = new Fingers()
    fingers.press(1, { x: 100, y: 200 }, 0)
    expect(fingers.move(1, { x: 106, y: 204 }, view, stage, WIDE)).toBe(view)
    expect(fingers.lift(1, 200)).toBe(true)
  })

  it('do not tap after a drag, a long press or a lost touch', () => {
    const fingers = new Fingers()
    fingers.press(1, { x: 100, y: 200 }, 0)
    expect(fingers.move(1, { x: 60, y: 200 }, view, stage, WIDE).x).toBeCloseTo(view.x - 40)
    expect(fingers.lift(1, 100)).toBe(false)
    fingers.press(1, { x: 100, y: 200 }, 0)
    expect(fingers.lift(1, 900)).toBe(false)
    fingers.press(1, { x: 100, y: 200 }, 0)
    fingers.drop(1)
    expect(fingers.lift(1, 50)).toBe(false)
  })

  it('enlarge in twos and do not tap when they are lifted', () => {
    const fingers = new Fingers()
    fingers.press(1, { x: 160, y: 240 }, 0)
    fingers.press(2, { x: 200, y: 240 }, 10)
    expect(fingers.move(2, { x: 240, y: 240 }, view, stage, WIDE).scale).toBeCloseTo(OPEN_SCALE * 2)
    expect(fingers.lift(1, 60)).toBe(false)
    expect(fingers.lift(2, 70)).toBe(false)
  })

  it('leave the picture alone while none is down', () => {
    expect(new Fingers().move(1, { x: 5, y: 5 }, view, stage, WIDE)).toBe(view)
  })
})

describe('new pictures', () => {
  const base = { looked: 10_000, tapped: null, used: 10_000 }
  it('come every five seconds and stop when nobody uses the view', () => {
    expect(isLookDue(14_000, base)).toBe(false)
    expect(isLookDue(15_000, base)).toBe(true)
    expect(isLookDue(200_000, { ...base, looked: 100_000 })).toBe(false)
  })
  it('come once more two seconds after a tap', () => {
    const tapped = { ...base, tapped: 11_000 }
    expect(isLookDue(12_900, tapped)).toBe(false)
    expect(isLookDue(13_000, tapped)).toBe(true)
    expect(isLookDue(13_500, { ...tapped, looked: 13_000 })).toBe(false)
  })
})
