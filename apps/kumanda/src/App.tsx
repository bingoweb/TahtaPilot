import { useEffect, useRef, useState, type CSSProperties } from 'react'
import type { BoardState, IntentType, TimerState } from '@tahtapilot/protocol'
import { Icon, Illustration } from '@tahtapilot/assets/react'
import { Credit, MarkerLine, Paper, ScenePresenter, SchoolMark, formatClock, remainingMs, useNow } from '@tahtapilot/scenes'
import type { IconName } from '@tahtapilot/assets'
import { strings, type ThemePack } from '@tahtapilot/theme'
import type { BoardLink, LinkStatus } from './link/BoardLink.ts'
import { ackMessage, showOfflineScreen } from './feedback.ts'
import { addToBag, replaceBagMaterialId, type BagItem } from './send/bag.ts'
import { loadRecent, removeRecent, saveRecent } from './send/recentStore.ts'
import { BagPanel, SendPanel } from './send/Send.tsx'
import { RecentStrip } from './send/RecentStrip.tsx'
import { InstallHint, type InstallPrompt } from './send/InstallHint.tsx'
import { takeShared, type Shared } from './send/shareInbox.ts'

type Tab = 'live' | 'tools' | 'bag'
type StandbyReason = 'replaced' | 'ended' | null
type Send = (action: string, type: IntentType, args?: Record<string, unknown>) => Promise<void>

