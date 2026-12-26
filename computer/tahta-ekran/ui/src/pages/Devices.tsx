// The printers and what is without a cable.
import { useState } from 'preact/hooks'
import { ask } from '../bridge.ts'
import { Button, Page, Panel, State, Switch, Waiting } from '../parts.tsx'
import type { Of } from '../requests.ts'
import { attempt, confirm, useAsk, useCan } from '../state.ts'
import { date, size } from '../text.ts'
import type { Bluetooth, Printer, Printers, Wirelessly } from '../types.ts'

export function Devices() {
  return (
    <Page title="Yazıcı ve Bluetooth" note="Tahtanın kullandığı yazıcılar ve kablosuz aygıtlar">
      <div className="y-narrow">
        <Printing />
        <Radio />
      </div>
    </Page>
  )
}

const STATES = { idle: 'Hazır', printing: 'Yazdırıyor', paused: 'Duraklatıldı', unknown: 'Durumu bilinmiyor' }
const title = (id: string) => id.replaceAll('_', ' ').trim()

function Printing() {
  const { data, error, again } = useAsk<Printers>('printers.get', {}, { every: 5000 })
  const [form, setForm] = useState(false)
  const can = useCan()
  const act = async (what: Of<'printers'>, given: object, done: string) => {
    const fine = (await attempt(ask(`printers.${what}`, given), done)) !== undefined
    again()
    return fine
  }
  return (
    <>
      <Panel title="Yazıcılar" side={can('printers.add') ? <Button icon={form ? 'kapat' : 'yazici'} onClick={() => setForm(!form)}>{form ? 'Kapat' : 'Yazıcı ekle'}</Button> : null}>
        {form && <Add save={async (given) => {
          if (await act('add', given, `“${given.name}” eklendi.`)) setForm(false)
        }} />}
        {!data ? <Waiting error={error} again={again} /> : !data.printers.length ? <State icon="yazici" title="Yazıcı yok" {...(can('printers.add') ? { text: 'Okulun ağındaki yazıcılar kendiliğinden eklenir.' } : {})} /> : (
          <ul className="y-rows">{data.printers.map((p) => <One key={p.id} of={p} act={act} />)}</ul>
        )}
      </Panel>
      {data && data.jobs.length > 0 && (
        <Panel title="Yazdırılmayı bekleyenler">
          <ul className="y-rows">
            {data.jobs.map((j) => (
              <li key={j.id}>
                <span className="y-rows__text"><strong>{data.printers.find((p) => p.id === j.printer)?.name ?? title(j.printer)}</strong><small>{[j.user, size(j.size), date(new Date(j.when))].filter(Boolean).join(', ')}</small></span>
                {can('printers.cancel') && <Button onClick={() => void act('cancel', { id: j.id }, 'Yazdırma iptal edildi.')}>İptal et</Button>}
              </li>
            ))}
          </ul>
        </Panel>
      )}
    </>
  )
}

function One({ of, act }: { of: Printer; act: (what: Of<'printers'>, given: object, done: string) => Promise<boolean> }) {
  const { id } = of
  const can = useCan()
  const name = of.name ?? title(id)
  // CUPS says why it stopped by itself, in its own words.
  const why = of.why && !/^(paused|printing|now printing)/i.test(of.why) ? of.why : ''
  const state = of.state === 'paused' && why ? 'Hata verip durdu' : STATES[of.state]
  return (
    <li className="y-saved">
      <span className="y-rows__text">
        <span className="y-saved__name"><strong>{name}</strong>{of.main && <span className="y-tag is-green">Varsayılan</span>}</span>
        <small>{state}{of.auto ? ', ağdan kendiliğinden eklendi' : `, ${of.at.replace(/^\w+:\/\//, '').replace(/\/.*$/, '')}`}{why && ` (${why})`}</small>
      </span>
      <span className="y-saved__keys y-acts">
        {!of.main && can('printers.main') && <Button onClick={() => void act('main', { id }, `Varsayılan yazıcı “${name}” oldu.`)}>Varsayılan yap</Button>}
        {can('printers.pause') && (<>
        {of.state === 'paused'
          ? <Button icon="devam" onClick={() => void act('resume', { id }, `“${name}” yeniden çalışıyor.`)}>Sürdür</Button>
          : <Button icon="duraklat" onClick={() => void act('pause', { id }, `“${name}” duraklatıldı.`)}>Duraklat</Button>}
        <Button onClick={async () => {
          if (await confirm({ title: 'Deneme sayfası yazdırılsın mı?', text: `“${name}” yazıcısından bir sayfa çıkar.`, yes: 'Yazdır' })) void act('test', { id }, 'Deneme sayfası yazıcıya gönderildi.')
        }}>Deneme sayfası</Button>
        {!of.auto && can('printers.delete') && <Button kind="danger" onClick={async () => {
          if (await confirm({ title: `“${name}” kaldırılsın mı?`, text: 'Bekleyen yazdırmaları da silinir.', yes: 'Kaldır', danger: true })) void act('delete', { id }, `“${name}” kaldırıldı.`)
        }}>Kaldır</Button>}
        </>)}
      </span>
    </li>
  )
}

