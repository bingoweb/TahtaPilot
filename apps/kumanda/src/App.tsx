import { useEffect, useRef, useState } from 'preact/hooks'
import type { BoardStateV2, PhoneIntentV2 } from '@tahtapilot/protocol'
import { Icon } from '@tahtapilot/assets/preact'
import { Credit, SchoolMark, useNow } from '@tahtapilot/scenes'
import type { IconName } from '@tahtapilot/assets'
import { strings, type ThemePack } from '@tahtapilot/theme'
import type { BoardLink, LinkStatus } from './link/BoardLink.ts'
import { ackMessage, showOfflineScreen } from './feedback.ts'
import { addToBag, replaceBagMaterialId, type BagItem } from './send/bag.ts'
import { loadRecent, removeRecent, saveRecent } from './send/recentStore.ts'
import { SendPanel } from './send/Send.tsx'
import { RecentStrip } from './send/RecentStrip.tsx'
import { InstallHint, type InstallPrompt } from './send/InstallHint.tsx'
import { takeShared, type Shared } from './send/shareInbox.ts'
import { RemotePad } from './remote/RemotePad.tsx'
import { mediaReport, secondsUntil } from './remote/remote.ts'
import { ScreenView } from './remote/ScreenView.tsx'
import { PowerCountdown, SystemTab } from './remote/SystemTab.tsx'
import { VolumeBar } from './remote/VolumeBar.tsx'
import { WindowsTab } from './remote/WindowsTab.tsx'
import type { Send } from './remote/ui.tsx'
import { StateMark } from './StateMark.tsx'
import { useBeforePaint, useReveal } from './motion.ts'

type Tab = 'board' | 'windows' | 'system'
/** What brings another program to the front: its keys are on the first page. */
const OPENS: ReadonlySet<PhoneIntentV2> = new Set(['app.launch', 'window.focus', 'link.open', 'file.open'])
type StandbyReason = 'replaced' | 'ended' | 'released' | null

/** Storage key for the demo's recent files: fixed, never display text. */
const DEMO_RECENT_KEY = 'Demo modu: tahtaya bağlı değil'

/** The message for a refused intent: `invalid_state` means something different per intent. */
export function refusal(code: string, type: PhoneIntentV2): string {
  if (code === 'invalid_state') {
    if (type === 'app.launch') return strings.windows.notInstalled
    if (type === 'program.act') return strings.remote.unsupported
    if (type === 'power.off' || type === 'power.reboot') return strings.system.powerBusy
    if (type === 'screen.tap') return strings.touch.busy
  }
  if (code === 'unknown_type' && type === 'screen.tap') return strings.touch.notYet
  return ackMessage(code)
}

