import { describe, expect, it } from 'vitest'
import { initialState, reduce, type ReduceContext } from './reduce.ts'
import type { BoardState } from '@tahtapilot/protocol'

const MATERIAL = 'AAAAAAAAAAAAAAAAAAAAAA'
const OTHER = 'BBBBBBBBBBBBBBBBBBBBBB'
const ctx = (origin: ReduceContext['origin'] = 'controller'): ReduceContext => ({
  now: 1800000000000,
  origin,
  defaultAttentionMessage: 'Attention',
})
const run = (state: BoardState, type: string, args: Record<string, unknown> = {}, origin: ReduceContext['origin'] = 'controller') =>
  reduce(state, type, args, ctx(origin))
function ok(result: ReturnType<typeof run>): BoardState {
  if (!result.ok) throw new Error('Expected acceptance: ' + result.code)
  return result.state
}
function rejected(result: ReturnType<typeof run>, code: string) {
  expect(result).toMatchObject({ ok: false, code })
}
const opened = (media: string = 'pdf') => ok(run(initialState(), 'content.open', { materialId: MATERIAL, media }))
const pages = (state: BoardState, count: number) => ok(run(state, 'content.pages', { materialId: MATERIAL, count }, 'board'))

describe('content intents', () => {
  it('opens content with defaults', () => {
    const result = opened('pdf')
    expect(result.scene).toEqual({
      kind: 'content', materialId: MATERIAL, media: 'pdf',
      page: 1, pageCount: 0, zoom: 1, playing: false,
    })
    expect(result.incoming).toBeNull()
    rejected(run(initialState(), 'content.open', { materialId: 'bad', media: 'pdf' }), 'bad_args')
    rejected(run(initialState(), 'content.open', { materialId: MATERIAL, media: 'office' }), 'bad_args')
    rejected(run(initialState(), 'content.open', { materialId: MATERIAL, media: 'pdf', name: 'private.docx' }), 'bad_args')
  })

  it('page delta and to stay inside pageCount', () => {
    const state = pages(opened(), 3)
    expect(ok(run(state, 'content.page', { delta: 1 })).scene).toMatchObject({ page: 2 })
    expect(ok(run(state, 'content.page', { to: 3 })).scene).toMatchObject({ page: 3 })
    rejected(run(state, 'content.page', { to: 4 }), 'invalid_state')
    rejected(run(state, 'content.page', { delta: -1 }), 'invalid_state')
    rejected(run(state, 'content.page', { delta: 1, to: 2 }), 'bad_args')
    rejected(run(state, 'content.page', { delta: 0 }), 'bad_args')
  })

  it('page rejected while pageCount is 0', () => {
    rejected(run(opened(), 'content.page', { delta: 1 }), 'invalid_state')
    rejected(run(opened('image'), 'content.page', { to: 1 }), 'invalid_state')
  })

  it('zoom only for pdf and image', () => {
    for (const media of ['pdf', 'image']) {
      expect(ok(run(opened(media), 'content.zoom', { level: 1.5 })).scene).toMatchObject({ zoom: 1.5 })
    }
    rejected(run(opened('video'), 'content.zoom', { level: 2 }), 'invalid_state')
    rejected(run(opened(), 'content.zoom', { level: 1.25 }), 'bad_args')
  })

  it('play and pause only for video and audio', () => {
    for (const media of ['video', 'audio']) {
      const started = ok(run(opened(media), 'content.play'))
      expect(started.scene).toMatchObject({ playing: true })
      expect(ok(run(started, 'content.play')).scene).toMatchObject({ playing: true })
      const paused = ok(run(started, 'content.pause'))
      expect(paused.scene).toMatchObject({ playing: false })
      expect(ok(run(paused, 'content.pause')).scene).toMatchObject({ playing: false })
    }
    rejected(run(opened(), 'content.play'), 'invalid_state')
    rejected(run(opened('image'), 'content.pause'), 'invalid_state')
    rejected(run(opened('audio'), 'content.play', { speed: 2 }), 'bad_args')
  })

  it('close requires content scene', () => {
    rejected(run(initialState(), 'content.close'), 'invalid_state')
    const active = ok(run(opened(), 'timer.start', { durationMs: 300000 }))
    const closed = ok(run(active, 'content.close'))
    expect(closed.scene).toEqual({ kind: 'idle' })
    expect(closed.overlays.timer).toEqual(active.overlays.timer)
    rejected(run(opened(), 'content.close', { id: MATERIAL }), 'bad_args')
  })

  it('pages is board-only and clamps page', () => {
    rejected(run(opened(), 'content.pages', { materialId: MATERIAL, count: 5 }), 'forbidden')
    rejected(run(opened(), 'content.pages', { materialId: MATERIAL, count: 5 }, 'system'), 'forbidden')
    rejected(run(initialState(), 'content.pages', { materialId: MATERIAL, count: 5 }, 'board'), 'invalid_state')
    const state = ok(run(pages(opened(), 12), 'content.page', { to: 10 }))
    expect(pages(state, 3).scene).toMatchObject({ pageCount: 3, page: 3 })
    rejected(run(opened(), 'content.pages', { materialId: MATERIAL, count: 0 }, 'board'), 'bad_args')
    rejected(run(opened(), 'content.pages', { materialId: MATERIAL, count: 2001 }, 'board'), 'bad_args')
  })

  it('pages for another file is rejected as stale', () => {
    const state = opened()
    const result = run(state, 'content.pages', { materialId: OTHER, count: 5 }, 'board')
    rejected(result, 'invalid_state')
    expect(result).toMatchObject({ message: 'stale page count' })
    expect(state.scene).toMatchObject({ pageCount: 0 })
  })

  it('pages without materialId is bad_args', () => {
    rejected(run(opened(), 'content.pages', { count: 5 }, 'board'), 'bad_args')
    rejected(run(opened(), 'content.pages', { materialId: 'bad', count: 5 }, 'board'), 'bad_args')
  })

  it('link accepts http and https only and goes idle', () => {
    for (const url of ['http://example.test/a', 'https://example.test/path']) {
      expect(ok(run(opened(), 'content.link', { url })).scene).toEqual({ kind: 'idle' })
    }
    for (const url of ['javascript:alert(1)', 'file:///tmp/a', '/relative', '', 'x'.repeat(2049)]) {
      rejected(run(opened(), 'content.link', { url }), 'bad_args')
    }
    rejected(run(opened(), 'content.link', { url: 'https://example.test', path: 'private' }), 'bad_args')
  })

  it('system.material walks downloading converting ready', () => {
    let state = initialState()
    state = ok(run(state, 'system.material', { materialId: MATERIAL, status: 'downloading' }, 'system'))
    expect(state.incoming).toEqual({ materialId: MATERIAL, status: 'downloading' })
    state = ok(run(state, 'system.material', { materialId: MATERIAL, status: 'converting' }, 'system'))
    expect(state.incoming).toEqual({ materialId: MATERIAL, status: 'converting' })
    state = ok(run(state, 'system.material', { materialId: MATERIAL, status: 'ready', media: 'image' }, 'system'))
    expect(state.incoming).toBeNull()
    expect(state.scene).toEqual({
      kind: 'content', materialId: MATERIAL, media: 'image', page: 1, pageCount: 0, zoom: 1, playing: false,
    })
    rejected(run(state, 'system.material', { materialId: MATERIAL, status: 'ready' }, 'system'), 'bad_args')
  })

  it('system.material failed requires reason', () => {
    const state = ok(run(initialState(), 'system.material', { materialId: OTHER, status: 'failed', reason: 'checksum' }, 'system'))
    expect(state.incoming).toEqual({ materialId: OTHER, status: 'failed', reason: 'checksum' })
    rejected(run(initialState(), 'system.material', { materialId: OTHER, status: 'failed' }, 'system'), 'bad_args')
    rejected(run(initialState(), 'system.material', { materialId: OTHER, status: 'downloading', reason: 'download' }, 'system'), 'bad_args')
    rejected(run(initialState(), 'system.material', { materialId: OTHER, status: 'failed', reason: 'wrong' }, 'system'), 'bad_args')
  })

  it('system.incoming is always forbidden', () => {
    const args = { materialId: MATERIAL, ext: 'pdf', size: 1024, sha256: 'a'.repeat(64) }
    for (const origin of ['controller', 'board', 'system'] as const) {
      rejected(run(initialState(), 'system.incoming', args, origin), 'forbidden')
    }
  })

  it('controller cannot send system.material', () => {
    const args = { materialId: MATERIAL, status: 'downloading' }
    rejected(run(initialState(), 'system.material', args), 'forbidden')
    rejected(run(initialState(), 'system.material', args, 'board'), 'forbidden')
  })
})
