import { describe, expect, it } from 'vitest'
import { asked, nextStop, roll } from './kaydir.ts'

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
