// The list of pages, the page, and what is said over it.
import type { ComponentChildren } from 'preact'
import { useEffect, useErrorBoundary, useLayoutEffect, useRef, useState } from 'preact/hooks'
import { Icon } from '@tahtapilot/assets/preact'
import type { IconName } from '@tahtapilot/assets'
import { ask, listen, tell, type Trace } from './bridge.ts'
import { Button, QuestionDialog, State } from './parts.tsx'
import { attempt, loadTasks, unsay, useBoard, useConnected } from './state.ts'
import { percent, refusal } from './text.ts'
import type { Job, Strip } from './types.ts'
import { Devices } from './pages/Devices.tsx'
import { Disks } from './pages/Disks.tsx'
import { Files } from './pages/Files.tsx'
import { Health } from './pages/Health.tsx'
import { Logs } from './pages/Logs.tsx'
import { Look } from './pages/Look.tsx'
import { Network } from './pages/Network.tsx'
import { Overview } from './pages/Overview.tsx'
import { Power } from './pages/Power.tsx'
import { Processes } from './pages/Processes.tsx'
import { Programs } from './pages/Programs.tsx'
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

export type PageName = 'overview' | 'screen' | 'files' | 'programs' | 'updates' | 'tasks' | 'settings' | 'look' | 'power' | 'network' | 'startup' | 'users' | 'devices' | 'health' | 'wall' | 'disks' | 'system' | 'terminal' | 'processes' | 'services' | 'timers' | 'logs'
type Entry = [PageName, string, IconName]
const GROUPS: [string, Entry[]][] = [
  ['Tahta', [
    ['overview', 'Genel bakış', 'genel-bakis'],
    ['screen', 'Canlı ekran', 'tahta'],
    ['files', 'Dosyalar', 'klasor'],
    ['programs', 'Programlar', 'programlar'],
    ['updates', 'Güncellemeler', 'guncelleme'],
  ]],
  ['Ayarlar', [
    ['tasks', 'Otomatik görevler', 'gorev'],
    ['settings', 'Ses ve ekran', 'ayarlar'],
    ['look', 'Görünüm', 'gorsel'],
    ['network', 'Ağ', 'baglanti'],
    ['devices', 'Yazıcı ve Bluetooth', 'yazici'],
    ['users', 'Kullanıcılar', 'kullanici'],
    ['startup', 'Açılış programları', 'acilis'],
    ['power', 'Kilit ve güç', 'guc'],
    ['system', 'Sistem ve saat', 'bilgi'],
  ]],
  ['Sistem', [
    ['health', 'Sağlık ve donanım', 'saglik'],
    ['wall', 'Güvenlik duvarı', 'kalkan'],
    ['disks', 'Depolama', 'disk'],
    ['terminal', 'Terminal', 'terminal'],
    ['processes', 'İşlemler', 'islemler'],
    ['services', 'Hizmetler', 'hizmet'],
    ['timers', 'Zamanlanmış görevler', 'gecmis'],
    ['logs', 'Günlükler', 'gunluk'],
  ]],
]

