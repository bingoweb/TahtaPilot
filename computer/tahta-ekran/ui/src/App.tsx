// The list of areas, the command line, the page, and what is said over it.
import type { ComponentChildren } from 'preact'
import { useEffect, useErrorBoundary, useLayoutEffect, useMemo, useRef, useState } from 'preact/hooks'
import { Icon } from '@tahtapilot/assets/preact'
import type { IconName } from '@tahtapilot/assets'
import { themeById } from '@tahtapilot/theme'
import { BoardsDialog } from './BoardsDialog.tsx'
import { ask, listen, tell, type Trace } from './bridge.ts'
import { problems as wrong } from './health.ts'
import { areaOf, areasFor, has, HereContext, PAGES, type Area, type Here, type PageName, type Shown } from './pages.ts'
import { Palette } from './Palette.tsx'
import { Button, Lcd, QuestionDialog, State } from './parts.tsx'
import { ShowDialog } from './ShowDialog.tsx'
import { attempt, loadTasks, unsay, useAsk, useBoard, useConnected, watched } from './state.ts'
import { percent, refusal, size } from './text.ts'
import type { Disk, Health as Facts, Job, Strip, Updates as Waits } from './types.ts'
import { Boards } from './pages/Boards.tsx'
import { Devices } from './pages/Devices.tsx'
import { Disks } from './pages/Disks.tsx'
import { Events } from './pages/Events.tsx'
import { Files } from './pages/Files.tsx'
import { Health } from './pages/Health.tsx'
import { Logs } from './pages/Logs.tsx'
import { Look } from './pages/Look.tsx'
import { Network } from './pages/Network.tsx'
import { Overview } from './pages/Overview.tsx'
import { Advanced } from './pages/Advanced.tsx'
import { Tweaks } from './pages/Tweaks.tsx'
import { Power } from './pages/Power.tsx'
import { Processes } from './pages/Processes.tsx'
import { Programs } from './pages/Programs.tsx'
import { Scenes } from './pages/Scenes.tsx'
import { Services } from './pages/Services.tsx'
import { Settings } from './pages/Settings.tsx'
import { Startup } from './pages/Startup.tsx'
import { System } from './pages/System.tsx'
import { Tasks } from './pages/Tasks.tsx'
import { Terminal } from './pages/Terminal.tsx'
import { Timers } from './pages/Timers.tsx'
import { Updates } from './pages/Updates.tsx'
import { Users } from './pages/Users.tsx'
import { Wall } from './pages/Wall.tsx'
import { Web } from './pages/Web.tsx'

const school = themeById(import.meta.env['VITE_TP_THEME'] as string | undefined)

