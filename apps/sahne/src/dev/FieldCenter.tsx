import { useCallback, useEffect, useRef, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { emitTo, listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { Icon } from '@tahtapilot/assets/react'
import { strings } from '@tahtapilot/theme'
import AutoPdf from './AutoPdf.tsx'
import { createReport, networkDiagnosis, record, reportMarkdown, restoreReport, testIds, webkitMedia, type FieldReport, type TestId, type TestResult } from './fieldModel.ts'
import { FIELD_OPEN, FIELD_REQUEST, handleProbe, nativeField, nativeProbe, stageProbe } from './fieldBridge.ts'
import { windowEvidencePassed } from './windowEvidence.ts'
import './field.css'

const s = strings.fieldTests
const storageKey = 'tp-field-report-v1'
function initialReport() {
  try { const saved = restoreReport(localStorage.getItem(storageKey)); if (saved) return saved } catch { /* Storage may be unavailable. */ }
  return createReport(crypto.randomUUID(), new Date().toISOString())
}
function wrongProduct(data: unknown): boolean {
  return record(data) && Array.isArray(data.endpoints) && data.endpoints.some((endpoint: unknown) => record(endpoint) && Array.isArray(endpoint.checks) && endpoint.checks.some((check: unknown) => record(check) && check.code === 'wrong_product'))
}

export default function FieldCenter() {
  const [report, setReport] = useState(initialReport)
  const latest = useRef(report)
  const [busy, setBusy] = useState(false)
  const [path, setPath] = useState('')
  const [saveError, setSaveError] = useState(false)
  const [phase, setPhase] = useState<'stage' | 'through' | 'observe' | 'handle' | null>(null)
  const [previewPdf, setPreviewPdf] = useState(false)
  const previewResolve = useRef<((data: unknown) => void) | null>(null)
  const throughResolve = useRef<((data: unknown) => void) | null>(null)
  const observeResolve = useRef<((value: string) => void) | null>(null)
  const saveQueue = useRef(Promise.resolve(''))
  const selfCheck = useRef<(() => Promise<void>) | null>(null)
  const selfStarted = useRef(false)
  const interaction = useRef<HTMLElement>(null)

  useEffect(() => { interaction.current?.scrollIntoView({ block: 'start' }) }, [phase])

  const save = useCallback(async (snapshot: FieldReport) => {
    if (!nativeField) return ''
    const operation = saveQueue.current.catch(() => '').then(() => invoke<string>('save_field_report', { sessionId: snapshot.id, contents: reportMarkdown(snapshot) }))
    saveQueue.current = operation
    try { const nextPath = await operation; setPath(nextPath); setSaveError(false); return nextPath }
    catch { setSaveError(true); return '' }
  }, [])

  useEffect(() => {
    try { localStorage.setItem(storageKey, JSON.stringify(report)) } catch { /* Native report remains available. */ }
    const timer = setTimeout(() => void save(report), 200)
    return () => clearTimeout(timer)
  }, [report, save])

  useEffect(() => {
    if (!nativeField) return
    const un = listen(FIELD_OPEN, () => {
      const win = getCurrentWindow()
      void win.show().then(() => win.setFocus())
    })
    const self = listen('tp://field-selftest', () => {
      if (!selfStarted.current) { selfStarted.current = true; void selfCheck.current?.() }
    })
    void self.then(() => invoke('field_ready')).catch(() => { /* Developer self-test is optional. */ })
    return () => { void un.then((f) => f()); void self.then((f) => f()) }
  }, [])

  const setResult = (id: TestId, result: TestResult) => {
    const next = { ...latest.current, tests: { ...latest.current.tests, [id]: { ...result, at: new Date().toISOString() } } }
    latest.current = next
    setReport(next)
  }
  const previewDone = useCallback((data: unknown) => { previewResolve.current?.(data); previewResolve.current = null; setPreviewPdf(false) }, [])

  const runWindows = async (): Promise<TestResult> => {
    if (!nativeField) return { state: 'blocked', code: 'native_required' }
    const initial: unknown = await invoke('field_window_snapshot')
    setPhase('stage')
    const touch = await stageProbe('touch')
    setResult('windows', { state: 'running', code: 'touch_complete', data: { initial, touch } })
    await stageProbe('through')
    setPhase('through')
    const through = await new Promise<unknown>((resolve) => { throughResolve.current = resolve })
    await emitTo('stage', FIELD_REQUEST, { id: crypto.randomUUID(), kind: 'cancel' })
    setPhase('observe')
    const observation = await new Promise<string>((resolve) => { observeResolve.current = resolve })
    setPhase('handle')
    const handle = await handleProbe()
    setPhase(null)
    const passed = windowEvidencePassed(touch, through, observation, handle)
    return { state: passed ? 'passed' : observation === 'bad' ? 'failed' : 'warning', code: passed ? 'ok' : observation === 'bad' ? 'window_issue' : 'physical_confirmation_needed', data: { initial, touch, through, observation, handle } }
  }

  const execute = async (id: TestId) => {
    setResult(id, { state: 'running', code: 'running' })
    try {
      if (id === 'system' || id === 'network') {
        if (!nativeField) setResult(id, { state: 'blocked', code: 'native_required' })
        else {
          const data = await nativeProbe(id)
          if (id === 'system') {
            data.windowSnapshot = await invoke('field_window_snapshot')
            data.media = webkitMedia((mime) => document.createElement('video').canPlayType(mime))
          }
          const state = data.state === 'passed' ? 'passed' : data.state === 'warning' ? 'warning' : data.state === 'blocked' ? 'blocked' : 'failed'
          setResult(id, { state, code: wrongProduct(data) ? 'wrong_product' : state === 'passed' ? 'ok' : 'requirements_not_met', data })
        }
      } else if (id === 'pdf') {
        const data = nativeField ? await stageProbe('pdf') : await new Promise<unknown>((resolve) => { previewResolve.current = resolve; setPreviewPdf(true) })
        setResult(id, { state: record(data) && data.state === 'passed' ? (nativeField ? 'passed' : 'warning') : 'failed', code: nativeField ? 'pdf_measured' : 'browser_preview', data })
      } else setResult(id, await runWindows())
    } catch (error) {
      setPhase(null)
      if (nativeField) void emitTo('stage', FIELD_REQUEST, { id: crypto.randomUUID(), kind: 'cancel' })
      setResult(id, { state: 'failed', code: error instanceof Error ? error.message : 'test_failed', data: latest.current.tests[id].data })
    }
    await save(latest.current)
  }
  const run = async (ids: readonly TestId[]) => {
    if (busy) return
    setBusy(true)
    try { for (const id of ids) await execute(id) } finally { setBusy(false) }
  }
  const exportReport = async () => {
    if (nativeField && await save(latest.current)) return
    const url = URL.createObjectURL(new Blob([reportMarkdown(latest.current)], { type: 'text/markdown;charset=utf-8' }))
    const link = document.createElement('a')
    link.href = url
    link.download = `TahtaPilot-Saha-Raporu-${latest.current.id}.md`
    link.click()
    setTimeout(() => URL.revokeObjectURL(url), 1000)
  }
  selfCheck.current = async () => {
    if (busy) return
    const next: FieldReport = { ...latest.current, purpose: 'developer-selftest' }
    latest.current = next; setReport(next)
    await run(['system', 'network', 'pdf'])
    await save(latest.current)
    await invoke('quit_field_tests')
  }

  return <main className="field-center">
    <h1>{s.title}</h1><p>{s.intro}</p>
    {!nativeField && <p>{s.browser}</p>}
    <div className="field-actions">
      <button className="field-primary" disabled={busy} onClick={() => void run(['system', 'network', 'pdf', 'windows'])}>{s.all}</button>
      <button disabled={busy} onClick={() => void exportReport()}>{s.export}</button>
      <button disabled={busy} onClick={() => {
        const next = createReport(crypto.randomUUID(), new Date().toISOString()); latest.current = next; setReport(next); setPath('')
      }}>{s.fresh}</button>
      {nativeField && <button disabled={busy} onClick={() => void save(latest.current).then(() => invoke('quit_field_tests'))}>{s.quit}</button>}
    </div>
    {phase && <section ref={interaction} className="field-interaction" aria-live="polite">
      <p>{phase === 'stage' ? s.waitingTouch : phase === 'through' ? s.corner : phase === 'handle' ? s.handle : s.observe}</p>
      {phase === 'through' && <button onPointerUp={(event) => {
        const pointer = event.pointerType, trusted = event.isTrusted
        void invoke<unknown>('field_window_snapshot').then((snapshot) => {
          const stage = record(snapshot) && Array.isArray(snapshot.windows) ? snapshot.windows.find((w: unknown) => record(w) && w.label === 'stage') : null
          throughResolve.current?.({ pointer, trusted, stageVisible: record(stage) && stage.visible === true, stageOnTop: record(stage) && stage.alwaysOnTop === true, snapshot })
          throughResolve.current = null
        }).catch(() => { throughResolve.current?.({ state: 'failed' }); throughResolve.current = null })
      }}>{s.through}</button>}
      {phase === 'observe' && <div className="field-actions">{(['good', 'bad', 'unknown'] as const).map((value) => <button key={value} onClick={() => { observeResolve.current?.(value); observeResolve.current = null }}>{value === 'good' ? s.looksGood : value === 'bad' ? s.looksBad : s.notObserved}</button>)}</div>}
    </section>}
    <div className="field-grid">{testIds.map((id) => {
      const result = report.tests[id]
      return <section className="field-card" key={id} data-state={result.state}>
        <h2>{id === 'system' ? <Icon name="bilgi" /> : id === 'network' ? <Icon name="baglanti" /> : id === 'pdf' ? <Icon name="pdf" /> : <Icon name="tahta" />}{s.tests[id]}</h2>
        <p>{s.hints[id]}</p><p role="status">{s.states[result.state]}</p>
        {result.code === 'wrong_product' && <p>{s.wrongProduct}</p>}
        {id === 'network' && networkDiagnosis(report) && <p>{s.diagnosisLabel}: {networkDiagnosis(report)}</p>}
        {result.code === 'interrupted' && <p>{s.interrupted}</p>}
        {result.code === 'physical_confirmation_needed' && <p>{s.pointerWarning}</p>}
        {result.state === 'failed' && result.code !== 'interrupted' && <p>{s.failed}</p>}
        <button disabled={busy} onClick={() => void run([id])} aria-label={`${s.tests[id]} · ${s.start}`}>{s.start}</button>
        {result.data !== undefined && <details><summary>{s.detail}</summary><pre>{JSON.stringify(result.data, null, 2)}</pre></details>}
      </section>
    })}</div>
    <section className="field-report" aria-live="polite">{(nativeField || saveError || path) && <p>{saveError ? s.saveError : path ? s.saved(path) : s.saving}</p>}<p>{s.send}</p></section>
    {previewPdf && <AutoPdf onComplete={previewDone} />}
  </main>
}