export function App() {
  const [page, setPage] = useState<PageName>('overview')
  const last = useRef<PageName>('overview')
  const [unit, setUnit] = useState('')
  // Opened at the first visit, and then left open.
  const terminal = useRef(false)
  terminal.current ||= page === 'terminal'
  const connected = useConnected()
  // Before the paint: the window puts the live picture where the page was.
  useLayoutEffect(() => {
    if (page !== 'screen') last.current = page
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
  useEffect(() => {
    const keys = (e: KeyboardEvent) => {
      if (e.key === 'F11') tell('full')
      else if (e.key === 'F12') setPage((now) => (now === 'screen' ? last.current : 'screen'))
      // It would load the page anew; the pages have their own.
      else if (e.key !== 'F5') return
      e.preventDefault()
    }
    const menu = (e: MouseEvent) => {
      if (!(e.target as Element).closest('input, pre')) e.preventDefault()
    }
    addEventListener('keydown', keys)
    addEventListener('contextmenu', menu)
    return () => {
      removeEventListener('keydown', keys)
      removeEventListener('contextmenu', menu)
    }
  }, [])
  const logs = (of: string) => {
    setUnit(of)
    setPage('logs')
  }
  const pages: Record<PageName, ComponentChildren> = {
    overview: <Overview go={setPage} />,
    screen: null,
    files: <Files />,
    programs: <Programs />,
    updates: <Updates />,
    tasks: <Tasks />,
    settings: <Settings />,
    look: <Look />,
    power: <Power />,
    network: <Network />,
    startup: <Startup />,
    users: <Users />,
    devices: <Devices />,
    health: <Health go={setPage} logs={logs} />,
    wall: <Wall />,
    disks: <Disks />,
    system: <System />,
    terminal: null,
    processes: <Processes />,
    services: <Services logs={logs} />,
    timers: <Timers go={setPage} />,
    logs: <Logs unit={unit} forget={() => setUnit('')} />,
  }
  return (
    <div className="y-app">
      <aside className="y-side">
        <div className="y-brand">
          <span className="y-brand__mark"><Icon name="tahta" size={22} /></span>
          <span><strong>TahtaPilot</strong><small>Tahta yönetimi</small></span>
        </div>
        <nav aria-label="Sayfalar">
          {GROUPS.map(([group, entries]) => (
            <div key={group} role="group" aria-label={group}>
              <h2 aria-hidden>{group}</h2>
              {entries.map(([name, label, icon]) => (
                <button key={name} type="button" aria-current={page === name ? 'page' : undefined} onClick={() => setPage(name)}>
                  <Icon name={icon} size={19} />
                  {label}
                </button>
              ))}
            </div>
          ))}
        </nav>
        <Connection />
      </aside>
      <main className="y-main">
        <Guard key={page}>{pages[page]}</Guard>
        {terminal.current && (
          <div className={page === 'terminal' ? 'y-hold' : 'y-hold y-hold--away'}>
            <Guard><Terminal shown={page === 'terminal'} /></Guard>
          </div>
        )}
        <Messages />
        <LastAsked />
      </main>
      <QuestionDialog />
    </div>
  )
}

/** One page that cannot be drawn does not take the others with it. */
function Guard({ children }: { children: ComponentChildren }) {
  const [broken, again] = useErrorBoundary()
  if (!broken) return <>{children}</>
  return (
    <div className="y-fill">
      <State icon="uyari" title="Bu sayfa gösterilemedi">
        <Button onClick={again}>Yeniden dene</Button>
      </State>
    </div>
  )
}

function Connection() {
  const pc = useBoard((s) => s.pc)
  const desktop = useBoard((s) => s.status?.desktop)
  const tone = pc.down === null ? 'on' : pc.down ? 'off' : 'wait'
  const about = { open: 'Oturum açık', locked: 'Ekran kilitli', out: 'Oturum kapalı' }
  return (
    <div className={`y-link-state is-${tone}`} role="status">
      <strong><i />{{ on: 'Tahtaya bağlı', off: 'Bağlantı yok', wait: 'Bağlanıyor' }[tone]}</strong>
      {tone === 'on' && desktop && <span>{about[desktop.state]}{desktop.user && `: ${desktop.user}`}</span>}
      {tone === 'off' && (
        <>
          <span>{pc.down}</span>
          <button type="button" onClick={() => tell('retry')}>Yeniden dene</button>
        </>
      )}
    </div>
  )
}

/** For those who want to see what a button really asks of the board. */
function LastAsked() {
  const [last, setLast] = useState<Trace & { at: string }>()
  useEffect(
    () => listen((what, data) => {
      if (what === 'trace') setLast({ ...(data as Trace), at: new Date().toLocaleTimeString('tr-TR') })
    }),
    [],
  )
  return (
    <div className="y-trace" aria-hidden>
      <b>tahta:~#</b>
      {last && <><span>{last.what}</span><span className={last.error && 'is-no'}>{last.error || 'tamam'}</span><span>{last.took} ms</span><span>{last.at}</span></>}
    </div>
  )
}

function Messages() {
  const strip = useBoard((s) => s.pc.strip)
  const job = useBoard((s) => s.status?.job)
  const notice = useBoard((s) => s.notice)
  return (
    <div className="y-messages" aria-live="polite">
      {notice && (
        <Message tone={notice.tone} text={notice.text}>
          {notice.tone === 'failed' && <Button onClick={unsay}>Kapat</Button>}
        </Message>
      )}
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
  const how = job.part == null ? 'hazırlanıyor' : `${job.state === 'downloading' ? 'indiriliyor, ' : ''}${percent(job.part)}`
  return <Message tone="busy" text={`${what} ${now}: ${how}.`} part={job.part} />
}
