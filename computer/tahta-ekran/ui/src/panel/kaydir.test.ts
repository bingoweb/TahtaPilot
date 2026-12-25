import { describe, expect, it } from 'vitest'
import { asked, nextStop, roll } from './kaydir.ts'
import { changed, gather, pace } from './isik.ts'
import type { Shape } from './parcalar.ts'

describe('the wheel', () => {
  it('comes to rest exactly where it was sent, both ways', () => {
    for (const [from, to] of [[0, 400], [400, 0]] as const) {
      let at = from as number, frames = 0
      while (at !== to && frames < 60) { at = nextStop(at, to); frames++ }
      expect(at).toBe(to)
      expect(frames).toBeLessThan(25)
    }
  })
  it('stops when the list has become shorter meanwhile, and gives way to the scroll bar', () => {
    let top = 0
    const box = { isConnected: true, get scrollTop() { return top }, set scrollTop(v: number) { top = Math.min(v, 120) } }
    const runs = new Map([[box, { to: 400, at: 0 }]])
    let frames = 0
    while (roll(runs, false) && frames < 60) frames++
    expect(top).toBe(120)
    expect(frames).toBeLessThan(10)
    runs.set(box, { to: 100, at: 20 })
    expect(roll(runs, false)).toBe(false)
    expect(top).toBe(120)
  })
  it('says that a list moved also when it went the whole way in one frame', () => {
    const runs = new Map([[{ isConnected: true, scrollTop: 0 }, { to: 100, at: 0 }]])
    expect(roll(runs, true)).toBe(true)
    expect(roll(runs, true)).toBe(false)
  })
  it('counts lines and pages in pixels', () => {
    expect(asked({ deltaY: 3, deltaMode: 1 }, 700)).toBe(60)
    expect(asked({ deltaY: -1, deltaMode: 2 }, 700)).toBe(-700)
    expect(asked({ deltaY: 100, deltaMode: 0 }, 700)).toBe(100)
  })
})

describe('what has to be lit again', () => {
  const shape = (more: Partial<Shape>): Shape => ({ x: 100, y: 100, w: 40, h: 20, radius: 0, bevel: 1, height: 1, scan: -1, colour: [1, 1, 1], rough: 0, metal: 0, coat: 0, glow: 0, tile: 1, clip: [-1e5, -1e5, 1e5, 1e5], profile: 0, sides: 0, dish: 0, turn: 0, aboutX: 0, aboutY: 0, anchorX: 0, anchorY: 0, ...more })
  it('is nothing when nothing moved', () => {
    expect(changed(new Map([['a', shape({})]]), new Map([['a', shape({})]]))).toEqual([])
  })
  it('is the old place and the new one, each for itself, with room for the shadow', () => {
    const regions = changed(new Map([['a', shape({})]]), new Map([['b', shape({ x: 300 })]]))
    expect(regions).toEqual([{ x0: 72, y0: 72, x1: 168, y1: 148 }, { x0: 272, y0: 72, x1: 368, y1: 148 }])
    // A lamp lights more of what stands round it than a part shades.
    expect(changed(new Map(), new Map([['a', shape({ glow: 1 })]]))).toEqual([{ x0: 36, y0: 36, x1: 204, y1: 184 }])
  })
  it('leaves out what is cut off by the part of the page that scrolls', () => {
    expect(changed(new Map(), new Map([['a', shape({ clip: [0, 200, 500, 500] })]]))).toEqual([])
  })
  it('never leaves an empty sheet or a moving list for a later frame', () => {
    expect(pace(2000, false, false)).toEqual({ least: 8, atOnce: false })
    for (const [blank, inStep] of [[true, false], [false, true]] as const) expect(pace(2000, blank, inStep).atOnce).toBe(true)
    expect(pace(4e6, false, false).atOnce).toBe(true)
  })
  it('joins places that touch, also when only the joined ones do', () => {
    const at = (x0: number, x1: number, y0 = 0, y1 = 10) => ({ x0, y0, x1, y1 })
    expect(gather([at(0, 10), at(50, 60), at(8, 52)])).toEqual([at(0, 60)])
    expect(gather([at(0, 10), at(10, 20)])).toHaveLength(2)
  })
})
