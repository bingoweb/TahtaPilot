// How the board is, at a glance, and what is done most.
import type { TargetedMouseEvent } from 'preact'
import { useState } from 'preact/hooks'
import { Icon } from '@tahtapilot/assets/preact'
import { ask, tell } from '../bridge.ts'
import { Button, LivePicture, Meter, Page, Panel, State, Waiting } from '../parts.tsx'
import { problems } from '../health.ts'
import { lock, unlock } from '../power.ts'
import { attempt, confirm, useAsk, useBoard, type Sample } from '../state.ts'
import { percent, since, size } from '../text.ts'
import type { Disk, Health as Facts, OpenWindow, Status } from '../types.ts'
import type { PageName } from '../App.tsx'

export function Overview({ go }: { go: (page: PageName) => void }) {
  const status = useBoard((s) => s.status)
  const locked = status?.desktop.state === 'locked'
  const open = status?.desktop.state === 'open'
  return (
    <Page
      title="Genel bakış"
      note={status?.up != null ? `Tahta ${since(status.up)} açık.` : 'Tahtanın durumu'}
      actions={
        <>
          <Button icon="gonder" onClick={() => tell('upload', { folders: false })}>Dosya gönder</Button>
          {locked
            ? <Button icon="kilit" onClick={unlock}>Kilidi aç</Button>
            : <Button icon="kilit" disabled={!open} onClick={lock}>Ekranı kilitle</Button>}
          <Button kind="main" icon="tahta" onClick={() => go('screen')}>Canlı ekranı aç</Button>
        </>
      }
    >
      <div className="y-overview">
        <Picture open={() => go('screen')} />
        {status ? <Health status={status} go={() => go('health')} /> : <Panel title="Sistem"><Waiting error="" again={() => tell('retry')} /></Panel>}
        <Windows desktop={status?.desktop} />
      </div>
    </Page>
  )
}

function Picture({ open }: { open: () => void }) {
  const live = useBoard((s) => s.pc.link === 'live')
  return (
    <Panel title="Tahtanın ekranı" className="y-picture" side={<span className={`y-tag ${live ? 'is-green' : 'is-amber'}`}>{live ? 'Canlı' : 'Bekleniyor'}</span>}>
      <button type="button" className="y-picture__screen" onClick={open} aria-label="Canlı ekranı aç">
        <LivePicture />
      </button>
    </Panel>
  )
}

function Health({ status, go }: { status: Status; go: () => void }) {
  // An older board does not say; then there is no mark.
  const { data } = useAsk<Facts>('health.get', {}, { every: 60_000 })
  const disks = useAsk<Disk[]>('disks.get', {}, { every: 300_000 })
  const all = data && (disks.data ?? disks.error) && problems(data, status, disks.data).filter((p) => !p.past)
  const load = useBoard((s) => s.load)
  const speed = useBoard((s) => s.speed)
  const [whole, free] = status.memory
  const now = load.at(-1)?.load
  const hot = status.heat != null && status.heat >= 80
  return (
    <Panel title="Sistem" className="y-health" side={all && <button type="button" className={`y-tag y-tag--go ${!all.length ? 'is-green' : all[0]?.bad ? 'is-red' : 'is-amber'}`} onClick={go}>{all.length ? `${all.length} uyarı` : 'Sorun yok'}</button>}>
      <div className="y-health__load">
        <div className="y-meter__text"><span>İşlemci</span><strong>{now === undefined ? 'Ölçülüyor' : percent(now)}</strong></div>
        <Load samples={load} />
      </div>
      <Meter label="Bellek" part={whole ? 1 - free / whole : 0} value={`${size(whole - free)} / ${size(whole)}`} warn="Bellek dolmak üzere. Kullanılmayan pencereleri kapatın." />
      {status.disk && <Meter label="Disk" part={1 - status.disk[1] / status.disk[0]} value={`${size(status.disk[1])} boş`} warn="Diskte az yer kaldı. Gece temizliği yer açabilir." />}
      <dl className="y-facts">
        <div className={hot ? 'is-hot' : ''}><dt>Sıcaklık</dt><dd>{status.heat == null ? 'Ölçülemiyor' : `${status.heat} °C`}{hot && ', yüksek'}</dd></div>
        <div><dt>Ağdan alınan</dt><dd>{speed ? `${size(speed[0])}/sn` : 'Ölçülüyor'}</dd></div>
        <div><dt>Ağa gönderilen</dt><dd>{speed ? `${size(speed[1])}/sn` : 'Ölçülüyor'}</dd></div>
      </dl>
    </Panel>
  )
}

