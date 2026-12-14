import { useEffect, useRef, useState, type CSSProperties } from 'react'
import { LogicalSize, PhysicalPosition } from '@tauri-apps/api/dpi'
import { emit, emitTo, listen } from '@tauri-apps/api/event'
import { currentMonitor, getCurrentWindow } from '@tauri-apps/api/window'
import { Icon } from '@tahtapilot/assets/react'
import type { BoardState, IntentType } from '@tahtapilot/protocol'
import { strings, type ThemePack } from '@tahtapilot/theme'
import { EVT_BOARD_INTENT, EVT_FORGET_ERROR, EVT_FULLSCREEN, EVT_FULLSCREEN_REQUEST, EVT_PAIRING_QR, EVT_STATE, EVT_STATE_REQUEST, EVT_PDF_SPIKE, type BoardIntentPayload } from './bridge.ts'
import { EVT_IPC_OUT, forgetDevicesFrame } from './ipcLink.ts'
import { FIELD_HANDLE, FIELD_HANDLE_RESULT, FIELD_OPEN } from './dev/fieldBridge.ts'
import { record } from './dev/fieldModel.ts'
import { HANDLE_HIDE_MS, handleVisible } from './windowBehavior.ts'
import { extraHandleItems } from './handleMenu.ts'

// docs/UX.md §2: right edge, lower half; menu closes after 5 s idle.
// Slim 28x120 tab since 2026-11-12 (user: the 48x160 handle took too much room).
const COLLAPSED = { w: 28, h: 120 }
const EXPANDED = { w: 320, h: 500 }
const AUTO_CLOSE_MS = 5_000
const VERTICAL_ANCHOR = 0.55 // fraction of screen height for the window's top edge

async function placeWindow(size: { w: number; h: number }) {
  const win = getCurrentWindow()
  const mon = await currentMonitor()
  if (!mon) return
  await win.setSize(new LogicalSize(size.w, size.h))
  const scale = mon.scaleFactor
  const x = mon.position.x + mon.size.width - Math.round(size.w * scale)
  const y = mon.position.y + Math.round(mon.size.height * VERTICAL_ANCHOR)
  const maxY = mon.position.y + mon.size.height - Math.round(size.h * scale)
  await win.setPosition(new PhysicalPosition(x, Math.min(y, maxY)))
}

type Confirmation = 'disconnect' | 'forget' | null

