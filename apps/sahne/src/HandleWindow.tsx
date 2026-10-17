import { useEffect, useRef, useState } from 'react'
import { LogicalSize, PhysicalPosition } from '@tauri-apps/api/dpi'
import { emitTo, listen } from '@tauri-apps/api/event'
import { currentMonitor, getCurrentWindow } from '@tauri-apps/api/window'
import type { BoardState, IntentType } from '@tahtapilot/protocol'
import { strings, type ThemePack } from '@tahtapilot/theme'
import { EVT_BOARD_INTENT, EVT_STATE, EVT_STATE_REQUEST, EVT_PDF_SPIKE, type BoardIntentPayload } from './bridge.ts'
import { FIELD_HANDLE, FIELD_HANDLE_RESULT, FIELD_OPEN } from './dev/fieldBridge.ts'
import { record } from './dev/fieldModel.ts'

// docs/UX.md §2: right edge, lower half, 48x160 collapsed; menu closes after 5 s idle.
const COLLAPSED = { w: 48, h: 160 }
const EXPANDED = { w: 320, h: 420 }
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

export function HandleWindow({ theme }: { theme: ThemePack }) {
  const [open, setOpen] = useState(false)
  const [state, setState] = useState<BoardState | null>(null)
  const closeTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined)
  const fieldRun = useRef<string | null>(null)
  const openRef = useRef(open)
  openRef.current = open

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
    closeTimer.current = setTimeout(() => setOpen(false), AUTO_CLOSE_MS)
  }

  const send = (type: IntentType, args?: Record<string, unknown>) => {
    const payload: BoardIntentPayload = args ? { type, args } : { type }
    void emitTo('stage', EVT_BOARD_INTENT, payload)
    setOpen(false)
  }

  if (!open) {
    return (
      <button
        className={`h-handle ${state?.controller ? 'h-handle--linked' : ''}`}
        aria-label={strings.edge.open}
        onClick={() => {
          setOpen(true)
          bumpAutoClose()
        }}
      >
        <span className="h-handle__mark">{theme.shortMark}</span>
        {state?.controller && <span className="h-handle__dot" />}
      </button>
    )
  }

  return (
    <div className={`h-menu${__ETAP_SPIKE__ ? ' h-menu--spike' : ''}`} onPointerDown={bumpAutoClose}>
      {state?.controller && (
        <button className="h-badge" onClick={() => send('lease.end')} title={strings.badge.disconnectConfirm}>
          {strings.badge.connected(state.controller.name)}
        </button>
      )}
      <button className="h-item" onClick={() => send('attention.show')}>{strings.tools.attention}</button>
      <button className="h-item" onClick={() => send('timer.start', { durationMs: 5 * 60_000 })}>
        {strings.tools.timerQuick(5)}
      </button>
      {state?.scene.kind === 'attention' && (
        <button className="h-item" onClick={() => send('attention.hide')}>{strings.tools.backToLesson}</button>
      )}
      {state?.overlays.timer && (
        <button className="h-item" onClick={() => send('timer.clear')}>{strings.tools.timerClear}</button>
      )}
      {__ETAP_SPIKE__ && (
        <button className="h-item h-item--pdf-spike" onClick={() => {
          if (__FIELD_TESTS__) void emitTo('field-tests', FIELD_OPEN)
          else void emitTo('stage', EVT_PDF_SPIKE)
          setOpen(false)
        }}>{__FIELD_TESTS__ ? strings.fieldTests.title : strings.pdfSpike.menu}</button>
      )}
      <button className="h-close" onClick={() => setOpen(false)} aria-label="Kapat">×</button>
    </div>
  )
}
