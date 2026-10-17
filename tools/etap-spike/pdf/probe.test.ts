import { describe, expect, it, vi } from 'vitest'
import { PageProbe, summarize } from './probe.ts'

describe('PDF page transition probe', () => {
  it('excludes first paint, times completed transitions, and requires all 19 transitions under 300 ms', async () => {
    let clock = 0
    const probe = new PageProbe(20, async () => { clock += 80 }, () => clock)
    for (let page = 1; page <= 20; page++) await probe.show(page)
    expect(probe.samples).toHaveLength(19)
    expect(probe.samples[0]).toEqual({ from: 1, to: 2, ms: 80 })
    expect(summarize(probe.samples)).toEqual({ count: 19, max: 80, p95: 80, belowTarget: true })
    expect(summarize([{ from: 1, to: 2, ms: 300 }]).belowTarget).toBe(false)
    expect(summarize([]).belowTarget).toBe(false)
  })

  it('does not advance or record a failed render, and releases the render lock', async () => {
    const render = vi.fn().mockResolvedValueOnce(undefined).mockRejectedValueOnce(new Error('render failed')).mockResolvedValue(undefined)
    const probe = new PageProbe(20, render)
    await probe.show(1)
    await expect(probe.show(2)).rejects.toThrow('render failed')
    expect(probe.page).toBe(1)
    expect(probe.samples).toEqual([])
    await probe.show(2)
    expect(probe.page).toBe(2)
  })

  it('rejects overlapping canvas renders and out-of-range pages', async () => {
    let finish!: () => void
    const probe = new PageProbe(20, () => new Promise<void>((resolve) => { finish = resolve }))
    const pending = probe.show(1)
    await expect(probe.show(2)).rejects.toThrow('render busy')
    finish()
    await pending
    for (const page of [0, 21, 1.5, NaN]) await expect(probe.show(page)).rejects.toThrow('invalid page')
    probe.reset()
    expect(probe.page).toBe(0)
    expect(probe.samples).toEqual([])
  })
})
