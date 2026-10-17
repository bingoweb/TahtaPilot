import { describe, expect, it } from 'vitest'
import { formatClock, remainingMs } from './time.ts'

describe('formatClock', () => {
  it.each([
    [0, '0:00'],
    [1, '0:01'],
    [999, '0:01'],
    [65_000, '1:05'],
    [300_000, '5:00'],
    [3_723_000, '1:02:03'],
  ])('%i ms -> %s', (ms, text) => {
    expect(formatClock(ms)).toBe(text)
  })
})

describe('remainingMs', () => {
  it('never goes negative', () => {
    expect(remainingMs({ status: 'running', durationMs: 1000, endsAt: 10 }, 50)).toBe(0)
  })
  it('uses the stored value when paused', () => {
    expect(remainingMs({ status: 'paused', durationMs: 60_000, remainingMs: 1234 }, 999_999)).toBe(1234)
  })
})