function Add({ save }: { save: (given: { name: string; address: string }) => Promise<void> }) {
  const [name, setName] = useState('')
  const [address, setAddress] = useState('')
  const [busy, setBusy] = useState(false)
  return (
    <form onSubmit={(e) => {
      e.preventDefault()
      setBusy(true)
      void save({ name: name.trim(), address: address.trim() }).finally(() => setBusy(false))
    }}>
      <div className="y-set"><span>Ad</span><div><input className="y-field y-field--wide" value={name} maxLength={60} placeholder="Öğretmenler odası" aria-label="Yazıcının adı" onInput={(e) => setName(e.currentTarget.value)} /></div></div>
      <div className="y-set">
        <span>Adres</span>
        <div>
          <input className="y-field y-field--wide" value={address} placeholder="192.168.1.50" spellcheck={false} aria-label="Yazıcının adresi" onInput={(e) => setAddress(e.currentTarget.value)} />
          <Button type="submit" kind="main" disabled={busy || !name.trim() || !address.trim()}>{busy ? 'Yazıcıya soruluyor' : 'Ekle'}</Button>
        </div>
        <small>Ağdaki yazıcılar kendiliğinden eklenir. Listede yoksa adresini yazın; adres yazıcının ekranındaki ağ ayarlarında yazar.</small>
      </div>
    </form>
  )
}

const KINDS: [RegExp, string][] = [[/headset|headphone/, 'Kulaklık'], [/^audio/, 'Hoparlör'], [/keyboard/, 'Klavye'], [/mouse/, 'Fare'], [/tablet/, 'Kalem tablet'], [/phone/, 'Telefon'], [/computer/, 'Bilgisayar']]
const kind = (of: Wirelessly) => KINDS.find(([is]) => is.test(of.kind ?? ''))?.[1] ?? 'Aygıt'

function Radio() {
  const { data, error, again } = useAsk<Bluetooth>('bluetooth.get', {}, { every: 10_000 })
  const [near, setNear] = useState<Wirelessly[] | null>(null)
  const [busy, setBusy] = useState('')
  const can = useCan()
  const others = near?.filter((n) => !data?.devices.some((d) => d.id === n.id))
  const act = async (what: Of<'bluetooth'>, given: object, done: string, wait: string = what) => {
    setBusy(wait)
    const fine = (await attempt(ask(`bluetooth.${what}`, given), done)) !== undefined
    setBusy('')
    again()
    return fine
  }
  const find = async () => {
    setBusy('find')
    const found = await attempt(ask<Wirelessly[]>('bluetooth.find'))
    if (found) setNear(found)
    setBusy('')
  }
  if (!data) return <Panel title="Bluetooth"><Waiting error={error} again={again} /></Panel>
  if (data.stopped) return <Panel title="Bluetooth"><State icon="uyari" title="Bluetooth hizmeti çalışmıyor" text={can('bluetooth.power') ? '“Hizmetler” sayfasından bluetooth.service hizmetini başlatın.' : '“Hizmetler” sayfasından “Bluetooth Destek Hizmeti”ni (bthserv) başlatın.'} /></Panel>
  if (!data.card) return <Panel title="Bluetooth"><State icon="uyari" title="Tahtada Bluetooth yok" /></Panel>
  return (
    <Panel title="Bluetooth" side={!can('bluetooth.power') ? null : (
      <span className="y-acts">
        <Switch on={data.on} label={data.on ? 'Açık' : 'Kapalı'} disabled={busy !== ''} onChange={(on) => {
          setNear(null)
          void act('power', { on }, on ? 'Bluetooth açıldı.' : 'Bluetooth kapandı.')
        }} />
        <Button icon="arama" disabled={!data.on || busy !== ''} onClick={() => void find()}>{busy === 'find' ? 'Aranıyor' : 'Aygıt ara'}</Button>
      </span>
    )}>
      <ul className="y-rows">
        {!data.devices.length && !others && <li><span className="y-rows__text"><strong>Eşleşmiş aygıt yok</strong>{can('bluetooth.pair') && <small>Hoparlörü, kulaklığı, fareyi ya da klavyeyi eşleştirme moduna alıp arayın.</small>}</span></li>}
        {data.devices.map((d) => (
          <li key={d.id}>
            <span className="y-rows__text"><strong>{d.name}</strong><small>{[kind(d), d.connected !== null && (d.connected ? 'bağlı' : 'bağlı değil'), d.battery !== null && `pil %${d.battery}`, d.id].filter(Boolean).join(', ')}</small></span>
            {can('bluetooth.connect') && <span className="y-acts">
              {d.connected
                ? <Button disabled={busy !== ''} onClick={() => void act('disconnect', { id: d.id }, `“${d.name}” bağlantısı kesildi.`)}>Bağlantıyı kes</Button>
                : <Button disabled={busy !== '' || !data.on} onClick={() => void act('connect', { id: d.id }, `“${d.name}” bağlandı.`, d.id)}>{busy === d.id ? 'Bağlanıyor' : 'Bağlan'}</Button>}
              <Button kind="danger" disabled={busy !== ''} onClick={async () => {
                if (await confirm({ title: `“${d.name}” unutulsun mu?`, text: 'Yeniden kullanmak için eşleştirmek gerekir.', yes: 'Unut', danger: true })) void act('forget', { id: d.id }, `“${d.name}” unutuldu.`)
              }}>Unut</Button>
            </span>}
          </li>
        ))}
        {others?.map((d) => (
          <li key={d.id}>
            <span className="y-rows__text"><strong>{d.name}</strong><small>{kind(d)}, {d.id}</small></span>
            <Button kind="main" disabled={busy !== ''} onClick={() => void act('pair', { id: d.id }, `“${d.name}” eşleşti ve bağlandı.`, d.id)}>{busy === d.id ? 'Eşleşiyor' : 'Eşleştir'}</Button>
          </li>
        ))}
        {near?.length === 0 && <li><span className="y-rows__text"><strong>Yakında yeni aygıt bulunamadı</strong><small>Aygıtın eşleştirme modunda ve tahtaya yakın olduğundan emin olup yeniden arayın.</small></span></li>}
      </ul>
    </Panel>
  )
}
