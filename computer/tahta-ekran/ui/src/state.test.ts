import { expect, it } from 'vitest'
import { heard, known } from './state.ts'
import type { Pc, Status } from './types.ts'

it('keeps what the board has while the link is down, until the board says it anew', () => {
  const pc = { down: null } as Pc
  const status = { cpu: [1, 1], net: [0, 0], pages: ['overview', 'tweaks'], can: ['tweaks.set'] } as unknown as Status
  heard('pc', pc)
  heard('status', status)
  heard('pc', { ...pc, down: 'x' })
  expect(known()).toMatchObject({ status: null, pages: 'overview tweaks', can: 'tweaks.set' })
  heard('status', { ...status, pages: undefined, can: undefined })
  expect(known().pages).toBeUndefined()
  expect(known().can).toBeUndefined()
})

it('divides what went over the network by the board’s own clock, not by when the news came', () => {
  heard('pc', { down: null } as Pc)
  const news = (at: number | undefined, received: number) => ({ at, cpu: [at ?? 1, 0], net: [received, 0] }) as unknown as Status
  heard('status', news(1000, 0), 0)
  // The second is held up on its way, the third comes at once after it.
  heard('status', news(4000, 3000), 5000)
  expect(known().speed).toEqual([1000, 0])
  heard('status', news(7000, 6000), 5600)
  expect(known().speed).toEqual([1000, 0])
  // An older board says no clock.
  heard('status', news(undefined, 6000), 6000)
  heard('status', news(undefined, 12_000), 9000)
  expect(known().speed).toEqual([2000, 0])
})
