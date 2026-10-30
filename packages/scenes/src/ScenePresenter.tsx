import type { CSSProperties } from 'react'
import type { BoardState, TimerState } from '@tahtapilot/protocol'
import { Icon } from '@tahtapilot/assets/react'
import { strings, type ThemePack } from '@tahtapilot/theme'
import { formatClock, remainingMs } from './time.ts'

// Animation classes come from @tahtapilot/assets/animations.css (docs/VISUAL.md §4); apps import that CSS once.

export type ScenePresenterProps = {
  state: BoardState
  theme: ThemePack
  /** Board-clock epoch ms (see useNow). */
  now: number
  /**
   * "board": real classroom display, transparent where nothing is shown.
   * "preview": phone mirror; always draws a backdrop so the phone has something to look at.
   */
  mode: 'board' | 'preview'
}

/**
 * Renders BoardState. Shared by apps/sahne (board) and apps/kumanda (phone preview)
 * so both always show the same thing (ADR 0002). Size-independent: everything is
 * sized in container units (cqmin) relative to .tp-stage.
 */
export function ScenePresenter({ state, theme, now, mode }: ScenePresenterProps) {
  return (
    <div className={`tp-stage tp-stage--${mode}${state.scene.kind === 'attention' ? ' tp-scene-enter' : ''}`} data-scene={state.scene.kind}>
      {state.scene.kind === 'attention' && <AttentionScene message={state.scene.message} theme={theme} />}
      {state.scene.kind === 'idle' && mode === 'preview' && <IdlePreview theme={theme} />}
      {state.scene.kind === 'content' && mode === 'preview' && (
        <section className="tp-content-preview">
          <Icon name={{ pdf: 'pdf', image: 'gorsel', video: 'video', audio: 'ses' }[state.scene.media] as 'pdf' | 'gorsel' | 'video' | 'ses'} size={96} />
          {state.scene.media === 'pdf' && state.scene.pageCount > 0 && (
            <div>{strings.content.pageOf(state.scene.page, state.scene.pageCount)}</div>
          )}
          {(state.scene.media === 'video' || state.scene.media === 'audio') && (
            <div>{state.scene.playing ? strings.content.playing : strings.content.paused}</div>
          )}
        </section>
      )}
      {state.overlays.timer && (
        <TimerOverlay timer={state.overlays.timer} now={now} prominent={state.scene.kind === 'idle'} />
      )}
    </div>
  )
}

function AttentionScene({ message, theme }: { message: string; theme: ThemePack }) {
  return (
    <section className="tp-attention" aria-live="assertive">
      <div className="tp-attention__mark tp-attention-mark">{theme.shortMark}</div>
      <h1 className="tp-attention__message tp-attention-message">{message}</h1>
    </section>
  )
}

function IdlePreview({ theme }: { theme: ThemePack }) {
  return (
    <section className="tp-idle">
      <div className="tp-idle__mark">{theme.shortMark}</div>
      <div className="tp-idle__school">{theme.schoolName}</div>
    </section>
  )
}

function TimerOverlay({ timer, now, prominent }: { timer: TimerState; now: number; prominent: boolean }) {
  const ms = remainingMs(timer, now)
  const progress = Math.max(0, Math.min(1, ms / Math.max(1, timer.durationMs)))
  const label = timer.status === 'done' ? strings.timer.done : timer.status === 'paused' ? strings.timer.paused : null
  return (
    <section
      className={`tp-timer tp-timer--${timer.status} ${prominent ? 'tp-timer--prominent' : 'tp-timer--corner'}`}
      role="timer"
    >
      <div className="tp-timer__dial">
        <svg className="tp-ring tp-timer__ring" viewBox="0 0 100 100" aria-hidden="true">
          <circle className="tp-ring__track" cx="50" cy="50" r="45" pathLength="1" />
          <circle className="tp-ring__value" cx="50" cy="50" r="45" pathLength="1" style={{ '--progress': progress } as CSSProperties} />
        </svg>
        <div className={`tp-timer__digits ${timer.status === 'done' ? 'tp-timer-done' : ''}`}>{formatClock(ms)}</div>
      </div>
      {label && <div className="tp-timer__label">{label}</div>}
    </section>
  )
}
