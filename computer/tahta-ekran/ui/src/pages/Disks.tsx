// The board's disks and sticks, and what takes the room on them.
import { useState } from 'preact/hooks'
import { Icon } from '@tahtapilot/assets/preact'
import { ask } from '../bridge.ts'
import { Button, Meter, Page, Panel, Waiting } from '../parts.tsx'
import type { RequestName } from '../requests.ts'
import { filled } from '../health.ts'
import { attempt, confirm, say, useAsk, useCan } from '../state.ts'
import { size } from '../text.ts'
import type { Disk, Part, Usage } from '../types.ts'

const KINDS: Record<string, string> = { exfat: 'exFAT (önerilen)', vfat: 'FAT32', ntfs: 'NTFS' }
const PLACES: Record<string, string> = { '/': 'Sistem ve dosyalar', '/boot/efi': 'Açılış', '/home': 'Kullanıcı dosyaları' }

export function Disks() {
  const { data, error, again } = useAsk<Disk[]>('disks.get', {}, { every: 15_000 })
  const [open, setOpen] = useState('/')
  const can = useCan()
  return (
    <Page title="Depolama" note="Diskler, USB bellekler ve yer kaplayanlar" actions={<Button icon="guncelleme" onClick={again}>Yenile</Button>}>
      {!data ? <Waiting error={error} again={again} /> : (
        <div className="y-two">
          <div className="y-stack">
            {data.map((d) => <Of key={d.path} disk={d} again={again} look={setOpen} />)}
            {!data.some((d) => d.loose) && <p className="y-note y-note--first">Tahtaya takılan USB bellekler burada görünür.</p>}
          </div>
          {can('disks.usage') && <Room at={open} go={setOpen} />}
        </div>
      )}
    </Page>
  )
}

function Of({ disk, again, look }: { disk: Disk; again: () => void; look: (path: string) => void }) {
  const { health } = disk
  const bad = health && !health.well
  return (
    <Panel
      title={disk.loose ? 'USB bellek' : disk.usb ? 'USB disk' : 'Tahtanın diski'}
      side={health && <span className={`y-tag ${bad ? 'is-red' : 'is-green'}`}>{bad ? <><Icon name="uyari" size={16} />Arıza bildiriyor</> : 'Sağlıklı'}</span>}
    >
      <div className="y-card">
        <p className="y-muted">{[disk.name, size(disk.size)].filter(Boolean).join(', ')}</p>
        {bad && <p className="y-meter__warn"><Icon name="uyari" size={16} />Önemli dosyaları yedekleyin, diski değiştirtin.</p>}
        {disk.parts.map((p) => <Piece key={p.path} disk={disk} part={p} again={again} look={look} />)}
        {health && (
          <dl className="y-facts">
            {health.heat !== null && <div className={health.heat >= 70 ? 'is-hot' : ''}><dt>Sıcaklık</dt><dd>{health.heat} °C</dd></div>}
            {health.hours !== null && <div><dt>Çalıştığı süre</dt><dd>{health.hours.toLocaleString('tr-TR')} saat</dd></div>}
            {health.worn !== null && <div><dt>Yıpranma</dt><dd>%{health.worn}</dd></div>}
          </dl>
        )}
      </div>
    </Panel>
  )
}

