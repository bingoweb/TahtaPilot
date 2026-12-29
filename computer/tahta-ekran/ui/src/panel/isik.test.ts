import { describe, expect, it } from 'vitest'
import { changed, gather, pace } from './isik.ts'
import type { Shape } from './parcalar.ts'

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
