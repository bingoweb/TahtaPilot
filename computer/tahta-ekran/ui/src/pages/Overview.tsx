// The control room: what the board shows, how it is, and what is done most.
import type { TargetedMouseEvent } from 'preact'
import { useState } from 'preact/hooks'
import { Icon } from '@tahtapilot/assets/preact'
import type { IconName } from '@tahtapilot/assets'
import { ask, tell } from '../bridge.ts'
import type { Problem } from '../health.ts'
import { useHere } from '../pages.ts'
import { Button, LivePicture, Meter, Page, Panel, State, Switch, Waiting } from '../parts.tsx'
import { lock, shot, unlock } from '../power.ts'
import { attempt, confirm, useAsk, useBoard, useConnected, type Sample } from '../state.ts'
import { coming } from '../tasks.ts'
import { percent, since, size } from '../text.ts'
import type { BoardSettings, OpenWindow, Status } from '../types.ts'
import { Recent } from './Events.tsx'
import { SceneButtons } from './Scenes.tsx'
import { Level } from './Settings.tsx'

export function Overview() {
  const problems = useBoard((s) => s.problems)
  const status = useBoard((s) => s.status)
  return (
    <Page title="Genel bakış" note={status?.up != null ? `Tahta ${since(status.up)} açık.` : 'Tahtanın durumu'}>
      {!!problems?.length && <Alerts all={problems} />}
      <div className="y-overview">
        <div className="y-stack">
          <Picture desktop={status?.desktop.state} />
          <div className="y-overview__below">
            <SceneButtons />
            <Windows desktop={status?.desktop} />
          </div>
        </div>
        <div className="y-stack">
          {status ? <Health status={status} problems={problems} /> : <Panel title="Sistem"><Waiting error="" again={() => tell('retry')} /></Panel>}
          <Quick />
          <Next />
          <Recent />
        </div>
      </div>
    </Page>
  )
}

/** What wants to be looked at, before everything else. */
function Alerts({ all }: { all: Problem[] }) {
  const { go } = useHere()
  const [first] = all
  if (!first) return null
  return (
    <button type="button" className={`y-alert ${first.bad ? 'is-red' : 'is-amber'}`} onClick={() => go('health')}>
      <Icon name="uyari" size={20} />
      <span><strong>{first.title}</strong> {first.text}</span>
      <b>{all.length > 1 ? `${all.length} uyarının hepsi` : 'Ayrıntı'}</b>
    </button>
  )
}

function Picture({ desktop }: { desktop: Status['desktop']['state'] | undefined }) {
  const { go, show } = useHere()
  const live = useBoard((s) => s.pc.link === 'live')
  const connected = useConnected()
  const open = desktop === 'open'
  const acts: [string, IconName, () => void, boolean?][] = [
    ['Dosya gönder', 'gonder', () => tell('upload', { folders: false }), !connected],
    ['Mesaj göster', 'mesaj', () => show({ what: 'message', text: '' }), !open],
    ['Web sayfası aç', 'dunya', () => show({ what: 'page', text: '' }), !open],
    ['Görüntü al', 'kamera', () => void shot(), !live],
    desktop === 'locked' ? ['Kilidi aç', 'kilit', unlock] : ['Ekranı kilitle', 'kilit', lock, !open],
  ]
  return (
    <Panel title="Tahtanın ekranı" side={<span className={`y-tag ${live ? 'is-green' : connected ? 'is-amber' : 'is-red'}`}>{live ? 'Canlı' : connected ? 'Bekleniyor' : 'Bağlı değil'}</span>}>
      <button type="button" className="y-picture" onClick={() => go('screen')} aria-label="Canlı ekranı aç">
        <LivePicture marked />
        <span className="y-picture__go"><Icon name="tam-ekran" size={18} />Canlı ekranı aç</span>
      </button>
      <div className="y-acts-row">
        {acts.map(([label, icon, act, off = false]) => (
          <button key={label} type="button" disabled={off} onClick={act}><Icon name={icon} size={22} />{label}</button>
        ))}
      </div>
    </Panel>
  )
}