const [W, H] = [300, 56]
function Load({ samples }: { samples: Sample[] }) {
  const [over, setOver] = useState<number | null>(null)
  const x = (i: number) => W - (samples.length - 1 - i) * (W / 59)
  const y = (load: number) => H - 1 - load * (H - 3)
  const line = samples.map((s, i) => `${i ? 'L' : 'M'}${x(i).toFixed(1)} ${y(s.load).toFixed(1)}`).join('')
  const move = (e: TargetedMouseEvent<SVGSVGElement>) => {
    const box = e.currentTarget.getBoundingClientRect()
    const i = Math.round(samples.length - 1 - (1 - (e.clientX - box.left) / box.width) * 59)
    setOver(i >= 0 && i < samples.length ? i : null)
  }
  const at = over === null ? undefined : samples[over]
  const newest = samples.at(-1)
  return (
    <div className="y-load">
      <svg viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" role="img" aria-label="İşlemcinin son üç dakikadaki yükü" onMouseMove={move} onMouseLeave={() => setOver(null)}>
        <path className="y-load__base" d={`M0 ${H - 0.5}H${W}`} />
        {samples.length > 1 && <path className="y-load__area" d={`${line}L${W} ${H}L${x(0).toFixed(1)} ${H}Z`} />}
        <path className="y-load__line" d={line} />
        {over !== null && <path className="y-load__cross" d={`M${x(over)} 0V${H}`} />}
      </svg>
      <small>{at && newest ? `${Math.round((newest.at - at.at) / 1000)} sn önce ${percent(at.load)}` : 'Son 3 dakika'}</small>
    </div>
  )
}

function Windows({ desktop }: { desktop: Status['desktop'] | undefined }) {
  const windows = desktop?.windows
  const kill = async (w: OpenWindow) => {
    const yes = await confirm({ title: 'Zorla kapatılsın mı?', text: `“${w.program || w.title}” hemen kapatılır; kaydedilmemiş çalışma kaybolur. Önce “Kapat”ı deneyin.`, yes: 'Zorla kapat', danger: true })
    if (yes) await attempt(ask('window.kill', { id: w.id }), `“${w.program || w.title}” kapatıldı.`)
  }
  return (
    <Panel title="Tahtada açık pencereler" className="y-windows" side={windows && <span className="y-count">{windows.length}</span>}>
      {!desktop ? <Waiting error="" again={() => tell('retry')} />
      : desktop.state !== 'open' ? <State icon="kilit" title={desktop.state === 'locked' ? 'Ekran kilitli' : 'Oturum kapalı'} text="Pencereler, tahtada oturum açıkken görünür." />
      : !windows ? <State icon="yukleniyor" title="Masaüstünün yanıtı bekleniyor" />
      : !windows.length ? <State icon="pencere" title="Açık pencere yok" />
      : (
        <ul className="y-rows">
          {windows.map((w) => (
            <li key={w.id}>
              <Icon name="pencere" size={20} />
              <span className="y-rows__text"><strong>{w.program || w.title}</strong>{w.program && w.title !== w.program && <small>{w.title}</small>}</span>
              <Button onClick={() => void attempt(ask('window.close', { id: w.id }))}>Kapat</Button>
              <Button kind="plain" onClick={() => void kill(w)}>Zorla kapat</Button>
            </li>
          ))}
        </ul>
      )}
    </Panel>
  )
}
