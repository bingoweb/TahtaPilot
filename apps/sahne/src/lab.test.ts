import { readFileSync } from 'node:fs'
import { describe, expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { LAB_TARGETS, createConsoleForwarder, installLabBindings, labTargetOwner, pressLabTarget } from './lab.ts'

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn().mockResolvedValue(undefined),
}))
vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn().mockResolvedValue(() => {}),
}))

describe('laboratory input and console', () => {
  it.each([
    ['handle.open', 'handle'],
    ['confirm.yes', 'handle'],
    ['qr.close', 'stage'],
    ['content.close', 'stage'],
    ['approval.accept', 'stage'],
  ])('routes %s to %s', (target, role) => {
    expect(labTargetOwner(target)).toBe(role)
  })

  it('ignores a handle press in the stage window', async () => {
    vi.clearAllMocks()
    vi.stubGlobal('window', { addEventListener: vi.fn(), removeEventListener: vi.fn() })
    const cleanup = await installLabBindings('stage')
    try {
      const callback = vi.mocked(listen).mock.calls.find(([name]) => name === 'lab-press')?.[1]
      expect(callback).toBeDefined()
      callback?.({ event: 'lab-press', id: 1, payload: { id: 'command', target: 'handle.open' } })
      expect(invoke).not.toHaveBeenCalled()
    } finally {
      cleanup()
      vi.unstubAllGlobals()
    }
  })

  it('ignores a reload in the handle window', async () => {
    vi.clearAllMocks()
    vi.stubGlobal('window', { addEventListener: vi.fn(), removeEventListener: vi.fn() })
    const cleanup = await installLabBindings('handle')
    try {
      const callback = vi.mocked(listen).mock.calls.find(([name]) => name === 'lab-reload')?.[1]
      expect(callback).toBeDefined()
      callback?.({ event: 'lab-reload', id: 2, payload: { id: 'command' } })
      expect(invoke).not.toHaveBeenCalled()
    } finally {
      cleanup()
      vi.unstubAllGlobals()
    }
  })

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

  // Rule J (ROADMAP D115): a target the server accepts but the shell does not
  // know answers bad_target on the board (handle.screen-show, audit 2026-12-14-02).
  it('knows every target the server and the lab page accept', () => {
    const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8')
    const block = (text: string, start: string, end: string) => text.slice(text.indexOf(start), text.indexOf(end, text.indexOf(start)))
    const quoted = (text: string) => [...text.matchAll(/'([a-z]+\.[a-z-]+)'|"([a-z]+\.[a-z-]+)"/g)].map((m) => m[1] ?? m[2]).sort()
    const server = quoted(block(read('../../../internal/server/lab_api.go'), 'var labTargets', '}'))
    const page = quoted(block(read('../../kumanda/src/lab/LabApp.tsx'), 'const targets = [', ']'))
    expect(server.length).toBeGreaterThan(10)
    expect([...LAB_TARGETS].sort()).toEqual(server)
    expect(page).toEqual(server)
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
