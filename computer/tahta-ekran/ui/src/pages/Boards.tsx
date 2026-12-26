// Every board this computer manages at one glance: which are on, and what is wrong with them.
import type { ComponentChildren } from 'preact'
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'preact/hooks'
import { Icon } from '@tahtapilot/assets/preact'
import { useAnswers } from '../answers.ts'
import { ask, tell } from '../bridge.ts'
import type { Problem } from '../health.ts'
import { InstallDialog } from '../InstallDialog.tsx'
import { isOver, jobText } from '../job.ts'
import { begin, behindOf, BEGUN, doOn, due, EVERY, forgetResults, jobSeen, lookAtAll, scenesOf, sentence, switchOff, whole, wrongNow, type Aim, type Look, type Offered, type Outcome, type Result, type Told, type Work } from '../others.ts'
import { has } from '../pages.ts'
import { Button, Ended, Page, Panel } from '../parts.tsx'
import { missed } from '../scenes.ts'
import { ShowDialog } from '../ShowDialog.tsx'
import { attempt, confirm, learn, say, unseen, useAsk, useBoard, useConnected, useKept } from '../state.ts'
import { date, size, why } from '../text.ts'
import type { BoardName, Disk, Health, Job, NewBoard, Ran, Scene, Status, Updates } from '../types.ts'

const at = (ms: number) => date(new Date(ms))

/** What this window knows of its own board, over its own connection. */
function useOwn(): { look: Look; ready: boolean; asking: boolean; again: () => void } {
  const connected = useConnected()
  const status = useBoard((s) => s.status)
  const skip = !has(useBoard((s) => s.pages)?.split(' '), 'updates')
  const every = EVERY
  const busy = Boolean(status?.job && !isOver(status.job))
  const health = useAsk<Health>('health.get', {}, { every, aside: true })
  const disks = useAsk<Disk[]>('disks.get', {}, { every, aside: true })
  const updates = useAsk<Updates>('packages.updates', {}, { every, skip, aside: true })
  // What was waiting may be installed now.
  const was = useRef(busy)
  const { again } = updates
  useEffect(() => {
    if (was.current && !busy && !skip) void again()
    was.current = busy
  }, [busy, skip, again])
  return {
    look: { status, health: health.data ?? null, disks: disks.data ?? null, updates: updates.data ?? null },
    ready: !connected || Boolean(status && (health.data ?? health.error) && (disks.data ?? disks.error)),
    asking: !skip && !updates.data && !updates.error,
    again: () => { for (const one of [health, disks, updates]) void one.again() },
  }
}