function Health({ status, problems }: { status: Status; problems: Problem[] | undefined }) {
  const { go } = useHere()
  const load = useBoard((s) => s.load)
  const speed = useBoard((s) => s.speed)
  const [whole, free] = status.memory
  const now = load.at(-1)?.load
  const hot = status.heat != null && status.heat >= 80
  const tone = !problems?.length ? 'is-green' : problems[0]?.bad ? 'is-red' : 'is-amber'
  return (
    <Panel title="Sistem" className="y-health" side={problems && <button type="button" className={`y-tag y-tag--go ${tone}`} onClick={() => go('health')}>{problems.length ? `${problems.length} uyarı` : 'Sorun yok'}</button>}>
      <div className="y-health__load">
        <div><span>İşlemci</span><strong className={now === undefined ? 'is-words' : ''}>{now === undefined ? 'Ölçülüyor' : percent(now)}</strong></div>
        <Load samples={load} />
      </div>
      <Meter label="Bellek" part={whole ? 1 - free / whole : 0} value={`${size(whole - free)} / ${size(whole)}`} warn="Bellek dolmak üzere. Kullanılmayan pencereleri kapatın." />
      {status.disk && <Meter label="Disk" part={1 - status.disk[1] / status.disk[0]} value={`${size(status.disk[1])} boş`} warn="Diskte az yer kaldı. Gece temizliği yer açabilir." />}
      <dl className="y-facts">
        <div className={hot ? 'is-hot' : ''}><dt>Sıcaklık</dt><dd>{status.heat == null ? 'Ölçülemiyor' : `${status.heat} °C`}{hot && ', yüksek'}</dd></div>
        <div><dt>Ağ, gelen / giden</dt><dd>{speed ? `${size(speed[0])}/sn, ${size(speed[1])}/sn` : 'Ölçülüyor'}</dd></div>
      </dl>
    </Panel>
  )
}

/** The last three minutes, a point every three seconds, from 0 to 100 percent. */
const [W, H] = [360, 64]
function Load({ samples }: { samples: Sample[] }) {
  const [over, setOver] = useState<number | null>(null)
  const x = (i: number) => W - (samples.length - 1 - i) * (W / 59)
  const line = samples.map((s, i) => `${i ? 'L' : 'M'}${x(i)} ${H - s.load * H}`).join('')
  const move = (e: TargetedMouseEvent<SVGSVGElement>) => {
    const box = e.currentTarget.getBoundingClientRect()
    const i = samples.length - 1 - Math.round((1 - (e.clientX - box.left) / box.width) * 59)
    setOver(i >= 0 && i < samples.length ? i : null)
  }
  const at = over === null ? undefined : samples[over]
  const newest = samples.at(-1)
  return (
    <div className="y-load">
      <svg viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" role="img" aria-label="İşlemcinin son üç dakikadaki yükü" onMouseMove={move} onMouseLeave={() => setOver(null)}>
        <defs><linearGradient id="y-fade" x2="0" y2="1"><stop offset="0" stop-color="#A9CDF0" stop-opacity=".38" /><stop offset="1" stop-color="#A9CDF0" stop-opacity="0" /></linearGradient></defs>
        {newest && <path className="y-load__under" d={`${line}L${W} ${H}L${x(0)} ${H}Z`} />}
        <path d={line} />
        {at && over !== null && <path className="y-load__over" d={`M${x(over)} 0V${H}`} />}
      </svg>
      <small>{at && newest ? `${Math.round((newest.at - at.at) / 1000)} sn önce ${percent(at.load)}` : 'Son 3 dakika'}</small>
    </div>
  )
}

