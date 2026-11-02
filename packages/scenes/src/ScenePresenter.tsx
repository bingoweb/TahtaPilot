import type { BoardState, TimerState } from '@tahtapilot/protocol'
import { Icon } from '@tahtapilot/assets/react'
import { strings, type ThemePack } from '@tahtapilot/theme'
import { Bell, Highlight, MarkerLine, Ruler, Whiteboard } from './school/index.ts'
import { SchoolMark } from './SchoolMark.tsx'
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

/** Board units inside a scene: the stage is designed at 900 units high (docs/DESIGN.md §4). */
const SCENE_UNIT = 'calc(100cqh / 900)'
const WARN_MS = 10_000

/**
 * Renders BoardState. Shared by apps/sahne (board) and apps/kumanda (phone preview)
 * so both always show the same thing (ADR 0002). Size-independent: everything is
 * sized in container units relative to .tp-stage (DESIGN.md §7.7, §7.9).
 */
export function ScenePresenter({ state, theme, now, mode }: ScenePresenterProps) {
  const timer = state.overlays.timer
  const scene = state.scene
  const boardScene = scene.kind === 'attention' || (scene.kind === 'idle' && (timer !== null || mode === 'preview'))
  return (
    <div className={`tp-stage tp-stage--${mode}${scene.kind === 'attention' ? ' tp-scene-enter' : ''}`} data-scene={scene.kind}>
      {boardScene && (
        <Whiteboard unit={SCENE_UNIT}>
          {scene.kind === 'attention' && <AttentionScene message={scene.message} />}
          {scene.kind === 'idle' && timer && <TimerScene timer={timer} now={now} />}
          {scene.kind === 'idle' && !timer && <IdlePreview theme={theme} />}
        </Whiteboard>
      )}
      {scene.kind === 'content' && mode === 'preview' && (
        <section className="tp-content-preview">
          <Icon name={{ pdf: 'pdf', image: 'gorsel', video: 'video', audio: 'ses' }[scene.media] as 'pdf' | 'gorsel' | 'video' | 'ses'} size={96} />
          {scene.media === 'pdf' && scene.pageCount > 0 && (
            <div>{strings.content.pageOf(scene.page, scene.pageCount)}</div>
          )}
          {(scene.media === 'video' || scene.media === 'audio') && (
            <div>{scene.playing ? strings.content.playing : strings.content.paused}</div>
          )}
        </section>
      )}
      {timer && scene.kind !== 'idle' && <TimerNote timer={timer} now={now} />}
    </div>
  )
}

function AttentionScene({ message }: { message: string }) {
  return (
    <section className="tp-attention" aria-live="assertive">
      <h1 className="tp-attention__message tp-attention-message"><Highlight>{message}</Highlight></h1>
      <MarkerLine className="tp-attention__underline tp-attention-mark" d="M4 12 C 120 4, 300 18, 496 8" color="#C8302A" width={10} viewBox="0 0 500 20" w="100%" h="100%" delayMs={500} preserveAspectRatio="none" />
    </section>
  )
}

function IdlePreview({ theme }: { theme: ThemePack }) {
  return (
    <section className="tp-idle">
      <SchoolMark theme={theme} size={64} />
      <div className="tp-idle__school">{theme.schoolName}</div>
    </section>
  )
}

/** Digits written with a marker; a digit that changes re-mounts and is written again (tp-rewrite). */
function Digits({ text, className }: { text: string; className: string }) {
  return (
    <div className={className}>
      {[...text].map((ch, i) => <span key={`${i}-${ch}`} className={ch === ':' ? 'tp-timer__colon' : 'tp-timer__digit tp-rewrite'}>{ch}</span>)}
    </div>
  )
}

function timerParts(timer: TimerState, now: number) {
  const ms = remainingMs(timer, now)
  const elapsed = 1 - Math.max(0, Math.min(1, ms / Math.max(1, timer.durationMs)))
  const label = timer.status === 'done' ? strings.timer.done : timer.status === 'paused' ? strings.timer.paused : null
  const warn = timer.status !== 'paused' && ms <= WARN_MS
  return { ms, elapsed, label, warn }
}

function TimerScene({ timer, now }: { timer: TimerState; now: number }) {
  const { ms, elapsed, label, warn } = timerParts(timer, now)
  const minutes = Math.round(timer.durationMs / 60_000)
  return (
    <section className={`tp-timer tp-timer--${timer.status}${warn ? ' tp-timer--warn' : ''}`} role="timer">
      <div className="tp-timer__title">
        <span>{strings.tools.timer}</span>
        {label && <span className="tp-timer__label">{label}</span>}
      </div>
      <Digits text={formatClock(ms)} className={`tp-timer__digits ${timer.status === 'done' ? 'tp-timer-done' : ''}`} />
      <div className="tp-timer__ruler">
        <Ruler fraction={elapsed} marks={4} label={strings.timer.elapsed(minutes)} />
      </div>
      <Bell ringing={timer.status === 'done'} size="calc(80 * var(--tp-u))" style={{ position: 'absolute', left: 'calc(1410 * var(--tp-u))', top: 'calc(560 * var(--tp-u))' }} />
    </section>
  )
}

/** Over attention or content: a small note in the corner with the time left. */
function TimerNote({ timer, now }: { timer: TimerState; now: number }) {
  const { ms, label, warn } = timerParts(timer, now)
  return (
    <section className={`tp-timer-note tp-sheet tp-timer--${timer.status}${warn ? ' tp-timer--warn' : ''}`} role="timer">
      <Digits text={formatClock(ms)} className={`tp-timer__digits ${timer.status === 'done' ? 'tp-timer-done' : ''}`} />
      {label && <div className="tp-timer__label">{label}</div>}
    </section>
  )
}
