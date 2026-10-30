import { lazy, Suspense, useCallback, useEffect, useRef, useState } from 'react'
import { emit, emitTo, listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { invoke } from '@tauri-apps/api/core'
import { SceneEngine } from '@tahtapilot/core'
import { newIntentId, type BoardState, type IntentType } from '@tahtapilot/protocol'
import { ScenePresenter, useNow } from '@tahtapilot/scenes'
import { strings, type ThemePack } from '@tahtapilot/theme'
import { EVT_BOARD_INTENT, EVT_STATE, EVT_STATE_REQUEST, EVT_PDF_SPIKE, type BoardIntentPayload } from './bridge.ts'
import { FIELD_REQUEST, FIELD_RESULT, validRequest, type FieldRequest } from './dev/fieldBridge.ts'
import { EVT_IPC_IN, EVT_IPC_OUT, EVT_IPC_STATUS, PERSIST_INTERVAL_MS, SHELL_VERSION, decisionFrame, helloFrame, outFrame, parseInbound, persistFrame, releaseFrame, shouldRestartShell } from './ipcLink.ts'
import { applyStageWindow } from './windowBehavior.ts'

const PdfSpike = __ETAP_SPIKE__ ? lazy(() => import('./dev/PdfSpike.tsx')) : null
const FieldStage = __FIELD_TESTS__ ? lazy(() => import('./dev/FieldStage.tsx')) : null

function isVisible(s: BoardState): boolean {
  return s.scene.kind !== 'idle' || s.overlays.timer !== null
}

/**
 * Today every visible scene is full-screen and carries a touch control, so the
 * stage takes input whenever it is visible. Click-through (setIgnoreCursorEvents)
 * is for corner-only overlays (Faz 3: pointer/laser) and is verified in the Kapı 0 spike.
 */
/** Frames to the daemon; Rust drops them while the socket is down. */
function sendToDaemon(line: string): void {
  void emit(EVT_IPC_OUT, line)
}

function needsInput(s: BoardState): boolean {
  return isVisible(s)
}

export function StageWindow({ theme }: { theme: ThemePack }) {
  const engineRef = useRef<SceneEngine | null>(null)
  engineRef.current ??= new SceneEngine({ defaultAttentionMessage: theme.attentionMessage })
  const engine = engineRef.current

  const [state, setState] = useState<BoardState>(engine.state)
  const [pdfSpikeOpen, setPdfSpikeOpen] = useState(false)
  const [fieldRequest, setFieldRequest] = useState<FieldRequest | null>(null)
  const finishField = useCallback((data: unknown) => {
    if (!fieldRequest) return
    void emitTo('field-tests', FIELD_RESULT, { id: fieldRequest.id, data })
    if (fieldRequest.kind !== 'through') setFieldRequest(null)
  }, [fieldRequest])
  const closePdfSpike = useCallback(() => setPdfSpikeOpen(false), [])
  const now = useNow(250)

  useEffect(() => {
    if (!__FIELD_TESTS__) return
    const un = listen<unknown>(FIELD_REQUEST, (event) => {
      if (validRequest(event.payload)) setFieldRequest(event.payload.kind === 'cancel' ? null : event.payload)
    })
    return () => { void un.then((f) => f()) }
  }, [])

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
    if (out.state) {
      setState(engine.state)
      sendToDaemon(outFrame(out.state))
    }
    // Only a successful board touch reaches the server as a decision (ADR 0005).
    if (type === 'approval.decide' && out.ack.ok) {
      const { pairingId, accept } = args as { pairingId: string; accept: boolean }
      sendToDaemon(decisionFrame(pairingId, accept))
    }
    if (type === 'lease.end' && out.ack.ok) {
      sendToDaemon(releaseFrame())
    }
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
      const patch = engine.tick(Date.now())
      if (patch) {
        setState(engine.state)
        sendToDaemon(outFrame(patch))
      }
    }, 1000)
    return () => clearInterval(id)
  }, [engine])

  // Daemon link (docs/PROTOCOL.md §8): welcome restores a newer saved state,
  // intents from the server run through the same engine as board intents.
  useEffect(() => {
    const unIn = listen<string>(EVT_IPC_IN, (e) => {
      const frame = parseInbound(e.payload)
      if (!frame) return
      if (frame.t === 'sync') {
        sendToDaemon(outFrame(engine.snapshot()))
        return
      }
      if (frame.t === 'welcome') {
        let restart = false
        try {
          restart = shouldRestartShell(frame.version, SHELL_VERSION, window.localStorage)
        } catch {
          // Inaccessible storage cannot be used to guard a restart loop.
        }
        if (restart) {
          void invoke('restart_shell')
          return
        }
        if (frame.snapshot && engine.restore(frame.snapshot)) setState(engine.state)
        sendToDaemon(outFrame(engine.snapshot()))
        return
      }
      if (frame.t !== 'intent') return
      const out = engine.handle(frame.env, frame.origin, Date.now())
      sendToDaemon(outFrame(out.ack))
      if (out.state) {
        setState(engine.state)
        sendToDaemon(outFrame(out.state))
      }
    })
    const unStatus = listen<boolean>(EVT_IPC_STATUS, (e) => {
      if (e.payload) sendToDaemon(helloFrame())
    })
    void Promise.all([unIn, unStatus]).then(() => sendToDaemon(helloFrame()))
    let persistedRev = -1
    const id = setInterval(() => {
      if (engine.state.rev === persistedRev) return
      persistedRev = engine.state.rev
      sendToDaemon(persistFrame(engine.state))
    }, PERSIST_INTERVAL_MS)
    return () => {
      void unIn.then((f) => f())
      void unStatus.then((f) => f())
      clearInterval(id)
    }
  }, [engine])

  // Publish state to the handle window and apply window behaviour.
  useEffect(() => {
    void emitTo('handle', EVT_STATE, state)
    const win = getCurrentWindow()
    void applyStageWindow(win, Boolean(fieldRequest || pdfSpikeOpen || isVisible(state)), fieldRequest?.kind === 'through' || !(fieldRequest || pdfSpikeOpen || needsInput(state)))
  }, [state, pdfSpikeOpen, fieldRequest])

  if (fieldRequest && FieldStage) return <Suspense fallback={<p>{strings.fieldTests.pdfReady}</p>}><FieldStage request={fieldRequest} onComplete={finishField} /></Suspense>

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
