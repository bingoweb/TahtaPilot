import { Fragment, useEffect, useMemo, useRef, useState } from 'react'
import { PHONE_INTENTS_V2 } from '@tahtapilot/protocol'
import { strings } from '@tahtapilot/theme'
import { LabApi, LabApiError, selftestNames, storedLabToken } from './labApi.ts'
import type { LabBoard, LabDevice, LabImage, LabResult } from './labApi.ts'
import { DevicesPanel } from './DevicesPanel.tsx'

const targets = [
  'handle.open', 'handle.attention', 'handle.timer', 'handle.qr', 'handle.forget',
  'handle.close', 'approval.accept', 'approval.reject', 'qr.close', 'content.close',
  'confirm.yes', 'confirm.no', 'handle.screen-show',
] as const

// State model 2 boards (ADR 0020). The lease, shutting down and locking the
// screen stay the phone's: the server refuses them from the lab.
const phoneOnly: ReadonlySet<string> = new Set(['lease.end', 'power.off', 'power.reboot', 'power.cancel', 'screen.lock'])
const controllerIntents = PHONE_INTENTS_V2.filter((type) => !phoneOnly.has(type))

function errorCode(error: unknown): string {
  return error instanceof LabApiError ? error.code : 'network'
}

function formatOutput(result: LabResult): string {
  if (result.kind === 'logs' && result.data && typeof result.data === 'object' && 'lines' in result.data) {
    const entries = (result.data as { lines: unknown }).lines
    if (Array.isArray(entries)) return entries.map((entry) => JSON.stringify(entry)).join('\n')
  }
  return JSON.stringify(result, null, 2)
}

