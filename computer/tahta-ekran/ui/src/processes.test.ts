import { expect, it } from 'vitest'
import { busyness } from './processes.ts'
import type { Process } from './types.ts'

const one = (pid: number, used: number, start = 1): Process => ({ pid, start, used, parent: 1, name: 'x', command: 'x', user: 'root', state: 'S', memory: 0, nice: 0, system: false })

it('says how busy each one was between two answers', () => {
  const before = { total: 1000, rows: [one(1, 100), one(2, 50)] }
  expect(busyness(undefined, before).size).toBe(0)
  expect(busyness(before, before).size).toBe(0)
  // Two ended, and another has its number; three is new.
  const now = { total: 1400, rows: [one(1, 200), one(2, 8, 900), one(3, 20)] }
  expect([...busyness(before, now)]).toEqual([[1, 0.25], [2, 0.02], [3, 0.05]])
})