export function App({ link, theme, shareLaunch = false, shareAt }: { link: BoardLink; theme: ThemePack; shareLaunch?: boolean; shareAt?: number }) {
  const [state, setState] = useState<BoardStateV2 | null>(null)
  const [status, setStatus] = useState<LinkStatus>('connecting')
  const [boardName, setBoardName] = useState<string>(strings.app.name)
  const [standbyReason, setStandbyReason] = useState<StandbyReason>(null)
  const [offlineVisible, setOfflineVisible] = useState(false)
  const offlineSince = useRef<number | null>(null)
  const listening = useRef(false)
  const [tab, setTab] = useState<Tab>('board')
  const [bag, setBag] = useState<BagItem[]>([])
  const [recentBoard, setRecentBoard] = useState<string | null>(null)
  const loadedBoard = useRef<string | null>(null)
  const [latestBatch, setLatestBatch] = useState<BagItem[]>([])
  const [shared, setShared] = useState<Shared>(null)
  const [shareProblem, setShareProblem] = useState<string | null>(null)
  const [installPrompt, setInstallPrompt] = useState<InstallPrompt | null>(null)
  const [activeMaterialId, setActiveMaterialId] = useState<string | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [sendOpen, setSendOpen] = useState(false)
  const body = useRef<HTMLElement>(null)
  const sendButton = useRef<HTMLButtonElement>(null)
  const [confirmed, setConfirmed] = useState<ReadonlySet<string>>(() => new Set())
  const confirmTimers = useRef(new Map<string, ReturnType<typeof setTimeout>>())
  const errorTimer = useRef<ReturnType<typeof setTimeout> | null>(null)
  const shareTimer = useRef<ReturnType<typeof setTimeout> | null>(null)
  const shareAttempted = useRef(false)
  const mounted = useRef(true)
  const now = useNow(250, link.clockOffsetMs())
  // Kept here: the pad goes away with its tab, the film plays on.
  const mediaTold = useRef({ report: '', at: 0 })
  mediaTold.current = mediaReport(mediaTold.current, state?.media, Date.now())
  useReveal(body, [tab])
  useBeforePaint(() => { if (typeof window !== 'undefined') window.scrollTo(0, 0) }, [tab])
  const sheetWasOpen = useRef(false)
  useBeforePaint(() => {
    // Focus goes back to the send button when the sheet closes, not to the page's start.
    if (sheetWasOpen.current && !sendOpen) sendButton.current?.focus()
    sheetWasOpen.current = sendOpen
  }, [sendOpen])

  useEffect(() => link.subscribe(setState, (next) => {
    setStatus(next)
    listening.current = isReachable(next)
    setBoardName(next === 'board-online' || next === 'board-waiting' || next === 'demo'
      ? link.boardName?.() || strings.app.name
      : strings.app.name)
    const name = next === 'demo' ? DEMO_RECENT_KEY :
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
    // Each new try passes through `connecting`: it neither restarts the wait nor brings the keys back.
    if (status === 'offline') offlineSince.current ??= Date.now()
    else if (status !== 'connecting') {
      offlineSince.current = null
      setOfflineVisible(false)
    }
    const since = offlineSince.current
    if (since === null) return
    const timeout = setTimeout(() => setOfflineVisible(showOfflineScreen(since, Date.now())),
      Math.max(0, since + 5_000 - Date.now()))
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
    const say = (problem: string) => {
      if (!mounted.current) return
      setShareProblem(problem)
      shareTimer.current = setTimeout(() => {
        shareTimer.current = null
        setShareProblem(null)
      }, 6_000)
    }
    void takeShared(shareAt).then((entry) => {
      if (!mounted.current) return
      if (!entry) { say(strings.share.noFile); return }
      if (entry.kind === 'text') { say(strings.share.onlyText); return }
      setTab('board')
      setShared(entry)
    }).catch(() => say(strings.share.noFile))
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

  const reportError = (message: string) => {
    setError(message)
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
      if (!mounted.current) return ack.ok
      if (!ack.ok) {
        reportError(refusal(ack.code || '', type))
        return false
      }
      if (type === 'lease.end') setStandbyReason('released')
      // Not when the teacher has gone to another tab while the board was answering.
      if (OPENS.has(type)) setTab((current) => current === tab ? 'board' : current)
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
      return true
    } catch (e) {
      if (mounted.current) reportError(ackMessage(e instanceof Error && e.message === strings.connection.noAck ? 'noAck' : ''))
      return false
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

  // A countdown from a board that has since switched off stays in the saved state: never show it stale.
  const reachable = isReachable(status)
  const pending = reachable && state?.power.pending && secondsUntil(state.power.pending.at, now) > 0
    ? state.power.pending : null
  // A board that does not answer shows no keys: nothing pressed here would reach it.
  const away = awayFor(status, offlineVisible, state !== null)
  return (
    <div className="k-app">
      <header className="k-top">
        <div className="k-top__row">
          <SchoolMark theme={theme} size={40} />
          <div className="k-top__text">
            <strong className="k-board-name" title={boardName}>{boardName}</strong>
            <ConnectionStatus status={status} />
          </div>
        </div>
      </header>
      <main className="k-shell">
        <section className="k-body" ref={body}>
          {pending && tab !== 'system' && <PowerCountdown pending={pending} now={now} send={send} />}
          {shareProblem && <p key="share" className="k-error" role="status"><Icon name="uyari" size={20} />{shareProblem}</p>}
          {away ? <AwayScreen away={away} reason={standbyReason} onReconnect={() => link.reconnect()} /> : (
            <>
              {tab === 'board' && (
                <div className="k-live">
                  <ScreenView link={link} state={state} send={send} now={now} canAsk={reachable}
                    confirmed={confirmed} notice={error} />
                  <RemotePad state={state} mediaAt={mediaTold.current.at} send={send} confirmed={confirmed}>
                    <div className="k-pad__start">
                      <button className="tp-btn tp-press" onClick={() => setSendOpen(true)}>{strings.send.sheetTitle}</button>
                      <button className="tp-btn tp-btn--quiet tp-press" onClick={() => setTab('windows')}>{strings.windows.launchTitle}</button>
                    </div>
                  </RemotePad>
                  {state?.audio && <VolumeBar audio={state.audio} send={send} canSend={() => listening.current} />}
                </div>
              )}
              {tab === 'windows' && <WindowsTab state={state} send={send} confirmed={confirmed} />}
              {tab === 'system' && <SystemTab state={state} pending={pending} send={send} confirmed={confirmed} now={now} />}
            </>
          )}
          {tab === 'system' && (
            <>
              <InstallHint promptEvent={installPrompt} onUsed={() => setInstallPrompt(null)} />
              <div className="k-credit" data-reveal><Credit width={150} /></div>
            </>
          )}
        </section>

        <SendPanel link={link} state={state} status={status} send={send} notice={error}
          onSent={(item) => setBag((current) => addToBag(current, { ...item, sentAt: Date.now() }))}
          activeMaterialId={activeMaterialId} onActive={(id) => {
            setActiveMaterialId(id)
            // An upload can end minutes later: it never closes a question on the settings tab.
            setTab((current) => current === 'system' ? current : 'board')
          }}
          latestBatch={latestBatch} onLatestBatch={setLatestBatch}
          shared={shared} onSharedHandled={() => setShared(null)}
          open={sendOpen} onOpenChange={setSendOpen}>
          <RecentStrip items={bag} link={link}
            currentMaterialId={state?.open?.materialId ?? null}
            onReopen={(item, materialId) => {
              onReopen(item, materialId)
              setSendOpen(false)
              setTab('board')
            }} onExpired={onExpired} />
        </SendPanel>

        <div className="k-dock">
          <div className="k-dock__row">
            <nav className="k-tabs" role="tablist" aria-label={strings.app.name}>
              {(['board', 'windows', 'system'] as const).map((t) => (
                <button key={t} className={t === tab ? 'k-tab is-active' : 'k-tab'}
                  role="tab" aria-selected={t === tab} aria-label={strings.tabs[t]}
                  onClick={() => setTab(t)}>
                  <Icon name={TAB_ICONS[t]} size={24} />
                  <span>{strings.tabs[t]}</span>
                </button>
              ))}
            </nav>
            <button ref={sendButton} className="k-fab tp-press" aria-expanded={sendOpen}
              aria-haspopup="dialog" onClick={() => setSendOpen(true)}>
              <Icon name="gonder" size={22} />{strings.send.fab}
            </button>
          </div>
        </div>
      </main>
    </div>
  )
}

const TAB_ICONS: Record<Tab, IconName> = { board: 'tahta', windows: 'programlar', system: 'ayarlar' }

/** Under the board's name: whether it answers. */
function ConnectionStatus({ status }: { status: LinkStatus }) {
  const label = status === 'demo' ? strings.phase.demoTitle
    : status === 'board-online' ? strings.connection.boardOnline
    : status === 'board-waiting' ? strings.connection.boardWaiting
    : status === 'connecting' ? strings.connection.connecting
    : status === 'standby' ? strings.connection.standby
    : strings.connection.offline
  return (
    <span className={`k-status k-status--${status}`} role="status">
      {status === 'connecting'
        ? <Icon name="yukleniyor" size={14} className="tp-spin" />
        : <span className="k-status__dot" aria-hidden="true" />}
      {label}
    </span>
  )
}

type Away = 'offline' | 'board-off' | 'standby' | 'connecting'

const isReachable = (status: LinkStatus) => status === 'board-online' || status === 'demo'

/** Why the keys are not shown, or null while the board can be managed or a short drop may still pass. */
export function awayFor(status: LinkStatus, offlineVisible: boolean, hasState: boolean): Away | null {
  if (offlineVisible && (status === 'offline' || status === 'connecting')) return 'offline'
  if (status === 'board-waiting') return 'board-off'
  if (status === 'standby') return 'standby'
  return status === 'connecting' && !hasState ? 'connecting' : null
}

/** In place of the keys while the board cannot be managed: what happened and what comes next. */
export function AwayScreen({ away, reason, onReconnect }: { away: Away; reason: StandbyReason; onReconnect: () => void }) {
  const c = strings.connection
  const [title, hint] = away === 'offline' ? [c.offline, c.offlineHint]
    : away === 'board-off' ? [c.boardWaiting, c.boardWaitingHint]
    : away === 'connecting' ? [c.connecting, null]
    : [c.standbyTitle, reason === 'replaced' ? c.replaced : reason === 'released' ? strings.system.released : c.endedByBoard]
  return (
    <div className="k-state-screen" data-reveal>
      <StateMark kind={away} />
      <strong>{title}</strong>
      {hint && <p>{hint}</p>}
      {away === 'standby' && <button className="tp-btn tp-press" onClick={onReconnect}>{c.reconnect}</button>}
    </div>
  )
}