export function LabApp() {
  const [token, setToken] = useState(storedLabToken)
  const [tokenEntry, setTokenEntry] = useState('')
  const [tokenWrong, setTokenWrong] = useState(false)
  const [boards, setBoards] = useState<LabBoard[]>([])
  const [selected, setSelected] = useState('')
  const [deviceList, setDeviceList] = useState<{ board: string; token: string; devices: LabDevice[] } | null>(null)
  const [confirming, setConfirming] = useState<{ board: string; id: string } | null>(null)
  const [deviceRefresh, setDeviceRefresh] = useState(0)
  const [stateDoc, setStateDoc] = useState<unknown>(null)
  const [screen, setScreen] = useState<{ url: string; at: number } | null>(null)
  const [live, setLive] = useState(false)
  const [busy, setBusy] = useState(false)
  const [feedback, setFeedback] = useState('')
  const [output, setOutput] = useState('')
  const [target, setTarget] = useState<string>(targets[0])
  const [intent, setIntent] = useState<string>(controllerIntents[0] ?? 'screen.view')
  const [argsText, setArgsText] = useState('{}')
  const [file, setFile] = useState<File | null>(null)
  const screenUrl = useRef<string | null>(null)
  const api = useMemo(() => new LabApi(() => {
    setToken('')
    setTokenWrong(true)
    setLive(false)
  }), [])

  const showImage = (image: LabImage) => {
    const url = URL.createObjectURL(image.blob)
    if (screenUrl.current) URL.revokeObjectURL(screenUrl.current)
    screenUrl.current = url
    setScreen({ url, at: image.at })
  }

  useEffect(() => () => {
    if (screenUrl.current) URL.revokeObjectURL(screenUrl.current)
  }, [])

  useEffect(() => {
    if (!token) {
      setBoards([])
      setSelected('')
      return
    }
    let active = true
    const refresh = async () => {
      try {
        const next = await api.getBoards()
        if (!active) return
        setBoards(next)
        setSelected((current) => next.some((item) => item.board === current) ? current : (next[0]?.board ?? ''))
      } catch (error) {
        if (active && !(error instanceof LabApiError && error.status === 401)) {
          setFeedback(strings.lab.failed(errorCode(error)))
        }
      }
    }
    void refresh()
    const timer = setInterval(() => { void refresh() }, 10000)
    return () => { active = false; clearInterval(timer) }
  }, [api, token])

  useEffect(() => {
    setConfirming(null)
  }, [selected, token])

  useEffect(() => {
    if (!token || !selected) {
      setDeviceList(null)
      return
    }
    let active = true
    const refresh = async () => {
      try {
        const devices = await api.getDevices(selected)
        if (active) setDeviceList({ board: selected, token, devices })
      } catch (error) {
        if (active && !(error instanceof LabApiError && error.status === 401)) {
          setFeedback(strings.lab.failed(errorCode(error)))
        }
      }
    }
    void refresh()
    const timer = setInterval(() => { void refresh() }, 10000)
    return () => { active = false; clearInterval(timer) }
  }, [api, token, selected, deviceRefresh])

  useEffect(() => {
    setStateDoc(null)
    if (!token || !selected) return
    let active = true
    const refresh = async () => {
      try {
        const next = await api.getState(selected)
        if (active) setStateDoc(next)
      } catch (error) {
        if (!active || (error instanceof LabApiError && (error.code === 'no_state' || error.status === 401))) return
        setFeedback(strings.lab.failed(errorCode(error)))
      }
    }
    void refresh()
    const timer = setInterval(() => { void refresh() }, 2000)
    return () => { active = false; clearInterval(timer) }
  }, [api, token, selected])

  useEffect(() => {
    if (!token || !selected || !live) return
    const stop = api.startLivePolling(selected, showImage, (error) => {
      if (!(error instanceof LabApiError && error.status === 401)) {
        setFeedback(strings.lab.failed(errorCode(error)))
      }
    })
    const timeout = setTimeout(() => { setLive(false) }, 600000)
    return () => { stop(); clearTimeout(timeout) }
  }, [api, token, selected, live])

  const runCommand = async (kind: string, args: object): Promise<LabResult | null> => {
    if (!selected) return null
    setBusy(true)
    setFeedback(strings.lab.waiting)
    try {
      const result = await api.command(selected, kind, args)
      setOutput(formatOutput(result))
      if (result.shot) showImage(await api.getImage(result.shot))
      setFeedback(result.status === 'done' && result.ok !== false
        ? strings.lab.done
        : strings.lab.failed(result.error ?? result.status))
      return result
    } catch (error) {
      if (!(error instanceof LabApiError && error.status === 401)) {
        setFeedback(strings.lab.failed(errorCode(error)))
      }
      return null
    } finally {
      setBusy(false)
    }
  }

  const revokeDevice = async (id: string) => {
    if (!selected || busy || confirming?.board !== selected || confirming.id !== id) return
    setBusy(true)
    setFeedback(strings.lab.waiting)
    try {
      await api.revokeDevice(selected, id)
      setConfirming(null)
      setDeviceRefresh((current) => current + 1)
      setFeedback(strings.lab.done)
    } catch (error) {
      if (!(error instanceof LabApiError && error.status === 401)) {
        setFeedback(strings.lab.failed(errorCode(error)))
      }
    } finally {
      setBusy(false)
    }
  }

  const chooseBoard = (board: string) => {
    if (board === selected) return
    if (live && selected) {
      setLive(false)
      void api.command(selected, 'live', { seconds: 0 }).catch(() => {})
    }
    if (screenUrl.current) URL.revokeObjectURL(screenUrl.current)
    screenUrl.current = null
    setScreen(null)
    setStateDoc(null)
    setOutput('')
    setFeedback('')
    setConfirming(null)
    setSelected(board)
  }

  const toggleLive = async () => {
    if (live) {
      setLive(false)
      await runCommand('live', { seconds: 0 })
      return
    }
    const result = await runCommand('live', { seconds: 600 })
    if (result?.status === 'done' && result.ok !== false) setLive(true)
  }

  const sendFile = async () => {
    if (!selected || !file) return
    setBusy(true)
    setFeedback(strings.lab.waiting)
    try {
      const result = await api.upload(selected, file)
      setOutput(JSON.stringify(result, null, 2))
      setFeedback(strings.lab.done)
    } catch (error) {
      if (!(error instanceof LabApiError && error.status === 401)) {
        setFeedback(strings.lab.failed(errorCode(error)))
      }
    } finally {
      setBusy(false)
    }
  }

  const sendIntent = () => {
    try {
      const args: unknown = JSON.parse(argsText)
      if (!args || typeof args !== 'object' || Array.isArray(args)) throw Error('bad_request')
      void runCommand('intent', { type: intent, args })
    } catch {
      setFeedback(strings.lab.failed('bad_request'))
    }
  }

  const signOut = () => {
    if (live && selected) {
      void api.command(selected, 'live', { seconds: 0 }).catch(() => {})
    }
    setLive(false)
    api.clearToken()
    setToken('')
    setTokenWrong(false)
    setTokenEntry('')
  }

  if (!token) {
    return (
      <main className="lab lab--locked">
        <form className="lab-key" onSubmit={(event) => {
          event.preventDefault()
          const value = tokenEntry.trim()
          if (!value) return
          api.saveToken(value)
          setToken(value)
          setTokenWrong(false)
          setTokenEntry('')
        }}>
          <p className="lab-key__title">{strings.lab.title}</p>
          <label htmlFor="lab-token">{strings.lab.tokenLabel}</label>
          <input id="lab-token" type="password" autoComplete="off" value={tokenEntry}
            onChange={(event) => setTokenEntry(event.currentTarget.value)} />
          <button type="submit">{strings.lab.tokenSave}</button>
          {tokenWrong && <p role="alert">{strings.lab.tokenWrong}</p>}
        </form>
      </main>
    )
  }

  return (
    <main className="lab">
      <aside className="lab-boards">
        <header className="lab-head">
          <p className="lab-head__title">{strings.lab.title}</p>
          <button type="button" className="lab-head__out" onClick={signOut}>{strings.lab.signOut}</button>
        </header>
        {boards.map((board) => (
          <Fragment key={board.board}>
          <button type="button" className="lab-board" data-online={board.online}
            aria-pressed={selected === board.board} onClick={() => chooseBoard(board.board)}>
            <span className="lab-board__name">{board.name}</span>
            <span className="lab-board__id">{board.short}</span>
            <span className="lab-board__version">{board.version}</span>
            <span className="lab-board__lamp">{board.online ? strings.lab.online : strings.lab.offline}</span>
            {board.controlled && <span className="lab-board__phone">{strings.lab.controlled}</span>}
            {board.selftest && <span className="lab-board__selftest" data-failed={board.selftest.failed.length > 0}>{board.selftest.failed.length
              ? strings.lab.selftestFailed(board.selftest.version, selftestNames(board.selftest.failed))
              : strings.lab.selftestOk(board.selftest.version)}</span>}
          </button>
          {selected === board.board && deviceList?.board === selected && deviceList.token === token && (
            <DevicesPanel devices={deviceList.devices} busy={busy}
              confirming={confirming?.board === selected ? confirming.id : null}
              onRequest={(id) => setConfirming({ board: selected, id })}
              onConfirm={(id) => { void revokeDevice(id) }} onCancel={() => setConfirming(null)} />
          )}
          </Fragment>
        ))}
      </aside>
      {selected && (
        <section className="lab-detail">
          <div className="lab-screen" data-live={live}>
            {live && <span className="lab-live">{strings.lab.liveBadge}</span>}
            {!screen && <p className="lab-screen__empty">{strings.lab.noShot}</p>}
            {screen && (
              <>
                <img key={screen.url} src={screen.url} alt={strings.lab.shot} />
                <time>{strings.lab.shotAt(new Date(screen.at).toLocaleTimeString('tr-TR'))}</time>
              </>
            )}
          </div>
          {boards.find((board) => board.board === selected)?.online === false && <p className="lab-offline">{strings.lab.offlineNote}</p>}
          <div className="lab-actions">
            <div className="lab-keys">
              <button type="button" disabled={busy} onClick={() => { void runCommand('shot', {}) }}>{strings.lab.shot}</button>
              <button type="button" className="lab-keys__live" aria-pressed={live} disabled={busy} onClick={() => { void toggleLive() }}>
                {live ? strings.lab.liveStop : strings.lab.liveStart}
              </button>
              <button type="button" disabled={busy} onClick={() => { void runCommand('info', {}) }}>{strings.lab.info}</button>
              <button type="button" disabled={busy} onClick={() => { void runCommand('logs', { lines: 200 }) }}>{strings.lab.logs}</button>
              <button type="button" disabled={busy} onClick={() => { void runCommand('selftest', {}) }}>{strings.lab.selftest}</button>
              <button type="button" disabled={busy} onClick={() => { void runCommand('reload', {}) }}>{strings.lab.reload}</button>
            </div>
            <div className="lab-row">
              <label>
                {strings.lab.target}
                <select value={target} onChange={(event) => setTarget(event.currentTarget.value)}>
                  {targets.map((value) => <option key={value} value={value}>{value}</option>)}
                </select>
              </label>
              <button type="button" disabled={busy} onClick={() => { void runCommand('press', { target }) }}>{strings.lab.press}</button>
            </div>
            <div className="lab-row">
              <label>
                {strings.lab.intentType}
                <select value={intent} onChange={(event) => setIntent(event.currentTarget.value)}>
                  {controllerIntents.map((value) => <option key={value} value={value}>{value}</option>)}
                </select>
              </label>
              <label className="lab-row__wide">
                {strings.lab.intentArgs}
                <input value={argsText} spellCheck={false} onChange={(event) => setArgsText(event.currentTarget.value)} />
              </label>
              <button type="button" disabled={busy} onClick={sendIntent}>{strings.lab.intent}</button>
            </div>
            <div className="lab-row">
              <label className="lab-row__wide lab-file">
                <span className="lab-file__name">{file ? file.name : strings.lab.pickFile}</span>
                <input type="file" onChange={(event) => setFile(event.currentTarget.files?.[0] ?? null)} />
              </label>
              <button type="button" disabled={busy || !file} onClick={() => { void sendFile() }}>{strings.lab.send}</button>
            </div>
          </div>
          <p role="status" className="lab-feedback">{feedback}</p>
          <section className="lab-output"><h2 className="lab-label">{strings.lab.outputTitle}</h2><pre key={output}>{output}</pre></section>
          <section className="lab-state"><h2 className="lab-label">{strings.lab.stateTitle}</h2><pre>{stateDoc === null ? '' : JSON.stringify(stateDoc, null, 2)}</pre></section>
        </section>
      )}
    </main>
  )
}