export function HandleWindow(_props: { theme: ThemePack }) {
  const [open, setOpen] = useState(false)
  const [state, setState] = useState<BoardState | null>(null)
  const [confirmation, setConfirmation] = useState<Confirmation>(null)
  const [forgetError, setForgetError] = useState(false)
  const [fullscreen, setFullscreen] = useState(false)
  const [hiddenUntil, setHiddenUntil] = useState(0)
  const hideTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined)
  const closeTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined)
  const errorTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined)
  const hintShown = useRef(false)
  const fieldRun = useRef<string | null>(null)
  const openRef = useRef(open)
  openRef.current = open

  useEffect(() => {
    hintShown.current = true
    return () => {
      clearTimeout(closeTimer.current)
      clearTimeout(errorTimer.current)
      clearTimeout(hideTimer.current)
    }
  }, [])

  useEffect(() => {
    const un = listen<boolean>(EVT_FULLSCREEN, (e) => {
      const full = e.payload === true
      setFullscreen(full)
      if (full) {
        clearTimeout(closeTimer.current)
        setConfirmation(null)
        setOpen(false)
      }
    })
    void un.then(() => emit(EVT_FULLSCREEN_REQUEST))
    return () => { void un.then((f) => f()) }
  }, [])

  const visible = handleVisible({ fullscreen, open, hiddenUntil, now: Date.now() })
  useEffect(() => {
    const win = getCurrentWindow()
    void (visible ? win.show() : win.hide())
  }, [visible])

  useEffect(() => {
    const un = listen(EVT_FORGET_ERROR, () => {
      setForgetError(true)
      setConfirmation(null)
      setOpen(true)
      clearTimeout(errorTimer.current)
      errorTimer.current = setTimeout(() => setForgetError(false), AUTO_CLOSE_MS)
      bumpAutoClose()
    })
    return () => { void un.then((f) => f()) }
  }, [])

  useEffect(() => {
    if (!__FIELD_TESTS__) return
    const un = listen<unknown>(FIELD_HANDLE, (event) => {
      if (!record(event.payload) || typeof event.payload.id !== 'string') return
      fieldRun.current = event.payload.id
      if (openRef.current) void emitTo('field-tests', FIELD_HANDLE_RESULT, { id: fieldRun.current, open: true })
      setOpen(true)
      bumpAutoClose()
    })
    return () => { void un.then((f) => f()) }
  }, [])

  useEffect(() => {
    const un = listen<BoardState>(EVT_STATE, (e) => setState(e.payload))
    void emitTo('stage', EVT_STATE_REQUEST)
    return () => void un.then((f) => f())
  }, [])

  useEffect(() => {
    const runId = fieldRun.current
    void placeWindow(open ? EXPANDED : COLLAPSED).then(() => {
      if (__FIELD_TESTS__ && runId && fieldRun.current === runId) {
        void emitTo('field-tests', FIELD_HANDLE_RESULT, { id: runId, open })
        if (!open) fieldRun.current = null
      }
    })
  }, [open])

  const bumpAutoClose = () => {
    clearTimeout(closeTimer.current)
    closeTimer.current = setTimeout(() => {
      setOpen(false)
      setConfirmation(null)
    }, AUTO_CLOSE_MS)
  }

  const closeMenu = () => {
    clearTimeout(closeTimer.current)
    setConfirmation(null)
    setOpen(false)
  }

  const send = (type: IntentType, args?: Record<string, unknown>) => {
    const payload: BoardIntentPayload = args ? { type, args } : { type }
    void emitTo('stage', EVT_BOARD_INTENT, payload)
    closeMenu()
  }

  const openQr = () => {
    void emitTo('stage', EVT_PAIRING_QR)
    closeMenu()
  }

  const hideHandle = () => {
    const until = Date.now() + HANDLE_HIDE_MS
    clearTimeout(hideTimer.current)
    hideTimer.current = setTimeout(() => setHiddenUntil(0), HANDLE_HIDE_MS)
    setHiddenUntil(until)
    closeMenu()
  }

  const forgetPhones = () => {
    setForgetError(false)
    void emit(EVT_IPC_OUT, forgetDevicesFrame())
    closeMenu()
  }

  if (!open) {
    return (
      <button
        data-lab="handle.open"
        className={`h-handle${state?.controller ? ' h-handle--linked' : ''}${!hintShown.current ? ' tp-handle-hint' : ''}`}
        aria-label={strings.edge.open}
        onClick={() => {
          setOpen(true)
          bumpAutoClose()
        }}
      >
        <span className="h-handle__grooves" aria-hidden="true"><span /><span /><span /></span>
        {state?.controller && <span className="h-handle__dot tp-badge-connect" />}
      </button>
    )
  }

  let itemIndex = 0
  const nextStyle = (): CSSProperties => ({ '--i': itemIndex++ }) as CSSProperties
  return (
    <div className={`h-menu${__ETAP_SPIKE__ ? ' h-menu--spike' : ''}`} onPointerDown={bumpAutoClose}>
      {state?.controller && (
        <button className="h-badge" onClick={() => setConfirmation('disconnect')} title={strings.badge.disconnectConfirm}>
          <Icon name="telefon" size={32} />
          {strings.badge.connected(state.controller.name)}
        </button>
      )}
      {confirmation === 'disconnect' && state?.controller && (
        <div className="h-confirm">
          <p>{strings.badge.disconnectConfirm}</p>
          <div className="h-confirm__actions">
            <button data-lab="confirm.yes" onClick={() => send('lease.end')}>{strings.badge.disconnect}</button>
            <button data-lab="confirm.no" onClick={() => setConfirmation(null)}>{strings.badge.keep}</button>
          </div>
        </div>
      )}
      {extraHandleItems(state).map((item) => (
        <button key={item.lab} data-lab={item.lab} className="h-item tp-arc-item" style={nextStyle()} onClick={() => send(item.type, item.args)}>
          {item.label}
        </button>
      ))}
      <button data-lab="handle.attention" className="h-item tp-arc-item" style={nextStyle()} onClick={() => send('attention.show')}>
        <Icon name="dikkat" size={32} />{strings.tools.attention}
      </button>
      <button data-lab="handle.timer" className="h-item tp-arc-item" style={nextStyle()} onClick={() => send('timer.start', { durationMs: 5 * 60_000 })}>
        <Icon name="sayac" size={32} />
        {strings.tools.timerQuick(5)}
      </button>
      {state?.scene.kind === 'attention' && (
        <button className="h-item tp-arc-item" style={nextStyle()} onClick={() => send('attention.hide')}>
          <Icon name="dikkat" size={32} />{strings.tools.backToLesson}
        </button>
      )}
      {state?.overlays.timer && (
        <button className="h-item tp-arc-item" style={nextStyle()} onClick={() => send('timer.clear')}>
          <Icon name="kapat" size={32} />{strings.tools.timerClear}
        </button>
      )}
      <button data-lab="handle.qr" className="h-item tp-arc-item" style={nextStyle()} onClick={openQr}>
        <Icon name="qr" size={32} />{strings.edge.connectPhone}
      </button>
      {__ETAP_SPIKE__ && (
        <button className="h-item h-item--pdf-spike" onClick={() => {
          if (__FIELD_TESTS__) void emitTo('field-tests', FIELD_OPEN)
          else void emitTo('stage', EVT_PDF_SPIKE)
          closeMenu()
        }}>{__FIELD_TESTS__ ? strings.fieldTests.title : strings.pdfSpike.menu}</button>
      )}
      <button data-lab="handle.close" className="h-close tp-arc-item" style={nextStyle()} onClick={closeMenu}>
        <Icon name="kapat" size={32} />{strings.edge.close}
      </button>
      <button data-lab="handle.hide" className="h-close tp-arc-item" style={nextStyle()} onClick={hideHandle}>
        <Icon name="tutamac" size={32} />{strings.edge.hide}
      </button>
      {/* D82w: the destructive action sits last, apart from the everyday items. */}
      <button data-lab="handle.forget" className="h-item h-item--danger tp-arc-item" style={nextStyle()} onClick={() => setConfirmation('forget')}>
        <Icon name="telefon" size={32} />{strings.edge.forgetPhones}
      </button>
      {confirmation === 'forget' && (
        <div className="h-confirm">
          <p>{strings.edge.forgetConfirm}</p>
          <div className="h-confirm__actions">
            <button data-lab="confirm.yes" className="h-confirm__danger" onClick={forgetPhones}>{strings.edge.forgetYes}</button>
            <button data-lab="confirm.no" onClick={() => setConfirmation(null)}>{strings.badge.keep}</button>
          </div>
        </div>
      )}
      {forgetError && <p className="h-forget-error" role="alert">{strings.edge.forgetError}</p>}
    </div>
  )
}
