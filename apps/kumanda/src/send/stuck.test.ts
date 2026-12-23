import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { orStuck, STUCK_MS } from './stuck.ts'

let visibilityState = 'visible'
beforeEach(() => {
  visibilityState = 'visible'
  vi.useFakeTimers()
  vi.stubGlobal('document', { get visibilityState() { return visibilityState } })
})
afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

const never = () => new Promise<string>(() => {})

it('gives up work that says nothing any more', async () => {
  const failed = vi.fn()
  void orStuck(never(), () => 3).catch(failed)
  await vi.advanceTimersByTimeAsync(STUCK_MS - 1000)
  expect(failed).not.toHaveBeenCalled()
  await vi.advanceTimersByTimeAsync(1000)
  expect(failed).toHaveBeenCalledOnce()
  expect(vi.getTimerCount()).toBe(0)
})

it('lets slow, resting and hidden work go on', async () => {
  const failed = vi.fn()
  let news: number | null = 0
  void orStuck(never(), () => news).catch(failed)
  for (let step = 0; step < 4; step++) {
    await vi.advanceTimersByTimeAsync(STUCK_MS - 1000)
    news = step + 1
  }
  news = null
  await vi.advanceTimersByTimeAsync(STUCK_MS * 3)
  news = 9
  visibilityState = 'hidden'
  await vi.advanceTimersByTimeAsync(STUCK_MS * 3)
  expect(failed).not.toHaveBeenCalled()
})

it('hands on what the work gives', async () => {
  await expect(orStuck(Promise.resolve('film'), () => 0)).resolves.toBe('film')
  expect(vi.getTimerCount()).toBe(0)
})
