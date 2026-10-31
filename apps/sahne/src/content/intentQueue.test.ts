import { afterEach, describe, expect, it, vi } from 'vitest'
import { createIntentQueue } from './intentQueue.ts'

afterEach(() => vi.useRealTimers())

describe('createIntentQueue', () => {
  it('runs tasks in arrival order even when the first one awaits', async () => {
    vi.useFakeTimers()
    const run = createIntentQueue()
    const order: string[] = []
    const first = run(async () => {
      order.push('first started')
      await new Promise<void>((resolve) => setTimeout(resolve, 50))
      order.push('first finished')
    })
    const second = run(() => { order.push('second') })

    await vi.advanceTimersByTimeAsync(49)
    expect(order).toEqual(['first started'])
    await vi.advanceTimersByTimeAsync(1)
    await Promise.all([first, second])
    expect(order).toEqual(['first started', 'first finished', 'second'])
  })

  it('a failing task does not stop the queue', async () => {
    const run = createIntentQueue()
    const order: string[] = []
    const first = run(async () => {
      order.push('failed')
      throw new Error('task failed')
    })
    const second = run(() => { order.push('next') })

    await Promise.all([first, second])
    expect(order).toEqual(['failed', 'next'])
  })
})
