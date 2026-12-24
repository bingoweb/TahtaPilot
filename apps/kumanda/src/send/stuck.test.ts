import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { MakerNews, orStuck, STUCK_MS } from './stuck.ts'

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

it('takes every picture for news, also long before a part of the film is written', async () => {
  // Seen in an iPhone: 61 pictures in 36 s, and not yet a second of the film.
  const failed = vi.fn()
  const news = new MakerNews()
  void orStuck(never(), () => news.count()).catch(failed)
  for (let picture = 1; picture <= 4; picture++) {
    await vi.advanceTimersByTimeAsync(STUCK_MS - 1000)
    news.picture(picture * 33)
  }
  expect(failed).not.toHaveBeenCalled()
  await vi.advanceTimersByTimeAsync(STUCK_MS + 1000)
  expect(failed).toHaveBeenCalledOnce()
})

it('gives up a coder that takes picture after picture and gives none back', async () => {
  const failed = vi.fn()
  const news = new MakerNews()
  void orStuck(never(), () => news.count()).catch(failed)
  news.written(4000)
  for (let ms = 4000; ms < 60_000; ms += 1000) {
    news.picture(ms)
    await vi.advanceTimersByTimeAsync(1000)
  }
  expect(failed).toHaveBeenCalledOnce()
})

it('is no news while the maker waits for the network', () => {
  const news = new MakerNews()
  news.resting = true
  expect(news.count()).toBeNull()
  news.resting = false
  expect(news.count()).toBe(0)
  news.written(0)
  expect(news.count()).toBe(1)
})

it('hands on what the work gives', async () => {
  await expect(orStuck(Promise.resolve('film'), () => 0)).resolves.toBe('film')
  expect(vi.getTimerCount()).toBe(0)
})