function Piece({ disk, part, again, look }: { disk: Disk; part: Part; again: () => void; look: (path: string) => void }) {
  const [form, setForm] = useState(false)
  const [busy, setBusy] = useState(false)
  const can = useCan()
  const name = part.name ?? (part.at ? PLACES[part.at] : undefined) ?? (part.kind ? 'Adsız bölüm' : 'Biçimlendirilmemiş')
  const given = { path: part.path, uuid: part.uuid, serial: disk.serial }
  const act = async (what: RequestName, more: object, wait: string, done: string) => {
    setBusy(true)
    say(wait, 'busy')
    await attempt(ask(what, { ...given, ...more }), done)
    setBusy(false)
    again()
  }
  return (
    <div className="y-piece">
      {part.room && part.used !== null
        ? <Meter label={name} part={filled(part.used, part.free, part.room)} value={`${size(part.used)} / ${size(part.room)}`} warn="Yer azalıyor." />
        : <div className="y-meter__text"><span>{name}</span><strong>{size(part.size)}, kullanılmıyor</strong></div>}
      {(part.at !== null || disk.loose) && (
        <div className="y-acts">
          {part.at && part.at !== '/boot/efi' && can('disks.usage') && <Button kind="plain" icon="arama" onClick={() => look(part.at ?? '/')}>Yer kaplayanlar</Button>}
          {disk.loose && can('disks.eject') && (
            <>
              {part.at
                ? <Button disabled={busy} onClick={() => void act('disks.eject', {}, 'Bellek çıkarılıyor.', 'Bellek artık güvenle çıkarılabilir.')}>Güvenle çıkar</Button>
                : part.kind && <Button disabled={busy} onClick={() => void act('disks.mount', {}, 'Bellek açılıyor.', 'Bellek açıldı.')}>Aç</Button>}
              <Button kind="danger" disabled={busy || disk.fixed} onClick={() => setForm(!form)}>Biçimlendir</Button>
            </>
          )}
        </div>
      )}
      {form && <Format name={part.name ?? 'BELLEK'} busy={busy} close={() => setForm(false)} start={async (label, kind) => {
        const yes = await confirm({
          title: `“${name}” biçimlendirilsin mi?`,
          text: `${[disk.name, size(part.size)].filter(Boolean).join(', ')}. İçindeki bütün dosyalar kalıcı olarak silinir, geri getirilemez.`,
          yes: 'Hepsini sil ve biçimlendir', danger: true,
        })
        if (!yes) return
        await act('disks.format', { name: label, kind }, 'Bellek biçimlendiriliyor. Çıkarmayın.', 'Bellek biçimlendirildi.')
        setForm(false)
      }} />}
    </div>
  )
}

function Format({ name, busy, close, start }: { name: string; busy: boolean; close: () => void; start: (label: string, kind: string) => Promise<void> }) {
  const [label, setLabel] = useState(name)
  const [kind, setKind] = useState('exfat')
  return (
    <form className="y-join" onSubmit={(e) => {
      e.preventDefault()
      void start(label.trim(), kind)
    }}>
      <input className="y-field" value={label} maxLength={11} aria-label="Belleğin yeni adı" spellcheck={false} onInput={(e) => setLabel(e.currentTarget.value)} />
      <select className="y-field" value={kind} aria-label="Biçim" onChange={(e) => setKind(e.currentTarget.value)}>
        {Object.entries(KINDS).map(([id, text]) => <option key={id} value={id}>{text}</option>)}
      </select>
      <Button type="submit" kind="danger" disabled={busy || !label.trim()}>Biçimlendir</Button>
      <Button onClick={close}>Vazgeç</Button>
    </form>
  )
}

function Room({ at, go }: { at: string; go: (path: string) => void }) {
  const { data, error, again } = useAsk<Usage>('disks.usage', { path: at })
  const steps = at.split('/').filter(Boolean)
  return (
    <Panel title="Yer kaplayanlar" side={data && <span className="y-muted">{size(data.total)}</span>}>
      <ol className="y-crumbs y-crumbs--panel">
        <li><button type="button" aria-current={steps.length ? undefined : 'page'} onClick={() => go('/')}>Tahta</button></li>
        {steps.map((step, i) => {
          const path = `/${steps.slice(0, i + 1).join('/')}`
          return <li key={path}><button type="button" aria-current={i === steps.length - 1 ? 'page' : undefined} onClick={() => go(path)}>{step}</button></li>
        })}
      </ol>
      {!data ? <Waiting error={error} again={again} text="Klasörler ölçülüyor" /> : (
        <ul className="y-room">
          {data.rows.map((r) => {
            const name = r.path.slice(r.path.lastIndexOf('/') + 1)
            const part = data.total ? r.size / data.total : 0
            return (
              <li key={r.path}>
                <button type="button" disabled={!r.folder} onClick={() => go(r.path)}>
                  <Icon name={r.folder ? 'klasor' : 'dosya'} size={18} />
                  <span>{name}</span>
                  <strong>{size(r.size)}</strong>
                  <i aria-hidden style={{ width: `${part * 100}%` }} />
                </button>
              </li>
            )
          })}
        </ul>
      )}
    </Panel>
  )
}