export function App() {
  const [page, setPage] = useState<PageName>('overview')
  const last = useRef<PageName>('overview')
  /** Where each area was left. */
  const left = useRef(new Map<string, PageName>())
  const [unit, setUnit] = useState('')
  const [asking, setAsking] = useState(false)
  const [shown, setShown] = useState<Shown | null>(null)
  const [choosing, setChoosing] = useState(false)
  const [typed, setTyped] = useState({ command: '', turn: 0 })
  // Opened at the first visit, and then left open.
  const terminal = useRef(false)
  terminal.current ||= page === 'terminal'
  const connected = useConnected()
  const said = useSaid()
  const areas = useRef(areasFor(said))
  areas.current = areasFor(said)
  // Another board may not have the page that is open.
  useEffect(() => {
    if (!has(said, page)) setPage('overview')
  }, [said, page])
  // Before the paint: the window puts the live picture where the page was.
  useLayoutEffect(() => {
    if (page !== 'screen') last.current = page
    const area = areaOf(page)
    if (area) left.current.set(area.label, page)
    tell('page', { screen: page === 'screen', look: page === 'overview' || page === 'settings' })
  }, [page])
  useEffect(
    () => listen((what) => {
      if (what === 'back') setPage(last.current)
      if (what === 'screen') setPage('screen')
    }),
    [],
  )
  useEffect(() => {
    // An older board has no tasks; its page says so.
    if (connected) loadTasks().catch(() => undefined)
  }, [connected])
  const enter = ({ label, pages: [first] }: Area) => setPage(left.current.get(label) ?? first)
  useEffect(() => {
    const keys = (e: KeyboardEvent) => {
      const area = e.altKey && !e.ctrlKey && !e.shiftKey ? areas.current[Number(/^Digit([1-9])$/.exec(e.code)?.[1]) - 1] : undefined
      if (e.key === 'F11') tell('full')
      else if (e.key === 'F12') setPage((now) => (now === 'screen' ? last.current : 'screen'))
      // In the terminal it is the program's: nano cuts a line with it.
      else if (e.ctrlKey && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'k' && !(e.target as Element).closest('.xterm')) {
        // Not over a question that waits for its answer.
        if (!document.querySelector('dialog[open]')) {
          // Beside the live screen there is only the list to be seen.
          setPage((now) => (now === 'screen' ? last.current : now))
          setAsking(true)
        }
      }
      else if (area && !(e.target as Element).closest('.xterm')) {
        if (!document.querySelector('dialog[open]')) enter(area)
      }
      // It would load the page anew; the pages have their own.
      else if (e.key !== 'F5') return
      e.preventDefault()
    }
    const menu = (e: MouseEvent) => {
      if (!(e.target as Element).closest('input, textarea, pre')) e.preventDefault()
    }
    addEventListener('keydown', keys)
    addEventListener('contextmenu', menu)
    return () => {
      removeEventListener('keydown', keys)
      removeEventListener('contextmenu', menu)
    }
  }, [])
  const here = useMemo((): Here => ({
    page,
    go: setPage,
    show: setShown,
    boards: () => setChoosing(true),
    type: (command) => {
      setTyped((now) => ({ command, turn: now.turn + 1 }))
      setPage('terminal')
    },
  }), [page])
  const logs = (of: string) => {
    setUnit(of)
    setPage('logs')
  }
  const pages: Record<PageName, ComponentChildren> = {
    overview: <Overview />,
    boards: <Boards />,
    screen: null,
    files: <Files />,
    programs: <Programs />,
    updates: <Updates />,
    scenes: <Scenes />,
    tasks: <Tasks />,
    settings: <Settings />,
    look: <Look />,
    power: <Power />,
    advanced: <Advanced />,
    tweaks: <Tweaks />,
    network: <Network />,
    startup: <Startup />,
    users: <Users />,
    devices: <Devices />,
    health: <Health go={setPage} logs={logs} />,
    events: <Events />,
    wall: <Wall />,
    web: <Web />,
    disks: <Disks />,
    system: <System />,
    terminal: null,
    processes: <Processes />,
    services: <Services logs={logs} />,
    timers: <Timers go={setPage} />,
    logs: <Logs unit={unit} forget={() => setUnit('')} />,
  }
  return (
    <HereContext.Provider value={here}>
      <div className={page === 'screen' ? 'y-app is-live' : 'y-app'}>
        <aside className="y-side">
          <div className="y-brand" onMouseDown={hold}>
            {school.logoUrl && <img src={school.logoUrl} alt="" />}
            <p><strong>{school.schoolName}</strong><small>Tahta yönetimi</small></p>
          </div>
          <Tree page={page} enter={enter} go={setPage} />
          <Now change={() => setChoosing(true)} />
          <Connection />
        </aside>
        <main className="y-main">
          <Prompt open={() => setAsking(true)} />
          <Guard key={page}>{pages[page]}</Guard>
          {terminal.current && (
            <div className={page === 'terminal' ? 'y-hold' : 'y-hold y-hold--away'}>
              <Guard><Terminal shown={page === 'terminal'} typed={typed} /></Guard>
            </div>
          )}
          <Messages />
          <Foot />
        </main>
        <Frame />
        {asking && <Palette close={() => setAsking(false)} />}
        {shown && <ShowDialog first={shown} close={() => setShown(null)} />}
        {choosing && <BoardsDialog close={() => setChoosing(false)} />}
        <QuestionDialog />
        <Watch />
      </div>
    </HereContext.Provider>
  )
}

/** The pages the board said it has, the same list while it says the same. */
function useSaid(): string[] | undefined {
  const said = useBoard((s) => s.pages)
  return useMemo(() => said?.split(' '), [said])
}

