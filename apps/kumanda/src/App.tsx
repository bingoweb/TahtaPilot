import { useEffect, useRef, useState, type CSSProperties } from 'react'
import type { BoardState, IntentType, TimerState } from '@tahtapilot/protocol'
import { Icon, Illustration } from '@tahtapilot/assets/react'
import { Credit, ScenePresenter, SchoolMark, remainingMs, useNow } from '@tahtapilot/scenes'
import { strings, type ThemePack } from '@tahtapilot/theme'
import type { BoardLink, LinkStatus } from './link/BoardLink.ts'
import { ackMessage, showOfflineScreen } from './feedback.ts'

type Tab = 'live' | 'tools' | 'bag'
type StandbyReason = 'replaced' | 'ended' | null
type Send = (action: string, type: IntentType, args?: Record<string, unknown>) => Promise<void>

export function App({ link, theme }: { link: BoardLink; theme: ThemePack }) {
  const [state, setState] = useState<BoardState | null>(null)
  const [status, setStatus] = useState<LinkStatus>('connecting')
  const [boardName, setBoardName] = useState<string>(strings.app.name)
  const [standbyReason, setStandbyReason] = useState<StandbyReason>(null)
  const [offlineVisible, setOfflineVisible] = useState(false)
  const [tab, setTab] = useState<Tab>('live')
  const [error, setError] = useState<string | null>(null)
  const [confirmed, setConfirmed] = useState<ReadonlySet<string>>(() => new Set())
  const confirmTimers = useRef(new Map<string, ReturnType<typeof setTimeout>>())
  const errorTimer = useRef<ReturnType<typeof setTimeout> | null>(null)
  const mounted = useRef(true)
  const now = useNow(250, link.clockOffsetMs())

  useEffect(() => link.subscribe(setState, (next) => {
    setStatus(next)
    setBoardName(next === 'board-online' || next === 'board-waiting'
      ? link.boardName?.() || strings.app.name
      : strings.app.name)
    if (next !== 'standby') setStandbyReason(null)
  }), [link])

  useEffect(() => {
    link.onReplaced?.(() => setStandbyReason('replaced'))
    link.onEnded?.(() => setStandbyReason('ended'))
    return () => {
      link.onReplaced?.(() => {})
      link.onEnded?.(() => {})
    }
  }, [link])

  useEffect(() => {
    setOfflineVisible(false)
    if (status !== 'offline') return
    const since = Date.now()
    const timeout = setTimeout(() => setOfflineVisible(showOfflineScreen(since, Date.now())), 5_000)
    return () => clearTimeout(timeout)
  }, [status])

  useEffect(() => {
    mounted.current = true
    return () => {
      mounted.current = false
      for (const timeout of confirmTimers.current.values()) clearTimeout(timeout)
      confirmTimers.current.clear()
      if (errorTimer.current !== null) clearTimeout(errorTimer.current)
    }
  }, [])

  const reportError = (code: string) => {
    setError(ackMessage(code))
    if (errorTimer.current !== null) clearTimeout(errorTimer.current)
    errorTimer.current = setTimeout(() => {
      errorTimer.current = null
      setError(null)
    }, 4_000)
  }

  const send: Send = async (action, type, args = {}) => {
    setError(null)
    if (errorTimer.current !== null) {
      clearTimeout(errorTimer.current)
      errorTimer.current = null
    }
    try {
      const ack = await link.send(type, args)
      if (!mounted.current) return
      if (!ack.ok) {
        reportError(ack.code || '')
        return
      }
      const previous = confirmTimers.current.get(action)
      if (previous !== undefined) clearTimeout(previous)
      setConfirmed((current) => new Set([...current, action]))
      const timeout = setTimeout(() => {
        confirmTimers.current.delete(action)
        setConfirmed((current) => {
          const next = new Set(current)
          next.delete(action)
          return next
        })
      }, 900)
      confirmTimers.current.set(action, timeout)
    } catch (e) {
      if (mounted.current) reportError(e instanceof Error && e.message === strings.connection.noAck ? 'noAck' : '')
    }
  }

  return (
    <main className="k-shell">
      <header className="k-header">
        <div className="k-brand">
          <SchoolMark theme={theme} size={28} />
          <strong className="k-board-name" title={boardName}>{boardName}</strong>
        </div>
        <ConnectionPill status={status} />
      </header>

      <section className="k-body">
        {tab === 'live' && (
          <LiveTab state={state} theme={theme} now={now} status={status}
            offlineVisible={offlineVisible} standbyReason={standbyReason} confirmed={confirmed} send={send} />
        )}
        {tab === 'tools' && <ToolsTab confirmed={confirmed} send={send} />}
        {tab === 'bag' && <p className="k-placeholder">{strings.phase.comingSoon}</p>}
        {error && <p className="k-error" role="alert"><Icon name="uyari" size={24} />{error}</p>}
      </section>

      <nav className="k-tabs">
        {(['live', 'tools', 'bag'] as const).map((t) => (
          <button key={t} className={t === tab ? 'is-active' : ''} onClick={() => setTab(t)} disabled={t === 'bag'}>
            {strings.tabs[t]}
          </button>
        ))}
      </nav>
    </main>
  )
}