/** What is turned up and down most, without its page. */
function Quick() {
  const { go } = useHere()
  const { data, error, again } = useAsk<BoardSettings>('settings.get')
  const connected = useConnected()
  const speaker = data?.sound?.outputs?.find((d) => d.main)
  const night = data?.screen?.night
  const set = async (what: string, given: object) => {
    await attempt(ask(what, given))
    again()
  }
  return (
    <Panel title="Hızlı ayarlar" side={<button type="button" className="y-link" onClick={() => go('settings')}>Hepsi</button>}>
      {!data ? <Waiting error={error} again={again} text="Ayarlar okunuyor" /> : (
        <div inert={!connected}>
          {speaker && (
            <div className="y-set">
              <span>Ses</span>
              <div>
                <Level label="Ses" value={speaker.level} disabled={speaker.muted} send={(level) => ask('sound.set', { kind: 'output', id: speaker.id, level })} />
                <Button kind="plain" icon={speaker.muted ? 'sessiz' : 'ses'} aria-pressed={speaker.muted} aria-label={speaker.muted ? 'Tahtanın sesini aç' : 'Tahtanın sesini kapat'} title={speaker.muted ? 'Tahtanın sesini aç' : 'Tahtanın sesini kapat'} onClick={() => void set('sound.set', { kind: 'output', id: speaker.id, muted: !speaker.muted })} />
              </div>
            </div>
          )}
          {data.panel && (
            <div className="y-set">
              <span>Parlaklık</span>
              <div><Level label="Parlaklık" value={data.panel.brightness} min={5} send={(level) => ask('panel.set', { part: 'brightness', level })} /></div>
            </div>
          )}
          {night && (
            <div className="y-set">
              <span>Gece ışığı</span>
              <div><Switch on={night.on} label={night.on ? 'Açık' : 'Kapalı'} onChange={(on) => void set('screen.night', { on, warmth: night.warmth })} /></div>
            </div>
          )}
          {!speaker && !data.panel && !night && <p className="y-note y-note--last">Ses ve ekran ayarları, tahtada oturum açılınca görünür.</p>}
        </div>
      )}
    </Panel>
  )
}

/** What the board will do by itself. */
function Next() {
  const { go } = useHere()
  const tasks = useBoard((s) => s.tasks)
  if (!tasks) return null
  const all = coming(tasks.settings)
  return (
    <Panel title="Sıradaki görevler" side={<button type="button" className="y-link" onClick={() => go('tasks')}>Ayarla</button>}>
      {!all.length ? <p className="y-note y-note--last">Kendiliğinden çalışacak görev yok.</p> : (
        <ul className="y-next">
          {all.map((t) => <li key={t.name}><time>{t.at}</time><strong>{t.name}</strong><span>{t.day}</span></li>)}
        </ul>
      )}
    </Panel>
  )
}

function Windows({ desktop }: { desktop: Status['desktop'] | undefined }) {
  const windows = desktop?.windows
  const kill = async (w: OpenWindow) => {
    const yes = await confirm({ title: 'Zorla kapatılsın mı?', text: `“${w.program || w.title}” hemen kapatılır; kaydedilmemiş çalışma kaybolur. Önce “Kapat”ı deneyin.`, yes: 'Zorla kapat', danger: true })
    if (yes) await attempt(ask('window.kill', { id: w.id }), `“${w.program || w.title}” kapatıldı.`)
  }
  return (
    <Panel title="Tahtada açık pencereler" side={windows && <span className="y-count">{windows.length}</span>}>
      {!desktop ? <Waiting error="" again={() => tell('retry')} />
      : desktop.state !== 'open' ? <State icon="kilit" title={desktop.state === 'locked' ? 'Ekran kilitli' : 'Oturum kapalı'} text="Pencereler, tahtada oturum açıkken görünür." />
      : !windows ? <State icon="yukleniyor" title="Masaüstünün yanıtı bekleniyor" />
      : !windows.length ? <p className="y-note y-note--last">Açık pencere yok.</p>
      : (
        <ul className="y-rows">
          {windows.map((w) => (
            <li key={w.id}>
              <Icon name="pencere" size={20} />
              <span className="y-rows__text"><strong>{w.program || w.title}</strong>{w.program && w.title !== w.program && <small>{w.title}</small>}</span>
              <Button onClick={() => void attempt(ask('window.close', { id: w.id }))}>Kapat</Button>
              <Button kind="danger" onClick={() => void kill(w)}>Zorla kapat</Button>
            </li>
          ))}
        </ul>
      )}
    </Panel>
  )
}