/** The nine areas, and under the open one its pages. */
function Tree({ page, enter, go }: { page: PageName; enter: (area: Area) => void; go: (page: PageName) => void }) {
  const open = areaOf(page)
  const areas = areasFor(useSaid())
  const tree = useRef<HTMLElement>(null)
  // In a low window the open area's pages may reach past the rail: the page that is shown stays in sight.
  useEffect(() => tree.current?.querySelector('[aria-current="page"]')?.scrollIntoView({ block: 'nearest' }), [page])
  return (
    <nav ref={tree} className="y-tree" aria-label="Bölümler">
      {areas.map((area, i) => {
        const { label, icon, pages } = area
        const many = pages.length > 1
        // Beside the live screen only the areas are to be seen.
        return (
          <div key={label}>
            <button
              type="button" className="y-tree__area" aria-keyshortcuts={`Alt+${i + 1}`}
              aria-current={area.label === open?.label && !many ? 'page' : undefined} aria-expanded={many ? area.label === open?.label : undefined} onClick={() => enter(area)}
            >
              <Icon name={icon} size={20} />
              {label}
              {label === 'Bakım' && <Warnings />}
              {label === 'Programlar' && <Waiting />}
              <kbd aria-hidden>Alt {i + 1}</kbd>
            </button>
            {many && area.label === open?.label && (
              <ul>
                {pages.map((name) => (
                  <li key={name}><button type="button" aria-current={name === page ? 'page' : undefined} onClick={() => go(name)}>{PAGES[name].title}</button></li>
                ))}
              </ul>
            )}
          </div>
        )
      })}
    </nav>
  )
}

function Mark({ count, what, bad = false }: { count: number | undefined; what: string; bad?: boolean | undefined }) {
  if (!count) return null
  return <span className={bad ? 'y-mark is-red' : 'y-mark'} title={`${count} ${what}`}>{count > 99 ? '99+' : count}<span className="y-unseen"> {what}</span></span>
}
function Warnings() {
  const problems = useBoard((s) => s.problems)
  return <Mark count={problems?.length} what="uyarı" bad={problems?.[0]?.bad} />
}
function Waiting() {
  return <Mark count={useBoard((s) => s.waiting)} what="güncelleme bekliyor" />
}

/** Asks what stands beside every page. It draws nothing, so no page is drawn with each answer. */
function Watch() {
  const { data } = useAsk<Facts>('health.get', {}, { every: 120_000, aside: true })
  const disks = useAsk<Disk[]>('disks.get', {}, { every: 300_000, aside: true })
  const status = useBoard((s) => s.status)
  // Asked anew when a job is over: it may have brought the updates.
  const busy = useBoard((s) => !!s.status?.job && s.status.job.state !== 'done' && s.status.job.state !== 'failed')
  const updates = useAsk<Waits>('packages.updates', {}, { every: 1_800_000, skip: busy || !has(status?.pages, 'updates') })
  const waiting = updates.data?.waiting.length
  // An older board never says it.
  const problems = data && status && (disks.data ?? disks.error) ? wrong(data, status, disks.data).filter((p) => !p.past) : undefined
  const now = JSON.stringify([problems, waiting])
  useEffect(() => watched({ problems, waiting }), [now])
  return null
}

/** Takes the window by where it was pressed, as its title bar would. */
function hold(e: MouseEvent) {
  // The second press of a double click enlarges it: once the window is being moved no click comes back.
  if (e.button === 0 && !(e.target as Element).closest('button, input, a')) tell(e.detail === 2 ? 'large' : 'drag')
}

