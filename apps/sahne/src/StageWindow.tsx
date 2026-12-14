import { lazy, Suspense, useCallback, useEffect, useRef, useState } from 'react'
import { emit, emitTo, listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { convertFileSrc, invoke } from '@tauri-apps/api/core'
import { SceneEngine } from '@tahtapilot/core'
import { Icon } from '@tahtapilot/assets/react'
import { newIntentId, type BoardState, type IntentType } from '@tahtapilot/protocol'
import { MarkerLine, ScenePresenter, useNow } from '@tahtapilot/scenes'
import { strings, type ThemePack } from '@tahtapilot/theme'
import { EVT_BOARD_INTENT, EVT_FORGET_ERROR, EVT_PAIRING_QR, EVT_STATE, EVT_STATE_REQUEST, EVT_PDF_SPIKE, type BoardIntentPayload } from './bridge.ts'
import { FIELD_REQUEST, FIELD_RESULT, validRequest, type FieldRequest } from './dev/fieldBridge.ts'
import { EVT_IPC_IN, EVT_IPC_OUT, EVT_IPC_STATUS, PERSIST_INTERVAL_MS, SHELL_VERSION, decisionFrame, helloFrame, inviteRequestFrame, outFrame, parseInbound, persistFrame, releaseFrame, shouldRestartShell } from './ipcLink.ts'
import { ApprovalCard } from './ApprovalCard.tsx'
import { QrCard } from './QrCard.tsx'
import { inviteLife, qrVisible, APPROVAL_TIMEOUT_MS, QR_ANSWER_TIMEOUT_MS, QR_MANUAL_MS, QR_REFRESH_MS } from './qrModel.ts'
import { applyStageWindow } from './windowBehavior.ts'
import { ContentStage, type VaultEntry } from './content/ContentStage.tsx'
import { displayedScene, hasBoardOverlay, needsInput } from './content/contentModel.ts'
import { BoardOverlays } from './BoardOverlays.tsx'
import { createIntentQueue } from './content/intentQueue.ts'
import { createPdfBackend } from './content/pdfDoc.ts'
import { loadMediaUrl } from './content/mediaUrl.ts'
import { runStageSelfTest } from './content/selfTestProbe.ts'
import { LinkToast, type LinkNotice } from './linkToast.tsx'

const PdfSpike = __ETAP_SPIKE__ ? lazy(() => import('./dev/PdfSpike.tsx')) : null
const FieldStage = __FIELD_TESTS__ ? lazy(() => import('./dev/FieldStage.tsx')) : null

function isVisible(s: BoardState): boolean {
  return s.scene.kind !== 'idle' || s.overlays.timer !== null || hasBoardOverlay(s)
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

/** 1.8e: the approval card comes before the QR view and every scene. */
function screenSize() {
  return { width: window.screen.width, height: window.screen.height, devicePixelRatio: window.devicePixelRatio }
}

function showsApproval(s: BoardState): boolean {
  return s.approval !== null
}

export function StageWindow({ theme }: { theme: ThemePack }) {
  const engineRef = useRef<SceneEngine | null>(null)
  engineRef.current ??= new SceneEngine({ defaultAttentionMessage: theme.attentionMessage })
  const engine = engineRef.current

  const [state, setState] = useState<BoardState>(engine.state)
  const scene = displayedScene(state)
  const frozen = state.overlays.screen?.mode === 'freeze'
  const displayedState = { ...state, scene }
  const [vault, setVault] = useState<{ id: string; entry: VaultEntry | null } | null>(null)
  const [incomingNotice, setIncomingNotice] = useState<BoardState['incoming']>(null)
  const [linkNotice, setLinkNotice] = useState<LinkNotice | null>(null)
  const linkNoticeTimer = useRef<ReturnType<typeof setTimeout> | null>(null)
  const [pdfSpikeOpen, setPdfSpikeOpen] = useState(false)
  const [fieldRequest, setFieldRequest] = useState<FieldRequest | null>(null)
  const finishField = useCallback((data: unknown) => {
    if (!fieldRequest) return
    void emitTo('field-tests', FIELD_RESULT, { id: fieldRequest.id, data })
    if (fieldRequest.kind !== 'through') setFieldRequest(null)
  }, [fieldRequest])
  const closePdfSpike = useCallback(() => setPdfSpikeOpen(false), [])
  const clockOffset = useRef(0)
  const [offsetMs, setOffsetMs] = useState(0)
  const boardNow = () => Date.now() + clockOffset.current
  const now = useNow(250, offsetMs)

  useEffect(() => () => {
    if (linkNoticeTimer.current !== null) clearTimeout(linkNoticeTimer.current)
  }, [])

  const showLinkNotice = (notice: LinkNotice, durationMs: number) => {
    if (linkNoticeTimer.current !== null) clearTimeout(linkNoticeTimer.current)
    setLinkNotice(notice)
    linkNoticeTimer.current = setTimeout(() => {
      linkNoticeTimer.current = null
      setLinkNotice(null)
    }, durationMs)
  }

  const openApprovedLink = (url: string) => {
    showLinkNotice('opening', 3_000)
    void invoke('open_link', { url }).catch(() => showLinkNotice('failed', 5_000))
  }

  useEffect(() => {
    if (scene.kind !== 'content') {
      setVault(null)
      return
    }
    const materialId = scene.materialId
    let active = true
    void invoke<VaultEntry | null>('vault_lookup', { materialId })
      .then((entry) => { if (active) setVault({ id: materialId, entry }) })
      .catch(() => { if (active) setVault({ id: materialId, entry: null }) })
    return () => { active = false }
  }, [scene.kind === 'content' ? scene.materialId : null])

  useEffect(() => {
    setIncomingNotice(state.incoming)
    if (!state.incoming) return
    const timer = setTimeout(() => setIncomingNotice(null), 5_000)
    return () => clearTimeout(timer)
  }, [state.incoming?.materialId, state.incoming?.status])

  // 1.7c: QR view. `paired` comes from the daemon's welcome; manual mode from the handle menu.
  const [paired, setPaired] = useState<boolean | null>(null)
  const [manualUntil, setManualUntil] = useState<number | null>(null)
  const [qrDismissed, setQrDismissed] = useState(false)
  const [invite, setInvite] = useState<{ url: string | null; error: boolean; requestedAt: number | null }>({ url: null, error: false, requestedAt: null })
  const answered = useRef(true)
  const showQr = qrVisible({ paired, sceneKind: state.scene.kind, approval: state.approval, manualUntil, dismissed: qrDismissed, now })

  useEffect(() => {
    if (!__FIELD_TESTS__) return
    const un = listen<unknown>(FIELD_REQUEST, (event) => {
      if (validRequest(event.payload)) setFieldRequest(event.payload.kind === 'cancel' ? null : event.payload)
    })
    return () => { void un.then((f) => f()) }
  }, [])

  useEffect(() => {
    const un = listen(EVT_PAIRING_QR, () => setManualUntil(boardNow() + QR_MANUAL_MS))
    return () => { void un.then((f) => f()) }
  }, [])

  // While the QR view is visible: one invite request at once and every 55 s; no answer in 10 s is an error.
  useEffect(() => {
    if (!showQr) {
      setInvite({ url: null, error: false, requestedAt: null })
      return
    }
    let answerTimer: ReturnType<typeof setTimeout> | undefined
    const request = () => {
      answered.current = false
      setInvite((v) => ({ ...v, requestedAt: boardNow() }))
      sendToDaemon(inviteRequestFrame())
      clearTimeout(answerTimer)
      answerTimer = setTimeout(() => {
        if (!answered.current) setInvite((v) => ({ ...v, error: true }))
      }, QR_ANSWER_TIMEOUT_MS)
    }
    request()
    const id = setInterval(request, QR_REFRESH_MS)
    return () => { clearInterval(id); clearTimeout(answerTimer) }
  }, [showQr])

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
      boardNow(),
    )
    if (out.state) {
      setState(engine.state)
      sendToDaemon(outFrame(out.state))
    }
    // Only a successful board touch reaches the server as a decision (ADR 0005).
    if (type === 'approval.decide' && out.ack.ok) {
      const { pairingId, accept } = args as { pairingId: string; accept: boolean }
      sendToDaemon(decisionFrame(pairingId, accept))
      setManualUntil(null)
    }
    if (type === 'lease.end' && out.ack.ok) {
      sendToDaemon(releaseFrame())
    }
  }

  useEffect(() => {
    const pairingId = state.approval?.pairingId ?? null
    if (typeof pairingId !== 'string') return
    const id = setTimeout(() => dispatch('approval.decide', { pairingId, accept: false }), APPROVAL_TIMEOUT_MS)
    return () => clearTimeout(id)
  }, [state.approval?.pairingId ?? null])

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
      const patch = engine.tick(boardNow())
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
    const runIntent = createIntentQueue()
    const unIn = listen<string>(EVT_IPC_IN, (e) => {
      const frame = parseInbound(e.payload)
      if (!frame) return
      if (frame.t === 'selftest-stage') {
        void runStageSelfTest(
          async (materialId) => {
            const entry = await invoke<VaultEntry | null>('vault_lookup', { materialId })
            return entry ? { ...entry, path: convertFileSrc(entry.path) } : null
          },
          (kind) => document.createElement(kind),
          async (url) => {
            const backend = createPdfBackend()
            try {
              const response = await fetch(url)
              if (!response.ok) throw new Error('stage selftest pdf fetch failed')
              const doc = await backend.open(new Uint8Array(await response.arrayBuffer()))
              try {
                return doc.total
              } finally {
                await doc.destroy()
              }
            } finally {
              backend.destroy()
            }
          },
          (path) => loadMediaUrl(path),
        ).then((result) => {
          sendToDaemon(JSON.stringify({ t: 'selftest-stage-result', ...result }))
        }).catch(() => {
          sendToDaemon(JSON.stringify({ t: 'selftest-stage-result', pdfPages: 0, video: false, audio: false }))
        })
        return
      }
      if (frame.t === 'sync') {
        sendToDaemon(outFrame(engine.snapshot()))
        return
      }
      if (frame.t === 'invite') {
        answered.current = true
        setInvite((v) => ({ ...v, url: frame.url, error: false }))
        return
      }
      if (frame.t === 'invite-error') {
        answered.current = true
        setInvite((v) => ({ ...v, error: true }))
        return
      }
      if (frame.t === 'forget-error') {
        void emitTo('handle', EVT_FORGET_ERROR)
        return
      }
      if (frame.t === 'clock') {
        clockOffset.current = frame.offsetMs
        setOffsetMs(frame.offsetMs)
        return
      }
      if (frame.t === 'welcome') {
        setPaired(frame.paired)
        if (frame.clockOffsetMs !== null) {
          clockOffset.current = frame.clockOffsetMs
          setOffsetMs(frame.clockOffsetMs)
        }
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
      void runIntent(async () => {
        const deliver = () => {
          const out = engine.handle(frame.env, frame.origin, boardNow())
          sendToDaemon(outFrame(out.ack))
          if (out.state) {
            setState(engine.state)
            sendToDaemon(outFrame(out.state))
          }
          if (frame.env.type === 'content.link' && out.ack.ok) {
            openApprovedLink((frame.env.args as { url: string }).url)
          }
        }
        if (frame.origin === 'controller' && frame.env.type === 'content.open') {
          const args = frame.env.args as { materialId?: unknown; media?: unknown }
          if (typeof args.materialId === 'string') {
            const missing = () => sendToDaemon(outFrame({ v: 1, kind: 'ack', id: frame.env.id,
              ok: false, code: 'invalid_state', message: 'material missing' }))
            await invoke<VaultEntry | null>('vault_lookup', { materialId: args.materialId })
              .then((entry) => { if (!entry || entry.media !== args.media) missing(); else deliver() })
              .catch(missing)
            return
          }
        }
        deliver()
      })
    })
    const unStatus = listen<boolean>(EVT_IPC_STATUS, (e) => {
      if (e.payload) sendToDaemon(helloFrame(screenSize()))
    })
    void Promise.all([unIn, unStatus]).then(() => sendToDaemon(helloFrame(screenSize())))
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
    const overlay = showQr || showsApproval(state)
    void applyStageWindow(win, Boolean(fieldRequest || pdfSpikeOpen || overlay || linkNotice || isVisible(state)), fieldRequest?.kind === 'through' || !(fieldRequest || pdfSpikeOpen || overlay || needsInput(state)))
  }, [state, pdfSpikeOpen, fieldRequest, showQr, linkNotice])

  if (fieldRequest && FieldStage) return <Suspense fallback={<p>{strings.fieldTests.pdfReady}</p>}><FieldStage request={fieldRequest} onComplete={finishField} /></Suspense>

  if (pdfSpikeOpen && PdfSpike) return (
    <Suspense fallback={<div className="s-stage">{strings.pdfSpike.working}</div>}>
      <PdfSpike onClose={closePdfSpike} />
    </Suspense>
  )

  if (state.approval) {
    const { pairingId } = state.approval
    return <ApprovalCard approval={state.approval} onDecide={(accept) => dispatch('approval.decide', { pairingId, accept })} />
  }

  if (showQr) {
    // D93: the QR view always has a close button; the handle menu brings it back.
    const closeQr = () => { setManualUntil(null); setQrDismissed(true) }
    return <QrCard theme={theme} url={invite.url} error={invite.error} life={inviteLife(invite.requestedAt ?? now, now)} onClose={closeQr} />
  }

  return (
    <div className="s-stage">
      {/* 2.4v: the painted white board (aluminium frame and marker tray) behind content. */}
      {scene.kind === 'content' && <div className="s-board" aria-hidden="true"><span className="s-board__tray" /></div>}
      {scene.kind === 'content' ? (
        vault?.id === scene.materialId && (
          <ContentStage key={scene.materialId} scene={scene} entry={vault.entry} dispatch={frozen ? () => {} : dispatch}
            from={state.controller?.name ?? null} />
        )
      ) : <ScenePresenter state={displayedState} theme={theme} now={now} mode="board" />}
      {/* 2.4v: the corner timer note stays visible over content. */}
      {scene.kind === 'content' && state.overlays.timer && (
        <div className="s-content-timer"><ScenePresenter state={displayedState} theme={theme} now={now} mode="board" /></div>
      )}
      {incomingNotice && (
        <div className={`s-content-notice tp-magnet-in${incomingNotice.status === 'failed' ? ' s-content-notice--failed' : ''}`}>
          <span className={`s-pin s-pin--top tp-magnet-snap ${incomingNotice.status === 'failed' ? 's-pin--kirmizi' : 's-pin--mavi'}`} />
          <span className="s-content-notice__icon">
            {incomingNotice.status === 'failed' ? <Icon name="uyari" size={40} /> : <span className="s-doodle s-doodle--kagit" />}
            {incomingNotice.status !== 'failed' && <MarkerLine loop d="M50 6 C 80 6, 94 26, 92 50 C 90 76, 70 94, 46 92 C 20 90, 6 72, 8 48 C 10 24, 26 8, 54 8"
              color="#1D3F9E" width={5} viewBox="0 0 100 100" w="100%" h="100%" className="s-content-notice__circle" />}
          </span>
          {incomingNotice.status === 'failed' ? strings.content.failedOnBoard :
            incomingNotice.status === 'converting' ? strings.content.converting : strings.content.downloading}
        </div>
      )}
      {linkNotice && <LinkToast notice={linkNotice} />}
      {needsInput(state) && (
        <div className="s-stage__controls">
          {scene.kind === 'attention' && (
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
      <BoardOverlays state={state} theme={theme} now={now} dispatch={dispatch} />
    </div>
  )
}
