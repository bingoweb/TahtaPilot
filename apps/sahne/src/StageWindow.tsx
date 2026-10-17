import { lazy, Suspense, useCallback, useEffect, useRef, useState } from 'react'
import { emitTo, listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { SceneEngine } from '@tahtapilot/core'
import { newIntentId, type BoardState, type IntentType } from '@tahtapilot/protocol'
import { ScenePresenter, useNow } from '@tahtapilot/scenes'
import { strings, type ThemePack } from '@tahtapilot/theme'
import { EVT_BOARD_INTENT, EVT_STATE, EVT_STATE_REQUEST, EVT_PDF_SPIKE, type BoardIntentPayload } from './bridge.ts'

const PdfSpike = __ETAP_SPIKE__ ? lazy(() => import('./dev/PdfSpike.tsx')) : null

function isVisible(s: BoardState): boolean {
  return s.scene.kind !== 'idle' || s.overlays.timer !== null
}

/**
 * Today every visible scene is full-screen and carries a touch control, so the
 * stage takes input whenever it is visible. Click-through (setIgnoreCursorEvents)
 * is for corner-only overlays (Faz 3: pointer/laser) and is verified in the Kapı 0 spike.
 */
function needsInput(s: BoardState): boolean {
  return isVisible(s)
}

export function StageWindow({ theme }: { theme: ThemePack }) {
  const engineRef = useRef<SceneEngine | null>(null)
  engineRef.current ??= new SceneEngine({ defaultAttentionMessage: theme.attentionMessage })
  const engine = engineRef.current

  const [state, setState] = useState<BoardState>(engine.state)
  const [pdfSpikeOpen, setPdfSpikeOpen] = useState(false)
  const closePdfSpike = useCallback(() => setPdfSpikeOpen(false), [])
  const now = useNow(250)

  useEffect(() => {
    if (!__ETAP_SPIKE__) return
    const un = listen(EVT_PDF_SPIKE, () => setPdfSpikeOpen(true))
    return () => { void un.then((f) => f()) }
  }, [])

  // Single entry point for every state change in this window.
  const dispatch = (type: IntentType, args: Record<string, unknown> = {}) => {
    const out = engine.handle(
      { v: 1, kind: 'intent', id: newIntentId(), baseRev: engine.state.rev, type, args },
      'board',
      Date.now(),
    )
    if (out.state) setState(engine.state)
    // TODO(faz-1): forward out.ack / out.state to the daemon over IPC.
  }

  // Board intents from the handle window.
  useEffect(() => {
    const un = listen<BoardIntentPayload>(EVT_BOARD_INTENT, (e) => dispatch(e.payload.type, e.payload.args))
    const unReq = listen(EVT_STATE_REQUEST, () => void emitTo('handle', EVT_STATE, engine.state))
    return () => {
      void un.then((f) => f())
      void unReq.then((f) => f())
    }
    // Registered once: dispatch only touches the engine ref, which never changes.
  }, [])

  // Clock: settle finished timers.
  useEffect(() => {
    const id = setInterval(() => {
      if (engine.tick(Date.now())) setState(engine.state)
    }, 1000)
    return () => clearInterval(id)
  }, [engine])

  // Publish state to the handle window and apply window behaviour.
  useEffect(() => {
    void emitTo('handle', EVT_STATE, state)
    const win = getCurrentWindow()
    void (pdfSpikeOpen || isVisible(state) ? win.show() : win.hide())
    void win.setIgnoreCursorEvents(!(pdfSpikeOpen || needsInput(state)))
  }, [state, pdfSpikeOpen])

  if (pdfSpikeOpen && PdfSpike) return (
    <Suspense fallback={<div className="s-stage">{strings.pdfSpike.working}</div>}>
      <PdfSpike onClose={closePdfSpike} />
    </Suspense>
  )

  return (
    <div className="s-stage">
      <ScenePresenter state={state} theme={theme} now={now} mode="board" />
      {needsInput(state) && (
        <div className="s-stage__controls">
          {state.scene.kind === 'attention' && (
            <button className="s-btn s-btn--primary" onClick={() => dispatch('attention.hide')}>
              {strings.tools.backToLesson}
            </button>
          )}
          {state.overlays.timer && (
            <button className="s-btn" onClick={() => dispatch('timer.clear')}>
              {strings.tools.timerClear}
            </button>
          )}
        </div>
      )}
    </div>
  )
}