export function Boards() {
  const kept = useKept()
  const own = useOwn()
  const connected = useConnected()
  const boards = useBoard((s) => s.pc.boards)
  const now = useBoard((s) => s.pc.board.id)
  const waking = useBoard((s) => s.pc.waking.length)
  const held = useBoard((s) => s.pc.held)
  const others = boards.filter((b) => b.id !== now).map((b) => b.id).toSorted().join(' ')
  // Looked at when the page opens, when a board joins the list or has been called, and every five minutes.
  const looking = useMemo(() => ({ go: (): void => undefined }), [])
  useEffect(() => {
    const open = new AbortController()
    const go = () => void lookAtAll(others.split(' ').filter(Boolean), open.signal)
    // Nothing is asked for a window that nobody sees; it is made up for when it is back.
    let owed = true
    const look = () => {
      if (unseen() || !(owed || due(Date.now()))) return
      owed = false
      go()
    }
    looking.go = go
    look()
    const timer = setInterval(look, 10_000)
    document.addEventListener('visibilitychange', look)
    return () => {
      open.abort()
      clearInterval(timer)
      document.removeEventListener('visibilitychange', look)
    }
  }, [others, waking])
  const all = boards.map((board) => {
    const mine = board.id === now
    const found = kept.found?.find((f) => f.id === board.id)
    const picture = kept.pictures[board.id]
    const online = mine && connected ? true : found?.online
    const look = mine ? (connected && own.ready ? own.look : undefined) : picture?.look
    const wrong = mine ? (connected ? '' : 'Tahtaya bağlı değilsiniz.') : picture?.wrong ?? ''
    const told = mine ? undefined : kept.jobs[board.id]
    const job = mine ? look?.status?.job : told?.text ? undefined : told?.job
    return { board, mine, found, online, look, wrong, told, job, seen: mine ? 0 : picture?.at ?? 0, problems: look ? wrongNow(look) : [] }
  })
  const busy = kept.busy || !own.ready
  const text = busy ? 'Tahtalara bakılıyor' : kept.wrong || sentence(all.map((b) => ({
    online: b.online, reached: !b.wrong && Boolean(b.look), whole: Boolean(b.look && whole(b.look)), warnings: b.problems.length,
  })))
  const [marked, setMarked] = useState<ReadonlySet<string>>(new Set())
  /** With the boards that were chosen when it was opened. */
  const [asking, setAsking] = useState<{ what: 'message' | 'page' | 'scenes' | 'install'; on: BoardName[] } | null>(null)
  const online = all.filter((b) => b.online && !(b.mine && !connected)).map((b) => b.board)
  const chosen = online.filter((b) => marked.has(b.id))
  const on = JSON.stringify(online.map((b) => b.id))
  // One that went away is not chosen any more when it comes back.
  useEffect(() => setMarked((old) => new Set((JSON.parse(on) as string[]).filter((id) => old.has(id)))), [on])
  const ids = JSON.stringify(chosen.map((b) => b.id))
  // Files go to them, also what is dropped on the window.
  useEffect(() => tell('boards.targets', { ids: JSON.parse(ids) as string[] }), [ids])
  useEffect(() => () => tell('boards.targets', { ids: [] }), [])
  const mark = (id: string) => setMarked((old) => {
    const next = new Set(old)
    if (!next.delete(id)) next.add(id)
    return next
  })
  const tellAll = async (all: Promise<Outcome | null>) => {
    const said = await all
    if (said) say(said.text, said.well ? 'done' : 'failed')
  }
  const run = (work: Work, on: BoardName[]) => tellAll(doOn(on, now, work))
  // Without a list nobody knows who is on; one that is not on it cannot be called through.
  const maybeOn = all.filter((b) => kept.wrong || !kept.found || b.online).map((b) => b.board)
  const off = () => tellAll(switchOff(chosen, maybeOn, now, own.look.status?.job, (question) => confirm({ ...question, apart: true })))
  const install = async ({ name, packages }: Offered, { to, none, lost }: Aim) => {
    const names = (of: BoardName[]) => of.map((b) => b.name).join(', ')
    const text = ['Kurulum tahtada sürer; bu pencereyi kapatabilirsiniz. Bitene kadar tahtaları kapatmayın.']
    if (to.some((b) => all.find((one) => one.board.id === b.id)?.look?.status?.os === 'windows')) text.push('Windows tahtalarda programın lisans koşulları kabul edilmiş olur.')
    if (none.length) text.push(`Program şu tahtaların listesinde yok: ${names(none)}.`)
    if (lost.length) text.push(`Program listesi alınamayan tahtalara kurulmaz: ${names(lost)}.`)
    if (!(await confirm({ title: `“${name}” kurulsun mu?`, text: text.join(' '), list: to.map((b) => b.name), yes: 'Kur', apart: true }))) return
    learn(Object.fromEntries(Object.values(packages).map((one) => [one, name])))
    const not = Object.fromEntries([
      ...none.map((b) => [b.id, 'Program bu tahtanın listesinde bulunamadı.'] as const),
      ...lost.map((b) => [b.id, 'Program listesi alınamadığı için kurulum başlatılmadı.'] as const),
    ])
    await tellAll(doOn([...to, ...none, ...lost], now, begin('packages.install', now, packages, not), undefined, [], BEGUN))
  }
  // Those that are at one already refuse a second.
  const behind = behindOf(all, chosen)
  const upgrade = async () => {
    const yes = await confirm({
      title: `${behind.length} tahtada bekleyen güncellemeler kurulsun mu?`,
      text: 'Kurulum sırasında tahtalar kullanılabilir. Yeniden başlatma yapılmaz. Bitene kadar tahtaları kapatmayın.',
      list: behind.map((b) => `${b.board.name}: ${b.look?.updates?.waiting.length} güncelleme`), yes: 'Güncelle', apart: true,
    })
    if (yes) await tellAll(doOn(behind.map((b) => b.board), now, begin('packages.upgrade', now), undefined, [], BEGUN))
  }
  const under = chosen.length > 0 && (
    <div className="y-fleet__strip" role="group" aria-label="Seçilen tahtalarda yapılacaklar">
      <strong>{chosen.length} tahta seçildi</strong>
      <Button icon="mesaj" onClick={() => setAsking({ what: 'message', on: chosen })}>Mesaj göster</Button>
      <Button icon="dunya" onClick={() => setAsking({ what: 'page', on: chosen })}>Sayfa aç</Button>
      <Button icon="gonder" onClick={() => tell('boards.upload')}>Dosya gönder</Button>
      <Button icon="devam" onClick={() => setAsking({ what: 'scenes', on: chosen })}>Senaryo çalıştır</Button>
      <Button icon="programlar" onClick={() => setAsking({ what: 'install', on: chosen })}>Program kur</Button>
      <Button icon="guncelleme" disabled={!behind.length} title={behind.length ? undefined : 'Seçilen tahtalarda şu anda başlatılabilecek güncelleme yok'} onClick={() => void upgrade()}>Güncelle</Button>
      <Button icon="kilit" onClick={() => void run({ what: 'power.lock', with: {}, done: 'Ekran kilitlendi.' }, chosen)}>Kilitle</Button>
      <Button icon="guc" kind="danger" onClick={() => void off()}>Kapat</Button>
    </div>
  )
  return (
    <Page
      under={under}
      title="Bütün tahtalar" note={<span role="status">{text}</span>}
      actions={(
        <>
          {chosen.length < online.length && <Button onClick={() => setMarked(new Set(online.map((b) => b.id)))}>Tümünü seç</Button>}
          {chosen.length > 0 && <Button onClick={() => setMarked(new Set())}>Seçimi kaldır</Button>}
          <Button icon="guncelleme" disabled={busy} onClick={() => { forgetResults(); looking.go(); own.again() }}>Yenile</Button>
        </>
      )}
    >
      {held && chosen.length > 0 && (
        <div className="y-fleet__drop"><div className="y-drop"><Icon name="gonder" size={34} /><strong>Seçilen {chosen.length} tahtaya göndermek için bırakın</strong></div></div>
      )}
      <div className="y-fleet">
        {all.map((b) => <One key={b.board.id} {...b} busy={kept.busy} asking={b.mine && own.asking} result={kept.results[b.board.id]} seenJob={() => void attempt(jobSeen(b.board.id, now))} marked={marked.has(b.board.id)} mark={online.includes(b.board) ? () => mark(b.board.id) : undefined} />)}
      </div>
      {asking && (asking.what === 'message' || asking.what === 'page') && (
        <ShowDialog
          first={{ what: asking.what, text: '' }} close={() => setAsking(null)}
          to={{ count: asking.on.length, send: (what, given) => void run({ what, with: given, done: what === 'show.message' ? 'Mesaj gösterildi.' : 'Sayfa açılıyor.' }, asking.on) }}
        />
      )}
      {asking?.what === 'install' && <InstallDialog boards={asking.on} windows={all.filter((b) => b.look?.status?.os === 'windows').map((b) => b.board.id)} own={now} close={() => setAsking(null)} pick={(offer, aim) => void install(offer, aim)} />}
      {asking?.what === 'scenes' && <ScenesDialog boards={asking.on} own={now} close={() => setAsking(null)} run={(work, on) => void run(work, on)} />}
    </Page>
  )
}