function ConnectionPill({ status }: { status: LinkStatus }) {
  if (status === 'demo') return <span className="k-pill k-pill--demo">{strings.phase.demoMode}</span>
  const label = status === 'board-online' ? strings.connection.boardOnline
    : status === 'board-waiting' ? strings.connection.boardWaiting
    : status === 'connecting' ? strings.connection.connecting
    : status === 'standby' ? strings.connection.standby
    : strings.connection.offline
  const icon = status === 'board-online' || status === 'board-waiting' ? 'bulut'
    : status === 'connecting' ? 'yukleniyor'
    : status === 'standby' ? 'telefon'
    : 'cevrimdisi'
  return (
    <span className={'k-pill k-pill--' + status}>
      <Icon name={icon} size={18} className={status === 'connecting' ? 'tp-spin' : undefined} />
      {label}
    </span>
  )
}

function TimerRing({ timer, now }: { timer: TimerState; now: number }) {
  const remaining = remainingMs(timer, now)
  const progress = Math.max(0, Math.min(1, remaining / timer.durationMs))
  const seconds = Math.ceil(remaining / 1_000)
  const clock = String(Math.floor(seconds / 60)).padStart(2, '0') + ':' +
    String(seconds % 60).padStart(2, '0')
  return (
    <div className="k-timer-ring">
      <svg className="tp-ring" viewBox="0 0 100 100" aria-hidden="true">
        <circle className="tp-ring__track" cx="50" cy="50" r="45" pathLength="1" />
        <circle className="tp-ring__value" cx="50" cy="50" r="45" pathLength="1"
          style={{ '--progress': progress } as CSSProperties} />
      </svg>
      <span className="k-timer-remaining" role="timer">{clock}</span>
    </div>
  )
}

