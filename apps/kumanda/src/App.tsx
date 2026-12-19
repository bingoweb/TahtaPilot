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
import { BagPanel, SendPanel } from './send/Send.tsx'
import { RecentStrip } from './send/RecentStrip.tsx'
import { InstallHint, type InstallPrompt } from './send/InstallHint.tsx'
import { takeShared, type Shared } from './send/shareInbox.ts'
import { RemotePad } from './remote/RemotePad.tsx'
import { secondsUntil } from './remote/remote.ts'
import { ScreenView } from './remote/ScreenView.tsx'
import { PowerCountdown, SystemTab } from './remote/SystemTab.tsx'
import { WindowsTab } from './remote/WindowsTab.tsx'
import type { Send } from './remote/ui.tsx'
import { StateMark } from './StateMark.tsx'
import { useBeforePaint, useReveal } from './motion.ts'

type Tab = 'board' | 'windows' | 'system' | 'bag'
type StandbyReason = 'replaced' | 'ended' | 'released' | null

/** The message for a refused intent: `invalid_state` means something different per intent. */
/** Storage key for the demo's recent files: fixed, never display text. */
const DEMO_RECENT_KEY = 'Demo modu: tahtaya bağlı değil'

export function refusal(code: string, type: PhoneIntentV2): string {
  if (code === 'invalid_state') {
    if (type === 'app.launch') return strings.windows.notInstalled
    if (type === 'program.act') return strings.remote.unsupported
    if (type === 'power.off' || type === 'power.reboot') return strings.system.powerBusy
  }
  return ackMessage(code)
}

