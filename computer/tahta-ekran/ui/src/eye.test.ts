import { expect, test } from 'vitest'
import { eye, type Gaze } from './eye.ts'

const pupil = (gaze: Gaze) => {
  const at = eye(37, 11, gaze).flatMap((row, y) => row.flatMap((cell, x) => (cell?.tone === 'pupil' ? [[x, y] as const] : [])))
  const middle = (i: 0 | 1) => at.reduce((sum, p) => sum + p[i], 0) / at.length
  return { many: at.length, x: middle(0), y: middle(1) }
}

test('it looks where it is told to', () => {
  const ahead = pupil({ x: 0, y: 0, open: 1 })
  expect(ahead.x).toBeCloseTo(18)
  expect(pupil({ x: -1, y: 0, open: 1 }).x).toBeLessThan(ahead.x - 4)
  expect(pupil({ x: 1, y: 0, open: 1 }).x).toBeGreaterThan(ahead.x + 4)
  expect(pupil({ x: 0, y: 1, open: 1 }).y).toBeGreaterThan(ahead.y)
})

test('shut, nothing of it is seen but the lids', () => {
  const tones = new Set(eye(37, 11, { x: 0, y: 0, open: 0 }).flat().map((cell) => cell?.tone))
  expect(tones).toEqual(new Set([undefined, 'lid']))
})