function LiveTab({ state, theme, now, status, offlineVisible, standbyReason, confirmed, send }: {
  state: BoardState | null
  theme: ThemePack
  now: number
  status: LinkStatus
  offlineVisible: boolean
  standbyReason: StandbyReason
  confirmed: ReadonlySet<string>
  send: Send
}) {
  const timer = state?.overlays.timer
  const offline = status === 'offline' && offlineVisible
  const waiting = status === 'board-waiting'
  return (
    <div className="k-live">
      {offline ? (
        <div className="k-state-screen">
          <Illustration name="internet-yok" style={{ width: 160 }} />
          <strong>{strings.connection.offline}</strong>
          <p>{strings.connection.offlineHint}</p>
        </div>
      ) : waiting ? (
        <div className="k-state-screen">
          <Illustration name="tahta-kapali" style={{ width: 160 }} />
          <p>{strings.connection.shellOffline}</p>
        </div>
      ) : (
        <>
          <div className="k-preview-row">
            <div className="k-preview">
              {state && <ScenePresenter state={state} theme={theme} now={now} mode="preview" />}
            </div>
            {timer?.status === 'done' && (
              <div className="k-timer-finished">
                <Illustration name="sure-doldu" style={{ width: 96 }} />
                <span>{strings.timer.done}</span>
              </div>
            )}
          </div>
          {timer && timer.status !== 'done' && <TimerRing timer={timer} now={now} />}
          {status === 'standby' && standbyReason && (
            <p className="k-standby">
              {standbyReason === 'ended' ? strings.connection.endedByBoard : strings.connection.replaced}
            </p>
          )}
        </>
      )}
      <div className="k-controls">
        {state?.scene.kind === 'attention' && (
          <button className="k-btn k-btn--primary tp-press" onClick={() => void send('lesson', 'attention.hide')}>
            <Icon name={confirmed.has('lesson') ? 'onay' : 'dikkat'} size={24}
              className={confirmed.has('lesson') ? 'tp-check-draw' : undefined} />
            {strings.tools.backToLesson}
          </button>
        )}
        {timer?.status === 'running' && (
          <button className="k-btn tp-press" onClick={() => void send('pause', 'timer.pause')}>
            <Icon name={confirmed.has('pause') ? 'onay' : 'duraklat'} size={24}
              className={confirmed.has('pause') ? 'tp-check-draw' : undefined} />
            {strings.tools.timerPause}
          </button>
        )}
        {timer?.status === 'paused' && (
          <button className="k-btn tp-press" onClick={() => void send('resume', 'timer.resume')}>
            <Icon name={confirmed.has('resume') ? 'onay' : 'devam'} size={24}
              className={confirmed.has('resume') ? 'tp-check-draw' : undefined} />
            {strings.tools.timerResume}
          </button>
        )}
        {timer && timer.status !== 'done' && (
          <button className="k-btn tp-press" onClick={() => void send('add-minute', 'timer.adjust', { deltaMs: 60_000 })}>
            <Icon name={confirmed.has('add-minute') ? 'onay' : 'arti-dakika'} size={24}
              className={confirmed.has('add-minute') ? 'tp-check-draw' : undefined} />
            {strings.tools.timerAddMinute}
          </button>
        )}
        {timer && (
          <button className="k-btn tp-press" onClick={() => void send('clear', 'timer.clear')}>
            <Icon name={confirmed.has('clear') ? 'onay' : 'kapat'} size={24}
              className={confirmed.has('clear') ? 'tp-check-draw' : undefined} />
            {strings.tools.timerClear}
          </button>
        )}
      </div>
    </div>
  )
}

function ToolsTab({ confirmed, send }: { confirmed: ReadonlySet<string>; send: Send }) {
  return (
    <div className="k-tools">
      <div className="k-grid">
        <button className="k-tool tp-press" onClick={() => void send('attention', 'attention.show')}>
          <Icon name={confirmed.has('attention') ? 'onay' : 'dikkat'} size={28}
            className={confirmed.has('attention') ? 'tp-check-draw' : undefined} />
          <strong>{strings.tools.attention}</strong>
          <span>{strings.tools.attentionHint}</span>
        </button>
        {[1, 3, 5, 10].map((m) => (
          <button key={m} className="k-tool tp-press"
            onClick={() => void send('timer-' + m, 'timer.start', { durationMs: m * 60_000 })}>
            <Icon name={confirmed.has('timer-' + m) ? 'onay' : 'sayac'} size={28}
              className={confirmed.has('timer-' + m) ? 'tp-check-draw' : undefined} />
            <strong>{strings.tools.timerQuick(m)}</strong>
            <span>{strings.tools.timer}</span>
          </button>
        ))}
      </div>
      <div className="k-tools-credit"><Credit width={200} /></div>
    </div>
  )
}
