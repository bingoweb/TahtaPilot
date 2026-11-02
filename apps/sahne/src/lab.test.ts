import { describe, expect, it, vi } from 'vitest'
import { createConsoleForwarder, pressLabTarget } from './lab.ts'

describe('laboratory input and console', () => {
  it('press clicks visible target', () => {
    const click = vi.fn()
    const hidden = { isConnected: true, offsetParent: null, click: vi.fn() } as unknown as HTMLElement
    const visible = { isConnected: true, offsetParent: {} as Element, click } as unknown as HTMLElement
    const doc = { querySelectorAll: vi.fn().mockReturnValue([hidden, visible]) } as unknown as Document
    expect(pressLabTarget('handle.open', doc)).toEqual({ ok: true })
    expect(click).toHaveBeenCalledOnce()
    expect((hidden.click as ReturnType<typeof vi.fn>)).not.toHaveBeenCalled()
    expect(doc.querySelectorAll).toHaveBeenCalledWith('[data-lab="handle.open"]')
  })

  it('press not_found', () => {
    const doc = { querySelectorAll: vi.fn().mockReturnValue([]) } as unknown as Document
    expect(pressLabTarget('qr.close', doc)).toEqual({ ok: false, error: 'not_found' })
    expect(doc.querySelectorAll).toHaveBeenCalledOnce()
  })

  it('press bad_target', () => {
    const doc = { querySelectorAll: vi.fn() } as unknown as Document
    expect(pressLabTarget('body', doc)).toEqual({ ok: false, error: 'bad_target' })
    expect(doc.querySelectorAll).not.toHaveBeenCalled()
  })

  it('console forwarding rate limit', () => {
    const send = vi.fn()
    let now = 1000
    const forward = createConsoleForwarder(send, () => now)
    for (let i = 0; i < 25; i++) forward('error', 'x'.repeat(600))
    expect(send).toHaveBeenCalledTimes(20)
    expect(send.mock.calls[0]?.[0]).toEqual({ level: 'error', msg: 'x'.repeat(500) })
    now += 1000
    forward('warn', 'one more')
    expect(send).toHaveBeenCalledTimes(21)
    expect(send.mock.calls[20]?.[0]).toEqual({ level: 'warn', msg: 'one more' })
  })
})
