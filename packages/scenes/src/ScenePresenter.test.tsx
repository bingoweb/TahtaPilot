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
  it('enters an attention scene on the root with the existing motion classes', () => {
    const state: BoardState = { ...idle, scene: { kind: 'attention', message: 'Attention example' } }
    const html = renderToStaticMarkup(<ScenePresenter state={state} theme={defaultTheme} now={0} mode="board" />)
    expect(html).toContain('tp-stage--board tp-scene-enter')
    expect(html).toContain('tp-attention-mark')
    expect(html).toContain('tp-attention-message')
    expect(html).toContain('Attention example')
  })

  it('renders an actual progress ring for running and paused timers in both modes', () => {
    const timer = { status: 'running' as const, durationMs: 300_000, endsAt: 300_000 }
    for (const mode of ['board', 'preview'] as const) {
      const html = renderToStaticMarkup(<ScenePresenter state={{ ...idle, overlays: { timer } }} theme={defaultTheme} now={150_000} mode={mode} />)
      expect(html).toContain('tp-ring__track')
      expect(html).toContain('tp-ring__value')
      expect(html).toContain('--progress:0.5')
      const paused = renderToStaticMarkup(<ScenePresenter state={{ ...idle, overlays: { timer: { status: 'paused', durationMs: 300_000, remainingMs: 150_000 } } }} theme={defaultTheme} now={150_000} mode={mode} />)
      expect(paused).toContain('tp-ring__value')
    }
  })

  it('shows the one-shot done animation when the timer finishes', () => {
    const html = renderToStaticMarkup(<ScenePresenter state={{ ...idle, overlays: { timer: { status: 'done', durationMs: 60_000 } } }} theme={defaultTheme} now={60_000} mode="board" />)
    expect(html).toContain('tp-timer-done')
    expect(html).toContain('tp-ring__track')
  })
})