export function App({ link, theme, shareLaunch = false, shareAt }: { link: BoardLink; theme: ThemePack; shareLaunch?: boolean; shareAt?: number }) {
  const [state, setState] = useState<BoardStateV2 | null>(null)
  const [status, setStatus] = useState<LinkStatus>('connecting')
  const [boardName, setBoardName] = useState<string>(strings.app.name)
  const [standbyReason, setStandbyReason] = useState<StandbyReason>(null)
  const [offlineVisible, setOfflineVisible] = useState(false)
  const [tab, setTab] = useState<Tab>('board')
  const [bag, setBag] = useState<BagItem[]>([])
  const [recentBoard, setRecentBoard] = useState<string | null>(null)
  const loadedBoard = useRef<string | null>(null)
  const [latestBatch, setLatestBatch] = useState<BagItem[]>([])
  const [shared, setShared] = useState<Shared>(null)
  const [shareMissing, setShareMissing] = useState(false)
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
  useReveal(body, [tab])
  const sheetWasOpen = useRef(false)
  useBeforePaint(() => {
    // Focus goes back to the send button when the sheet closes, not to the page's start.
    if (sheetWasOpen.current && !sendOpen) sendButton.current?.focus()
    sheetWasOpen.current = sendOpen
  }, [sendOpen])

  useEffect(() => link.subscribe(setState, (next) => {
    setStatus(next)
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
      setTab('board')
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
      if (!mounted.current) return
      if (!ack.ok) {
        reportError(refusal(ack.code || '', type))
        return
      }
      if (type === 'lease.end') {
        setStandbyReason('released')
        setTab('board')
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
      if (mounted.current) reportError(ackMessage(e instanceof Error && e.message === strings.connection.noAck ? 'noAck' : ''))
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
  const reachable = status === 'board-online' || status === 'demo'
  const pending = reachable && state?.power.pending && secondsUntil(state.power.pending.at, now) > 0
    ? state.power.pending : null
  return (
    <div className="k-app">
      <header className="k-top">
        <div className="k-top__row">
          <SchoolMark theme={theme} size={40} />
          <div className="k-top__text">
            <small>{strings.app.consoleLabel}</small>
            <strong className="k-board-name" title={boardName}>{boardName}</strong>
          </div>
        </div>
      </header>
      <ConnectionChip status={status} />
      <main className="k-shell">

        <section className="k-body" ref={body}>
          {pending && tab !== 'system' && <PowerCountdown pending={pending} now={now} send={send} compact />}
          {tab === 'board' && (
            <BoardTab state={state} now={now} status={status}
              offlineVisible={offlineVisible} standbyReason={standbyReason} confirmed={confirmed} send={send}
              link={link} />
          )}
          {tab === 'windows' && <WindowsTab state={state} send={send} confirmed={confirmed} />}
          {tab === 'system' && (
            <SystemTab state={state} pending={pending} send={send} confirmed={confirmed} now={now}>
              <InstallHint promptEvent={installPrompt} onUsed={() => setInstallPrompt(null)} />
              <div className="k-credit" data-reveal><Credit width={150} /></div>
            </SystemTab>
          )}
          {tab === 'bag' && (
            <BagPanel items={bag} link={link} onExpired={onExpired} onReopen={(item, materialId) => {
              onReopen(item, materialId)
              setTab('board')
            }} />
          )}
          {error && <p key="error" className="k-error" role="alert"><Icon name="uyari" size={22} />{error}</p>}
          {shareMissing && <p key="share" className="k-error" role="status">{strings.share.noFile}</p>}
        </section>

        <SendPanel link={link} state={state} status={status} send={send}
          onSent={(item) => setBag((current) => addToBag(current, { ...item, sentAt: Date.now() }))}
          activeMaterialId={activeMaterialId} onActive={setActiveMaterialId}
          latestBatch={latestBatch} onLatestBatch={setLatestBatch}
          shared={shared} onSharedHandled={() => setShared(null)}
          open={sendOpen} onOpenChange={setSendOpen}>
          <RecentStrip items={bag} link={link}
            currentMaterialId={state?.open?.materialId ?? null}
            onReopen={(item, materialId) => {
              onReopen(item, materialId)
              setSendOpen(false)
            }} onExpired={onExpired} />
        </SendPanel>

        <div className="k-dock">
          <nav className="k-tabs" role="tablist" aria-label={strings.app.name}>
            {(['board', 'windows', 'system', 'bag'] as const).map((t) => (
              <button key={t} className={t === tab ? 'k-tab is-active' : 'k-tab'}
                role="tab" aria-selected={t === tab} aria-label={strings.tabs[t]}
                onClick={() => setTab(t)}>
                <Icon name={TAB_ICONS[t]} size={24} />
                <span>{strings.tabs[t]}</span>
              </button>
            ))}
          </nav>
          <button ref={sendButton} className={sendOpen ? 'k-fab is-open' : 'k-fab'} aria-expanded={sendOpen}
            aria-haspopup="dialog" onClick={() => setSendOpen(!sendOpen)}>
            <span className="k-fab__icon" aria-hidden="true"><Icon name="gonder" size={24} /></span>
            <span className="k-fab__label">{strings.send.fab}</span>
          </button>
        </div>
      </main>
    </div>
  )
}

const TAB_ICONS: Record<Tab, IconName> = { board: 'tahta', windows: 'pencere', system: 'ayarlar', bag: 'gecmis' }

/** The status bar under the header: which board, and whether it answers. */
function ConnectionChip({ status }: { status: LinkStatus }) {
  const label = status === 'demo' ? strings.phase.demoTitle
    : status === 'board-online' ? strings.connection.boardOnline
    : status === 'board-waiting' ? strings.connection.boardWaiting
    : status === 'connecting' ? strings.connection.connecting
    : status === 'standby' ? strings.connection.standby
    : strings.connection.offline
  return (
    <div className="k-statusbar">
      <span className="k-statusbar__label">{strings.connection.statusLabel}</span>
      <span className={`k-chip k-chip--${status}`} role="status">
        {status === 'connecting'
          ? <Icon name="yukleniyor" size={14} className="tp-spin" />
          : <span className="k-chip__dot" aria-hidden="true" />}
        {label}
      </span>
    </div>
  )
}

function BoardTab({ state, now, status, offlineVisible, standbyReason, confirmed, send, link }: {
  state: BoardStateV2 | null
  now: number
  status: LinkStatus
  offlineVisible: boolean
  standbyReason: StandbyReason
  confirmed: ReadonlySet<string>
  send: Send
  link: BoardLink
}) {
  const offline = status === 'offline' && offlineVisible
  const waiting = status === 'board-waiting'
  if (offline) {
    return (
      <div className="k-state-screen" data-reveal>
        <StateMark kind="offline" />
        <strong>{strings.connection.offline}</strong>
        <p>{strings.connection.offlineHint}</p>
      </div>
    )
  }
  if (waiting) {
    return (
      <div className="k-state-screen" data-reveal>
        <StateMark kind="board-off" />
        <strong>{strings.connection.boardWaiting}</strong>
        <p>{strings.connection.shellOffline}</p>
      </div>
    )
  }
  return (
    <div className="k-live">
      <ScreenView link={link} state={state} send={send} now={now}
        canAsk={status === 'board-online' || status === 'demo'} />
      {status === 'standby' && standbyReason && (
        <p className="k-standby" data-reveal>
          {standbyReason === 'released' ? strings.system.released
            : standbyReason === 'ended' ? strings.connection.endedByBoard : strings.connection.replaced}
        </p>
      )}
      <RemotePad state={state} send={send} confirmed={confirmed} />
    </div>
  )
}
