import { useCallback, useEffect } from 'react'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { strings } from '@tahtapilot/theme'
import AutoPdf from './AutoPdf.tsx'
import type { FieldRequest } from './fieldBridge.ts'
import './field.css'

export default function FieldStage({ request, onComplete }: { request: FieldRequest; onComplete: (data: unknown) => void }) {
  const done = useCallback((data: unknown) => onComplete(data), [onComplete])
  useEffect(() => {
    if (request.kind !== 'through') return
    let stopped = false
    void (async () => {
      const win = getCurrentWindow()
      await win.show()
      await win.setIgnoreCursorEvents(true)
      if (!stopped) done({ ready: true })
    })()
    return () => { stopped = true }
  }, [request.kind, done])
  if (request.kind === 'pdf') return <AutoPdf onComplete={done} />
  if (request.kind === 'through') return <div className="field-corner">{strings.fieldTests.corner}</div>
  return <section className="field-touch">
    <h1>{strings.fieldTests.tests.windows}</h1>
    <p>{strings.fieldTests.waitingTouch}</p>
    <button onPointerUp={(event) => {
      const pointer = event.pointerType
      const trusted = event.isTrusted
      void (async () => {
        const win = getCurrentWindow()
        done({ pointer, trusted, visible: await win.isVisible(), alwaysOnTop: await win.isAlwaysOnTop() })
      })().catch(() => done({ state: 'failed', code: 'window_query_failed' }))
    }}>{strings.fieldTests.touch}</button>
  </section>
}