/** The scenes the chosen boards have; one runs only where it exists. */
function ScenesDialog({ boards, own, close, run }: { boards: BoardName[]; own: string; close: () => void; run: (work: Work, on: BoardName[]) => void }) {
  const dialog = useRef<HTMLDialogElement>(null)
  const { asked, had, not, waiting } = useAnswers<Scene[]>(boards, own, 'scene.get')
  useLayoutEffect(() => dialog.current?.showModal(), [])
  const start = (name: string, on: string[]) => {
    dialog.current?.close()
    run({
      what: 'scene.run', with: { name }, done: `“${name}” tamamlandı.`,
      missed: (answer, id) => {
        const scene = had.find((b) => b.id === id)?.got.find((s) => s.name === name)
        return scene ? missed(scene, answer as Ran, {}) : null
      },
    }, asked.filter((b) => on.includes(b.id)))
  }
  const all = scenesOf(had.map(({ id, got }) => ({ id, scenes: got })))
  return (
    <dialog ref={dialog} className="y-dialog y-boards" aria-labelledby="scenes" onClose={close}>
      <h2 id="scenes">{asked.length} tahtada senaryo çalıştır</h2>
      <div className="y-dialog__body y-fleet__scenes">
        {/* Until all have answered nobody knows where a scene is missing. */}
        {waiting ? <p className="y-muted" role="status">Tahtaların senaryoları alınıyor</p> : (
          <>
            {all.map(({ name, on }) => (
              <div key={name}>
                <Button icon="devam" onClick={() => start(name, on)}>{name}</Button>
                {on.length < had.length && <span className="y-muted">{on.length} / {had.length} tahtada</span>}
              </div>
            ))}
            {!all.length && had.length > 0 && <p className="y-muted">{not.length ? 'Yanıt veren tahtalarda' : 'Bu tahtalarda'} kayıtlı senaryo yok.</p>}
            {not.map(({ text }) => <p key={text} className="y-wrong">{text}</p>)}
          </>
        )}
      </div>
      <div className="y-dialog__foot"><Button onClick={() => dialog.current?.close()}>Vazgeç</Button></div>
    </dialog>
  )
}

