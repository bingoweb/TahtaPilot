import { useEffect, useState } from 'react'
import type { BoardState, IntentType } from '@tahtapilot/protocol'
import { Icon } from '@tahtapilot/assets/react'
import { ScenePresenter, useNow } from '@tahtapilot/scenes'
import { strings, type ThemePack } from '@tahtapilot/theme'
import type { BoardLink, LinkStatus } from './link/BoardLink.ts'

type Tab = 'live' | 'tools' | 'bag'

export function App({ link, theme }: { link: BoardLink; theme: ThemePack }) {
  const [state, setState] = useState<BoardState | null>(null)
  const [status, setStatus] = useState<LinkStatus>('connecting')
  const [tab, setTab] = useState<Tab>('live')
  const [error, setError] = useState<string | null>(null)
  const now = useNow(250, link.clockOffsetMs())

  useEffect(() => link.subscribe(setState, setStatus), [link])

  const send = async (type: IntentType, args: Record<string, unknown> = {}) => {
    setError(null)
    try {
      const ack = await link.send(type, args)
      if (!ack.ok) setError(ack.code === 'shell_offline' ? strings.connection.shellOffline : ack.message ?? ack.code)
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e))
    }
  }

  return (
    <main className="k-shell">
      <header className="k-header">
        <div className="k-brand">
          <span className="k-mark">{theme.shortMark}</span>
          <strong>{strings.app.name}</strong>
        </div>
        <ConnectionPill status={status} />
      </header>

      <section className="k-body">
        {tab === 'live' && <LiveTab state={state} theme={theme} now={now} send={send} />}
        {tab === 'tools' && <ToolsTab send={send} />}
        {tab === 'bag' && <p className="k-placeholder">{strings.phase.comingSoon}</p>}
        {error && <p className="k-error" role="alert">{error}</p>}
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
  const label =
    status === 'board-online' ? strings.connection.boardOnline
    : status === 'board-waiting' ? strings.connection.boardWaiting
    : status === 'demo' ? strings.phase.demoMode
    : strings.connection.offline
  return <span className={`k-pill k-pill--${status}`}>{label}</span>
}

type Send = (type: IntentType, args?: Record<string, unknown>) => Promise<void>

function LiveTab({ state, theme, now, send }: { state: BoardState | null; theme: ThemePack; now: number; send: Send }) {
  if (!state) return <p className="k-placeholder">{strings.connection.offline}</p>
  const timer = state.overlays.timer
  return (
    <>
      <div className="k-preview">
        <ScenePresenter state={state} theme={theme} now={now} mode="preview" />
      </div>
      <div className="k-controls">
        {state.scene.kind === 'attention' && (
          <button className="k-btn k-btn--primary" onClick={() => void send('attention.hide')}>{strings.tools.backToLesson}</button>
        )}
        {timer?.status === 'running' && (
          <button className="k-btn" onClick={() => void send('timer.pause')}>{strings.tools.timerPause}</button>
        )}
        {timer?.status === 'paused' && (
          <button className="k-btn" onClick={() => void send('timer.resume')}>{strings.tools.timerResume}</button>
        )}
        {timer && timer.status !== 'done' && (
          <button className="k-btn" onClick={() => void send('timer.adjust', { deltaMs: 60_000 })}>{strings.tools.timerAddMinute}</button>
        )}
        {timer && (
          <button className="k-btn" onClick={() => void send('timer.clear')}>{strings.tools.timerClear}</button>
        )}
      </div>
    </>
  )
}

function ToolsTab({ send }: { send: Send }) {
  return (
    <div className="k-grid">
      <button className="k-tool tp-press" onClick={() => void send('attention.show')}>
        <Icon name="dikkat" size={28} />
        <strong>{strings.tools.attention}</strong>
        <span>{strings.tools.attentionHint}</span>
      </button>
      {[5, 10].map((m) => (
        <button key={m} className="k-tool tp-press" onClick={() => void send('timer.start', { durationMs: m * 60_000 })}>
          <Icon name="sayac" size={28} />
          <strong>{strings.tools.timerQuick(m)}</strong>
          <span>{strings.tools.timer}</span>
        </button>
      ))}
    </div>
  )
}