/** What the system's frame gave: the three keys of a window and edges that size it. */
function Frame() {
  const edges = ['n', 's', 'e', 'w', 'ne', 'nw', 'se', 'sw']
  // A window that fills the screen has no edge to be sized from.
  const [large, setLarge] = useState(false)
  useEffect(() => {
    const look = () => setLarge(innerWidth >= screen.availWidth && innerHeight >= screen.availHeight)
    look()
    addEventListener('resize', look)
    return () => removeEventListener('resize', look)
  }, [])
  const name = large ? 'Eski boyutuna getir' : 'Büyüt'
  return (
    <>
      <div className="y-window" role="group" aria-label="Pencere">
        <button type="button" className="y-window__small" aria-label="Küçült" title="Küçült" onClick={() => tell('small')} />
        <button type="button" className="y-window__large" aria-label={name} title={name} onClick={() => tell('large')} />
        <button type="button" className="y-window__close" aria-label="Kapat" title="Kapat" onClick={() => tell('close')} />
      </div>
      {!large && edges.map((edge) => <div key={edge} className={`y-edge y-edge--${edge}`} onPointerDown={(e) => e.button === 0 && tell('resize', { edge })} />)}
    </>
  )
}

/** The band: the line that finds everything, and who is at the board. */
function Prompt({ open }: { open: () => void }) {
  const desktop = useBoard((s) => s.status?.desktop)
  // Nobody is at the board while no one is signed in.
  const who = desktop?.user ?? 'Tahta'
  const about = { open: 'Oturumu açık', locked: 'Ekran kilitli', out: 'Oturum kapalı', unknown: 'Yanıt bekleniyor' }
  return (
    <div className="y-prompt" onMouseDown={hold}>
      <button type="button" onClick={open} aria-keyshortcuts="Control+K">
        <Icon name="arama" size={17} />
        <span>Sayfa, ayar, program ya da komut arayın</span>
        <kbd>Ctrl K</kbd>
      </button>
      {desktop && (
        <p>
          <span><strong>{who}</strong><small>{about[desktop.state]}</small></span>
          <b aria-hidden>{who.charAt(0).toLocaleUpperCase('tr-TR')}</b>
        </p>
      )}
    </div>
  )
}

/** One page that cannot be drawn does not take the others with it. */
function Guard({ children }: { children: ComponentChildren }) {
  const [broken, again] = useErrorBoundary((error) => console.error(error))
  if (!broken) return <>{children}</>
  return (
    <div className="y-fill">
      <State icon="uyari" title="Bu sayfa gösterilemedi">
        <Button onClick={again}>Yeniden dene</Button>
      </State>
    </div>
  )
}

/** Which board everything here is done to. */
function Now({ change }: { change: () => void }) {
  const name = useBoard((s) => s.pc.board.name)
  return (
    <div className="y-now">
      <p><small>Yönetilen tahta</small><strong title={name}>{name}</strong></p>
      <Button icon="tahta" onClick={change} aria-label="Tahta değiştir ya da ekle" title="Tahta değiştir ya da ekle" />
    </div>
  )
}

function Connection() {
  const down = useBoard((s) => s.pc.down)
  const tone = down === null ? 'on' : down ? 'off' : 'wait'
  return (
    <div className={`y-link-state is-${tone}`} role="status" title={down ?? ''}>
      <strong><i />{{ on: 'Bağlı', off: 'Bağlı değil', wait: 'Bağlanıyor' }[tone]}</strong>
      {tone === 'off' && <button type="button" onClick={() => tell('retry')}>Dene</button>}
    </div>
  )
}

/** What a button really asked of the board, and how the board is meanwhile. */
function Foot() {
  const [last, setLast] = useState<Trace & { at: string }>()
  const status = useBoard((s) => s.status)
  const load = useBoard((s) => s.load.at(-1)?.load)
  const speed = useBoard((s) => s.speed)
  useEffect(
    () => listen((what, data) => {
      if (what === 'trace') setLast({ ...(data as Trace), at: new Date().toLocaleTimeString('tr-TR') })
    }),
    [],
  )
  const used = status?.memory[0] ? 1 - status.memory[1] / status.memory[0] : undefined
  const high = (part: number | undefined, most: number) => (part !== undefined && part >= most ? 'is-no' : '')
  return (
    <div className="y-trace" aria-hidden>
      <div>
        {last && <><span>Son işlem: {last.at}</span><b>{last.what}</b><span className={last.error && 'is-no'}>{last.error || 'tamamlandı'}</span><span>{last.took} ms</span></>}
      </div>
      {status && (
        <div>
          {load !== undefined && <span className={high(load, 0.95)}>İşlemci <Lcd value={String(Math.round(load * 100))} digits={3} /> %</span>}
          {used !== undefined && <span className={high(used, 0.95)}>Bellek <Lcd value={String(Math.round(used * 100))} digits={3} /> %</span>}
          {status.heat != null && <span className={high(status.heat, 80)}>Sıcaklık <Lcd value={String(status.heat)} digits={3} /> °C</span>}
          {speed && <span>↓ <Lcd value={size(speed[0]).split(' ')[0] ?? ''} digits={4} /> {size(speed[0]).split(' ')[1]}/sn</span>}
          {speed && <span>↑ <Lcd value={size(speed[1]).split(' ')[0] ?? ''} digits={4} /> {size(speed[1]).split(' ')[1]}/sn</span>}
        </div>
      )}
    </div>
  )
}

