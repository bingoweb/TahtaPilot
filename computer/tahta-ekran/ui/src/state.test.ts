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