type OneProps = { board: BoardName; mine: boolean; found: NewBoard | undefined; online: boolean | undefined; look: Look | undefined; wrong: string; seen: number; problems: Problem[]; told: Told | undefined; job: Job | null | undefined; seenJob: () => void; busy: boolean; asking: boolean; result: Result | undefined; marked: boolean; mark: (() => void) | undefined }
function One({ board, mine, found, online, look, wrong, seen, problems, told, job, seenJob, busy, asking, result, marked, mark }: OneProps) {
  const adding = useBoard((s) => s.pc.adding !== '')
  const waking = useBoard((s) => s.pc.waking.includes(board.id))
  const wake = async () => {
    try {
      await ask('pc.boards.wake', { id: board.id }, true, 270_000)
      say(`“${board.name}” açıldı.`)
    } catch (e) {
      say(`“${board.name}” açılamadı. ${why(e)}`, 'failed')
    }
  }
  const tone = online === undefined ? null : !online ? ['is-out', 'Çevrimdışı'] : wrong ? ['is-amber', 'Çevrimiçi'] : ['is-green', 'Çevrimiçi']
  return (
    <Panel title={board.name} body="gumus" side={(
      <span className="y-fleet__side">
        {tone && <span className={`y-tag ${tone[0]}`}>{tone[1]}</span>}
        {mark && <label title="Seç"><input type="checkbox" checked={marked} aria-label={`${board.name} tahtasını seç`} onChange={mark} /></label>}
      </span>
    )}>
      <div className="y-fleet__body">
        {result && <Ended result={result} />}
        {job && (online !== false || isOver(job)) && <Installation job={job} seen={seenJob} />}
        {told?.text && <Ended result={{ state: 'unknown', text: told.text }} />}
        {mine && <p className="y-fleet__own">Bu pencerenin tahtası</p>}
        {online === false && <Off found={found} waking={waking} />}
        {online !== false && wrong && <p className="y-fleet__line is-amber"><Icon name="uyari" size={16} />{wrong}</p>}
        {online !== false && look && <Facts look={look} version={found?.version} asking={asking} />}
        {online !== false && problems.length > 0 && <Problems all={problems} />}
        {online !== false && look && !wrong && !problems.length && (
          <p className={`y-fleet__line ${whole(look) ? 'is-green' : ''}`}><Icon name={whole(look) ? 'onay' : 'bilgi'} size={16} />{whole(look) ? 'Sorun yok' : 'Sağlık bilgilerinin bir bölümü alınamadı.'}</p>
        )}
        {online !== false && !look && !wrong && <p className="y-muted">{busy || mine ? 'Tahtadan alınıyor' : 'Durumu bilinmiyor.'}</p>}
        {online !== false && look && seen > 0 && <p className="y-fleet__when">Bilgilerin saati: {at(seen)}</p>}
      </div>
      {(!mine || (board.wakes && online === false)) && (
        <div className="y-fleet__keys">
          {board.wakes && (online === false || waking) && <Button icon="guc" disabled={waking} onClick={() => void wake()}>{waking ? 'Açılıyor' : 'Tahtayı aç'}</Button>}
          {!mine && <Button icon="tahta" disabled={adding} onClick={() => tell('boards.open', { id: board.id })}>Bu tahtaya geç</Button>}
        </div>
      )}
    </Panel>
  )
}