function Messages() {
  const strip = useBoard((s) => s.pc.strip)
  const job = useBoard((s) => s.status?.job)
  const notice = useBoard((s) => s.notice)
  // Beside a failure, never instead of it.
  const slow = useBoard((s) => s.slow > 0 && s.notice?.tone !== 'busy')
  const down = useBoard((s) => s.pc.down)
  return (
    <div className="y-messages" aria-live="polite">
      {down && <Message tone="failed" text={down}><Button onClick={() => tell('retry')}>Yeniden dene</Button></Message>}
      {notice && (
        <Message tone={notice.tone} text={notice.text}>
          {notice.tone === 'failed' && <Button onClick={unsay}>Kapat</Button>}
        </Message>
      )}
      {slow && <Message tone="busy" text="Tahtanın yanıtı bekleniyor." />}
      {job && <JobMessage job={job} />}
      {strip && <StripMessage strip={strip} />}
    </div>
  )
}

function Message({ tone, text, part, children }: { tone: Strip['tone']; text: string; part?: number | null | undefined; children?: ComponentChildren }) {
  const icon: IconName = { plain: 'uyari', busy: 'yukleniyor', done: 'onay', failed: 'uyari' }[tone] as IconName
  return (
    <div className={`y-message is-${tone} tp-fade-in`}>
      <Icon name={icon} size={20} className={tone === 'busy' ? 'tp-spin' : ''} />
      <p>{text}</p>
      {children}
      {tone === 'busy' && part != null && <span className="y-message__part" style={{ width: `${part * 100}%` }} />}
    </div>
  )
}

function StripMessage({ strip }: { strip: Strip }) {
  return (
    <Message tone={strip.tone} text={strip.text} part={strip.part}>
      {strip.buttons.map((label) => <Button key={label} onClick={() => tell('strip', { button: label })}>{label}</Button>)}
    </Message>
  )
}

function JobMessage({ job }: { job: Job }) {
  const names = useBoard((s) => s.names)
  const [now, then, not] = {
    install: ['kuruluyor', 'kuruldu', 'kurulamadı'],
    remove: ['kaldırılıyor', 'kaldırıldı', 'kaldırılamadı'],
    upgrade: ['güncelleniyor', 'güncellendi', 'güncellenemedi'],
    refresh: ['yenileniyor', 'yenilendi', 'yenilenemedi'],
  }[job.work] as [string, string, string]
  const what = job.work === 'upgrade' ? 'Pardus' : job.work === 'refresh' ? 'Güncelleme listesi' : `“${names[job.package] ?? job.package}”`
  if (job.state === 'done' || job.state === 'failed') {
    const text = job.state === 'done' ? `${what} ${then}.` : `${what} ${not}. ${refusal(job.work === 'refresh' && job.why !== 'kurulum' && job.why !== 'dolu' ? 'depo-biri' : job.why ?? 'olmadi')}`
    return <Message tone={job.state} text={text}><Button onClick={() => void attempt(ask('packages.seen'))}>Tamam</Button></Message>
  }
  // A Windows board tells no percentage, only what it is doing.
  const how = job.part == null
    ? { starting: ': hazırlanıyor', downloading: ': indiriliyor', installing: '' }[job.state]
    : `: ${job.state === 'downloading' ? 'indiriliyor, ' : ''}${percent(job.part)}`
  return <Message tone="busy" text={`${what} ${now}${how}.`} part={job.part} />
}