export function App({ link, theme, shareLaunch = false, shareAt }: { link: BoardLink; theme: ThemePack; shareLaunch?: boolean; shareAt?: number }) {
  const [state, setState] = useState<BoardState | null>(null)
  const [status, setStatus] = useState<LinkStatus>('connecting')
  const [boardName, setBoardName] = useState<string>(strings.app.name)
  const [standbyReason, setStandbyReason] = useState<StandbyReason>(null)
  const [offlineVisible, setOfflineVisible] = useState(false)
  const [tab, setTab] = useState<Tab>('live')
  const [bag, setBag] = useState<BagItem[]>([])
  const [recentBoard, setRecentBoard] = useState<string | null>(null)
  const loadedBoard = useRef<string | null>(null)
  const [latestBatch, setLatestBatch] = useState<BagItem[]>([])
  const [shared, setShared] = useState<Shared>(null)
  const [shareMissing, setShareMissing] = useState(false)
  const [installPrompt, setInstallPrompt] = useState<InstallPrompt | null>(null)
  const [activeMaterialId, setActiveMaterialId] = useState<string | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [confirmed, setConfirmed] = useState<ReadonlySet<string>>(() => new Set())
  const confirmTimers = useRef(new Map<string, ReturnType<typeof setTimeout>>())
  const errorTimer = useRef<ReturnType<typeof setTimeout> | null>(null)
  const shareTimer = useRef<ReturnType<typeof setTimeout> | null>(null)
  const shareAttempted = useRef(false)
  const mounted = useRef(true)
  const now = useNow(250, link.clockOffsetMs())

  useEffect(() => link.subscribe(setState, (next) => {
    setStatus(next)
    setBoardName(next === 'board-online' || next === 'board-waiting'
      ? link.boardName?.() || strings.app.name
      : strings.app.name)
    const name = next === 'demo' ? strings.phase.demoMode :
      next === 'board-online' || next === 'board-waiting' ? link.boardName?.() ?? null : null
    if (name && loadedBoard.current !== name) {
      loadedBoard.current = name
      setRecentBoard(name)
      setBag(loadRecent(name, Date.now()).toReversed())
    }
    if (next !== 'standby') setStandbyReason(null)
  }), [link])

  useEffect(() => {
    if (recentBoard !== null) saveRecent(bag, recentBoard, Date.now())
  }, [bag, recentBoard])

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
      if (shareTimer.current !== null) clearTimeout(shareTimer.current)
    }
  }, [])

  useEffect(() => {
    if (!shareLaunch || shareAttempted.current) return
    shareAttempted.current = true
    history.replaceState(null, '', '/')
    const missing = () => {
      if (!mounted.current) return
      setShareMissing(true)
      shareTimer.current = setTimeout(() => {
        shareTimer.current = null
        setShareMissing(false)
      }, 4_000)
    }
    void takeShared(shareAt).then((entry) => {
      if (!mounted.current) return
      if (!entry) { missing(); return }
      setTab('live')
      setShared(entry)
    }).catch(missing)
  }, [shareLaunch])

  useEffect(() => {
    if (window.matchMedia('(display-mode: standalone)').matches ||
      Number(localStorage.getItem('tp.installHintHiddenUntil') || '0') > Date.now()) return
    const onPrompt = (event: Event) => {
      event.preventDefault()
      setInstallPrompt(event as InstallPrompt)
    }
    window.addEventListener('beforeinstallprompt', onPrompt)
    return () => window.removeEventListener('beforeinstallprompt', onPrompt)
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

  const onReopen = (item: BagItem, materialId: string) => {
    if (materialId !== item.materialId) {
      if (recentBoard !== null) removeRecent(item.materialId, recentBoard, Date.now())
      setBag((current) => replaceBagMaterialId(current, item, materialId))
    }
    setActiveMaterialId(materialId)
  }

  const onExpired = (item: BagItem) => {
    if (recentBoard !== null) removeRecent(item.materialId, recentBoard, Date.now())
    setBag((current) => current.filter((entry) => entry.materialId !== item.materialId))
  }

  return (
    <Paper>
    <main className="k-shell">
      <header className="k-header">
        <ConnectionChip status={status} boardName={boardName} />
        <SchoolMark theme={theme} size={42} />
      </header>

      <section className="k-body">
        {tab === 'live' && (
          <LiveTab state={state} theme={theme} now={now} status={status}
            offlineVisible={offlineVisible} standbyReason={standbyReason} confirmed={confirmed} send={send}
            link={link} activeMaterialId={activeMaterialId} onActive={setActiveMaterialId}
            bag={bag} onReopen={onReopen} onExpired={onExpired} latestBatch={latestBatch} onLatestBatch={setLatestBatch}
            shared={shared} onSharedHandled={() => setShared(null)}
            onSent={(item) => setBag((current) => addToBag(current, { ...item, sentAt: Date.now() }))} />
        )}
        {tab === 'tools' && <ToolsTab state={state} theme={theme} now={now} confirmed={confirmed} send={send}
          installPrompt={installPrompt} onInstallUsed={() => setInstallPrompt(null)} />}
        {tab === 'bag' && (
          <BagPanel items={bag} link={link} onExpired={onExpired} onReopen={(item, materialId) => {
            onReopen(item, materialId)
            setTab('live')
          }} />
        )}
        {error && <p className="k-error" role="alert"><Icon name="uyari" size={24} />{error}</p>}
        {shareMissing && <p className="k-error" role="status">{strings.share.noFile}</p>}
      </section>

      <nav className="k-tabs" role="tablist">
        {(['live', 'tools', 'bag'] as const).map((t) => (
          <button key={t} className={t === tab ? 'is-active' : ''}
            role="tab" aria-selected={t === tab} aria-label={strings.tabs[t]}
            onClick={() => setTab(t)}>
            <Icon name={TAB_ICONS[t]} size={24} />
            <span>{strings.tabs[t]}</span>
          </button>
        ))}
      </nav>
    </main>
    </Paper>
  )
}

const TAB_ICONS: Record<Tab, IconName> = { live: 'tahta', tools: 'sayac', bag: 'canta' }

/** 1.11v: an action icon that turns into the teacher's red tick for 900 ms after a confirmed ack. */
function ActionIcon({ name, done, size = 24 }: { name: IconName; done: boolean; size?: number }) {
  if (!done) return <Icon name={name} size={size} />
  return <MarkerLine className="k-tick" d="M5 13 L10 18 L20 5" color="#C8302A" width={3.5} viewBox="0 0 24 24" w={size} h={size} />
}

function ConnectionChip({ status, boardName }: { status: LinkStatus; boardName: string }) {
  if (status === 'demo') return <span className="tp-chip k-chip k-chip--demo">{strings.phase.demoMode}</span>
  const label = status === 'board-online' ? strings.connection.boardOnline
    : status === 'board-waiting' ? strings.connection.boardWaiting
    : status === 'connecting' ? strings.connection.connecting
    : status === 'standby' ? strings.connection.standby
    : strings.connection.offline
  return (
    <span className={'tp-chip k-chip k-chip--' + status}>
      {status === 'connecting'
        ? <Icon name="yukleniyor" size={14} className="tp-spin" />
        : <span className="k-chip__dot" aria-hidden="true" />}
      <span className="k-chip__text">
        <strong className="k-board-name" title={boardName}>{boardName}</strong>
        <span className="k-chip__state">{label}</span>
      </span>
    </span>
  )
}

function TimerRing({ timer, now }: { timer: TimerState; now: number }) {
  const remaining = remainingMs(timer, now)
  const progress = Math.max(0, Math.min(1, remaining / timer.durationMs))
  const clock = formatClock(remaining)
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

function LiveTab({ state, theme, now, status, offlineVisible, standbyReason, confirmed, send,
  link, activeMaterialId, onActive, onSent, shared, onSharedHandled, bag, onReopen, onExpired,
  latestBatch, onLatestBatch }: {
  state: BoardState | null
  theme: ThemePack
  now: number
  status: LinkStatus
  offlineVisible: boolean
  standbyReason: StandbyReason
  confirmed: ReadonlySet<string>
  send: Send
  link: BoardLink
  activeMaterialId: string | null
  onActive: (id: string) => void
  onSent: (item: Omit<BagItem, 'sentAt'>) => void
  latestBatch: readonly BagItem[]
  onLatestBatch: (items: BagItem[]) => void
  shared: Shared
  onSharedHandled: () => void
  bag: readonly BagItem[]
  onReopen: (item: BagItem, materialId: string) => void
  onExpired: (item: BagItem) => void
}) {
  const [sheetVisible, setSheetVisible] = useState(false)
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
            <div className={state?.overlays.screen ? `k-preview k-preview--${state.overlays.screen.mode}` : 'k-preview'}>
              {state && <ScenePresenter state={state} theme={theme} now={now} mode="preview" />}
              {state?.overlays.screen && (
                <p className="k-screen-note" role="status">
                  <Icon name={state.overlays.screen.mode === 'blank' ? 'karart' : 'dondur'} size={18} />
                  {state.overlays.screen.mode === 'blank' ? strings.screen.blankOn : strings.screen.freezeOn}
                </p>
              )}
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
      {!sheetVisible && (
        <RecentStrip items={bag} link={link}
          currentMaterialId={state?.scene.kind === 'content' ? state.scene.materialId : null}
          onReopen={onReopen} onExpired={onExpired} />
      )}
      <div className="k-controls">
        {state?.scene.kind === 'attention' && (
          <button className="k-btn tp-btn tp-press" onClick={() => void send('lesson', 'attention.hide')}>
            <ActionIcon name="dikkat" done={confirmed.has('lesson')} />
            {strings.tools.backToLesson}
          </button>
        )}
        {timer?.status === 'running' && (
          <button className="k-btn tp-btn tp-btn--quiet tp-press" onClick={() => void send('pause', 'timer.pause')}>
            <ActionIcon name="duraklat" done={confirmed.has('pause')} />
            {strings.tools.timerPause}
          </button>
        )}
        {timer?.status === 'paused' && (
          <button className="k-btn tp-btn tp-btn--quiet tp-press" onClick={() => void send('resume', 'timer.resume')}>
            <ActionIcon name="devam" done={confirmed.has('resume')} />
            {strings.tools.timerResume}
          </button>
        )}
        {timer && timer.status !== 'done' && (
          <button className="k-btn tp-btn tp-btn--quiet tp-press" onClick={() => void send('add-minute', 'timer.adjust', { deltaMs: 60_000 })}>
            <ActionIcon name="arti-dakika" done={confirmed.has('add-minute')} />
            {strings.tools.timerAddMinute}
          </button>
        )}
        {timer && (
          <button className="k-btn tp-btn tp-btn--quiet tp-press" onClick={() => void send('clear', 'timer.clear')}>
            <ActionIcon name="kapat" done={confirmed.has('clear')} />
            {strings.tools.timerClear}
          </button>
        )}
        <SendPanel link={link} state={state} status={status} send={send} onSent={onSent}
          activeMaterialId={activeMaterialId} onActive={onActive}
          latestBatch={latestBatch} onLatestBatch={onLatestBatch}
          shared={shared} onSharedHandled={onSharedHandled} onSheetVisible={setSheetVisible} />
      </div>
    </div>
  )
}

export function ToolsTab({ state, theme, now, confirmed, send, installPrompt, onInstallUsed }: {
  state: BoardState | null
  theme: ThemePack
  now: number
  confirmed: ReadonlySet<string>
  send: Send
  installPrompt: InstallPrompt | null
  onInstallUsed: () => void
}) {
  const on = state?.scene.kind === 'attention'
  const timer = state?.overlays.timer
  const screen = state?.overlays.screen ?? null
  return (
    <div className="k-tools">
      <button role="switch" aria-checked={on} className="k-switch tp-press"
        onClick={() => void (on ? send('lesson', 'attention.hide') : send('attention', 'attention.show'))}>
        <Icon name="dikkat" size={28} />
        <span>
          <strong>{strings.tools.attention}</strong>
          <span>{on ? strings.tools.attentionOn(theme.attentionMessage) : strings.tools.attentionHint}</span>
        </span>
        <span className="k-switch__track" aria-hidden="true">
          <span className="k-switch__knob" />
        </span>
      </button>
      <div className="k-screen-row">
        <button className="k-screen-btn tp-press" aria-pressed={screen?.mode === 'blank'}
          onClick={() => void (screen?.mode === 'blank' ? send('screen-show', 'screen.show') : send('screen-blank', 'screen.blank'))}>
          <Icon name="karart" size={26} />
          <span>{screen?.mode === 'blank' ? strings.screen.show : strings.screen.blank}</span>
        </button>
        <button className="k-screen-btn tp-press" aria-pressed={screen?.mode === 'freeze'}
          onClick={() => void (screen?.mode === 'freeze' ? send('screen-show', 'screen.show') : send('screen-freeze', 'screen.freeze'))}>
          <Icon name="dondur" size={26} />
          <span>{screen?.mode === 'freeze' ? strings.screen.show : strings.screen.freeze}</span>
        </button>
      </div>
      <h2>{strings.tools.timer}</h2>
      <div className="k-minute-row">
        {[1, 3, 5, 10].map((m) => (
          <button key={m} className="k-minute tp-press" aria-label={strings.tools.timerQuick(m)}
            onClick={() => void send('timer-' + m, 'timer.start', { durationMs: m * 60_000 })}>
            {strings.tools.minutes(m)}
          </button>
        ))}
      </div>
      {timer && (
        <>
          <p>{strings.tools.timerRunning(formatClock(remainingMs(timer, now)))}</p>
          <div className="k-controls">
            {timer.status === 'running' && (
              <button className="k-btn tp-btn tp-btn--quiet tp-press"
                onClick={() => void send('pause', 'timer.pause')}>
                <ActionIcon name="duraklat" done={confirmed.has('pause')} />
                {strings.tools.timerPause}
              </button>
            )}
            {timer.status === 'paused' && (
              <button className="k-btn tp-btn tp-btn--quiet tp-press"
                onClick={() => void send('resume', 'timer.resume')}>
                <ActionIcon name="devam" done={confirmed.has('resume')} />
                {strings.tools.timerResume}
              </button>
            )}
            {timer.status !== 'done' && (
              <button className="k-btn tp-btn tp-btn--quiet tp-press"
                onClick={() => void send('add-minute', 'timer.adjust', { deltaMs: 60_000 })}>
                <ActionIcon name="arti-dakika" done={confirmed.has('add-minute')} />
                {strings.tools.timerAddMinute}
              </button>
            )}
            <button className="k-btn tp-btn tp-btn--quiet tp-press"
              onClick={() => void send('clear', 'timer.clear')}>
              <ActionIcon name="kapat" done={confirmed.has('clear')} />
              {strings.tools.timerClear}
            </button>
          </div>
        </>
      )}
      <InstallHint promptEvent={installPrompt} onUsed={onInstallUsed} />
      <div className="k-tools-credit"><Credit width={140} /></div>
    </div>
  )
}
