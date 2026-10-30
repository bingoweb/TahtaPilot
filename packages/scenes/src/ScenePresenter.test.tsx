import { describe, expect, it } from 'vitest'
import { renderToStaticMarkup } from 'react-dom/server'
import type { BoardState } from '@tahtapilot/protocol'
import { defaultTheme } from '@tahtapilot/theme'
import { ScenePresenter } from './ScenePresenter.tsx'

const idle: BoardState = {
  rev: 0,
  scene: { kind: 'idle' },
  overlays: { timer: null },
  controller: null,
  approval: null,
  incoming: null,
}

describe('stage scene presentation', () => {
  it('enters an attention scene on the white board with the highlighter and a marker underline', () => {
    const state: BoardState = { ...idle, scene: { kind: 'attention', message: 'Attention example' } }
    const html = renderToStaticMarkup(<ScenePresenter state={state} theme={defaultTheme} now={0} mode="board" />)
    expect(html).toContain('tp-stage--board tp-scene-enter')
    expect(html).toContain('tp-board')
    expect(html).toContain('tp-highlight-in')
    expect(html).toContain('tp-marker-draw')
    expect(html).toContain('Attention example')
  })

  it('draws the timer as marker digits on a ruler in both modes', () => {
    const timer = { status: 'running' as const, durationMs: 300_000, endsAt: 300_000 }
    for (const mode of ['board', 'preview'] as const) {
      const html = renderToStaticMarkup(<ScenePresenter state={{ ...idle, overlays: { timer } }} theme={defaultTheme} now={150_000} mode={mode} />)
      expect(html).toContain('tp-ruler')
      expect(html).toContain('left:50%')
      expect(html).toContain('tp-rewrite')
      expect(html).not.toContain('tp-timer--warn')
      const paused = renderToStaticMarkup(<ScenePresenter state={{ ...idle, overlays: { timer: { status: 'paused', durationMs: 300_000, remainingMs: 150_000 } } }} theme={defaultTheme} now={150_000} mode={mode} />)
      expect(paused).toContain('tp-ruler')
      expect(paused).toContain('Duraklatıldı')
    }
  })

  it('turns red in the last ten seconds', () => {
    const timer = { status: 'running' as const, durationMs: 60_000, endsAt: 60_000 }
    const html = renderToStaticMarkup(<ScenePresenter state={{ ...idle, overlays: { timer } }} theme={defaultTheme} now={52_000} mode="board" />)
    expect(html).toContain('tp-timer--warn')
  })

  it('rings the bell once and shows the done animation when the timer finishes', () => {
    const html = renderToStaticMarkup(<ScenePresenter state={{ ...idle, overlays: { timer: { status: 'done', durationMs: 60_000 } } }} theme={defaultTheme} now={60_000} mode="board" />)
    expect(html).toContain('tp-timer-done')
    expect(html).toContain('class="tp-bell"')
  })

  it('shows a corner note over the attention scene', () => {
    const timer = { status: 'running' as const, durationMs: 300_000, endsAt: 300_000 }
    const html = renderToStaticMarkup(<ScenePresenter state={{ ...idle, scene: { kind: 'attention', message: 'x' }, overlays: { timer } }} theme={defaultTheme} now={0} mode="board" />)
    expect(html).toContain('tp-timer-note')
  })

  it('board idle without a timer draws nothing', () => {
    const html = renderToStaticMarkup(<ScenePresenter state={idle} theme={defaultTheme} now={0} mode="board" />)
    expect(html).not.toContain('tp-board')
  })
})