/** The installation on the board, and the key that puts its end away. */
function Installation({ job, seen }: { job: Job; seen: () => void }) {
  const { tone, text } = jobText(job, useBoard((s) => s.names))
  return <div className="y-fleet__job"><Ended result={{ state: tone, text }} />{tone !== 'busy' && <Button onClick={seen}>Tamam</Button>}</div>
}

function Off({ found, waking }: { found: NewBoard | undefined; waking: boolean }) {
  return (
    <>
      <p>{waking ? 'Açılma isteği gönderildi. Tahtanın bağlanması birkaç dakika sürebilir.' : 'Kapalı ya da internete bağlı değil'}</p>
      {found?.seen != null && <p className="y-muted">Son görülme: {at(found.seen * 1000)}</p>}
      {found?.version && <p className="y-muted">Sürüm: {found.version}</p>}
    </>
  )
}

/** A Windows board does not say who is signed in. */
const about: Record<Status['desktop']['state'], string> = { open: 'Açık', locked: 'Ekran kilitli', out: 'Kapalı', unknown: 'Bilinmiyor' }
const whose: Partial<typeof about> = { open: 'oturumu açık', locked: 'ekran kilitli' }
/** `asking`: the updates are still on their way. */
function Facts({ look: { status, updates }, version, asking }: { look: Look; version: string | undefined; asking: boolean }) {
  const desktop = status?.desktop
  const rows: [string, ComponentChildren][] = []
  if (desktop) rows.push(['Oturum', desktop.user && whose[desktop.state] ? `${desktop.user}, ${whose[desktop.state]}` : about[desktop.state]])
  if (status?.heat != null) rows.push(['Sıcaklık', `${status.heat} °C`])
  if (status?.disk) rows.push(['Diskte boş yer', size(status.disk[1])])
  if (has(status?.pages, 'updates')) rows.push(['Güncelleme', updates ? (updates.waiting.length ? `${updates.waiting.length} tane bekliyor` : 'Bekleyen yok') : asking ? 'Bakılıyor' : 'Bilinmiyor'])
  if (version) rows.push(['Sürüm', version])
  return <dl className="y-facts y-facts--first">{rows.map(([name, value]) => <div key={name}><dt>{name}</dt><dd>{value}</dd></div>)}</dl>
}

const MOST = 3
function Problems({ all }: { all: Problem[] }) {
  return (
    <ul className="y-fleet__wrong" aria-label="Uyarılar">
      {all.slice(0, MOST).map((p) => <li key={p.title + p.text} title={p.text} className={`y-fleet__line ${p.bad ? 'is-red' : 'is-amber'}`}><Icon name="uyari" size={16} />{p.title}</li>)}
      {all.length > MOST && <li className="y-muted">ve {all.length - MOST} uyarı daha</li>}
    </ul>
  )
}
