// The board's network. What may cut the way to the board goes back by itself
// unless it is kept from here, so from a board that can still be reached.
import { useEffect, useState } from 'preact/hooks'
import { Icon } from '@tahtapilot/assets/preact'
import { ask, Refused } from '../bridge.ts'
import { Readout, Button, Page, Panel, State, Switch, Tabs, Waiting } from '../parts.tsx'
import type { RequestName } from '../requests.ts'
import { attempt, confirm, say, useAsk, useCan } from '../state.ts'
import { size, why } from '../text.ts'
import type { Card, Checked, Network as Net, Saved, Wireless } from '../types.ts'

const STATES: Record<string, [string, string]> = {
  connected: ['Bağlı', 'is-green'], connecting: ['Bağlanıyor', 'is-amber'], disconnected: ['Bağlı değil', ''], unavailable: ['Kablo takılı değil', ''],
}
const TRIAL = 'Tahtayla bağlantı kısa süre kesilebilir. 90 saniye içinde onaylamazsanız tahta önceki ayara kendiliğinden döner.'

const UNKNOWN = 'Bağlantı kesildiği için ayarın kalıp kalmadığı öğrenilemedi. Aşağıdaki adresleri denetleyin.'
const BACK = 'Yeni ayar onaylanmadığı ya da tahta onunla bağlanamadığı için önceki ağ ayarına dönüldü.'
/** Answered from here, so that its end is no surprise. */
let answered: 'no' | 'yes' | 'lost' = 'no'
let following = false

/** Tells how a trial goes until it is over, also when the page is left. */
async function follow(): Promise<void> {
  if (following) return
  following = true
  let told = false
  // Longer than any trial; the board may be away for most of it.
  for (let i = 0; i < 40; i++) {
    const now = await ask<Net>('net.get', {}, false).catch(() => null)
    if (now && !now.trial) {
      if (answered !== 'yes') say(answered === 'no' ? BACK : UNKNOWN, 'failed')
      following = false
      return
    }
    if (now?.trial?.ready && !told) {
      told = true
      say('Tahta yeni ayarla bağlı. Kalması için onaylayın.')
    }
    await new Promise((resolve) => setTimeout(resolve, 4000))
  }
  following = false
  say('Tahtaya ulaşılamıyor. Tahtanın açık ve ağa bağlı olduğunu denetleyin.', 'failed')
}

export function Network() {
  const { data, error, again } = useAsk<Net>('net.get', {}, { every: 5000 })
  const [busy, setBusy] = useState(false)
  const [ending, setEnding] = useState(false)
  const [edited, setEdited] = useState('')
  const can = useCan()

  const change = async (what: RequestName, given: object, title: string): Promise<boolean> => {
    if (!(await confirm({ title, text: TRIAL, yes: 'Dene' }))) return false
    setBusy(true)
    answered = 'no'
    say('Yeni ağ ayarı deneniyor.', 'busy')
    let done = true
    try {
      const tried = await ask<{ seconds: number } | null>(what, given)
      if (tried) void follow()
      else say('Ayar kaydedildi.')
    } catch (refused) {
      // The way itself changed; the board asks again when it is back.
      if (refused instanceof Refused && refused.code === 'kesildi') {
        say('Tahtaya yeni ayarla yeniden bağlanılıyor. Bağlanamazsa tahta önceki ayara döner.', 'busy')
        void follow()
      } else {
        say(why(refused), 'failed')
        done = false
      }
    }
    setBusy(false)
    again()
    return done
  }
  const end = async (keep: boolean) => {
    setEnding(true)
    answered = 'yes'
    if (keep) say('Tahtanın yeni ayarla sunucusuna ulaştığı denetleniyor.', 'busy')
    try {
      await ask(keep ? 'net.keep' : 'net.back')
      say(keep ? 'Yeni ağ ayarı kaydedildi.' : 'Önceki ağ ayarına dönüldü.')
    } catch (refused) {
      say(why(refused), 'failed')
      const code = refused instanceof Refused ? refused.code : ''
      if (code === 'kesildi') {
        // The board goes on with it.
        answered = 'lost'
        void follow()
      } else if (code === 'ag-ulasmaz' || code === 'ag-suruyor') answered = 'no'
    }
    setEnding(false)
    again()
  }
  const simple = async (what: RequestName, given: object, done: string) => {
    await attempt(ask(what, given), done)
    again()
  }

  if (!data) return <Page title="Bağlantılar"><Waiting error={error} again={again} /></Page>
  const own = data.saved.find((s) => s.uuid === edited)
  const stopped = busy || data.trial !== null
  return (
    <Page title="Bağlantılar" note="Tahtanın kablolu ve kablosuz bağlantıları" actions={<Button icon="guncelleme" onClick={again}>Yenile</Button>}>
      {data.trial !== null && <Kept seconds={data.trial.left} ready={data.trial.ready && !ending} end={(keep) => void end(keep)} />}
      <div className="y-two">
        <div className="y-stack">
          {can('net.check') && <Check />}
          {data.devices.map((d) => <Device key={d.device} of={d} edit={stopped || !d.uuid || !can('net.set') ? undefined : () => setEdited(d.uuid ?? '')} cut={stopped || d.kind !== 'wifi' || d.state !== 'connected' || !can('net.down') ? undefined : () => void change('net.down', { device: d.device }, 'Kablosuz bağlantı kesilsin mi?')} />)}
        </div>
        <div className="y-stack">
          {own && <Address key={own.uuid} of={own} close={() => setEdited('')} save={async (given) => {
            const title = `“${own.name}” bağlantısının ${own.active ? 'yeni ayarı denensin' : 'ayarı değişsin'} mi?`
            const done = own.active ? await change('net.set', given, title) : (await attempt(ask('net.set', given), 'Ayar kaydedildi.')) !== undefined
            if (done) setEdited('')
            again()
          }} />}
          <Around wifi={data.wifi} busy={stopped} turn={(on) => void simple('net.wifi', { on }, on ? 'Kablosuz ağ açıldı.' : 'Kablosuz ağ kapatıldı.')} join={(given) => change('net.join', given, `“${given.name}” ağına bağlanılsın mı?`)} />
          <Panel title="Kayıtlı bağlantılar">
            <ul className="y-rows">
              {data.saved.map((s) => (
                <li key={s.uuid} className="y-saved">
                  <span className="y-rows__text"><span className="y-saved__name"><strong>{s.name}</strong>{s.active && <span className="y-tag is-green">Kullanılıyor</span>}</span><small>{s.kind === 'wifi' ? 'Kablosuz' : 'Kablolu'}, {s.method === 'manual' ? `sabit adres ${s.address}` : 'adresi kendiliğinden alır'}</small></span>
                  <div className="y-saved__keys">
                    {!s.active && can('net.up') && (
                    <div className="y-acts">
                      <Button disabled={stopped} onClick={() => void change('net.up', { uuid: s.uuid }, `“${s.name}” bağlantısı kullanılsın mı?`)}>Bağlan</Button>
                      <Button kind="plain" disabled={stopped} onClick={() => setEdited(s.uuid)}>Ayarla</Button>
                      <Button kind="danger" disabled={stopped} onClick={async () => {
                        const yes = await confirm({ title: `“${s.name}” unutulsun mu?`, text: 'Kayıtlı parolası ve ayarları tahtadan silinir.', yes: 'Unut', danger: true })
                        if (yes) void simple('net.forget', { uuid: s.uuid }, `“${s.name}” unutuldu.`)
                      }}>Unut</Button>
                    </div>
                    )}
                    {can('net.auto') && <Switch on={s.auto} label="Kendiliğinden bağlan" disabled={stopped || (s.active && s.auto)} onChange={(on) => void simple('net.auto', { uuid: s.uuid, on }, on ? 'Tahta bu bağlantıyı kendiliğinden kurar.' : 'Tahta bu bağlantıyı kendiliğinden kurmaz.')} />}
                  </div>
                </li>
              ))}
            </ul>
          </Panel>
        </div>
      </div>
    </Page>
  )
}

function Kept({ seconds, ready, end }: { seconds: number; ready: boolean; end: (keep: boolean) => void }) {
  const [left, setLeft] = useState(seconds)
  useEffect(() => setLeft(seconds), [seconds])
  useEffect(() => {
    const timer = setTimeout(() => setLeft(Math.max(0, left - 1)), 1000)
    return () => clearTimeout(timer)
  }, [left])
  return (
    <div className="y-trial" role="alert">
      <Icon name="uyari" size={20} />
      <p><strong>Yeni ağ ayarı deneniyor.</strong> Onaylamazsanız <b className="y-left">{left}</b> saniye sonra önceki ayara dönülür.</p>
      <Button disabled={!ready} onClick={() => end(false)}>Öncekine dön</Button>
      <Button kind="main" icon="onay" disabled={!ready} onClick={() => end(true)}>Bu ayar kalsın</Button>
    </div>
  )
}

function Device({ of, edit, cut }: { of: Card; edit?: () => void; cut?: () => void }) {
  const [state, look] = (of.kind === 'wifi' && of.state === 'unavailable' ? ['Kapalı', ''] : STATES[of.state]) ?? [of.state, '']
  const facts: [string, string][] = [
    ['Adres', of.address.join(', ')], ['Ağ geçidi', of.gateway ?? ''], ['DNS', of.dns.join(', ')], ['Donanım adresi', of.hardware ?? ''], ['Aygıt', of.device],
  ]
  return (
    <Panel title={of.kind === 'wifi' ? 'Kablosuz' : 'Kablolu'} side={<span className={`y-tag ${look}`}>{state}</span>}>
      <div className="y-card">
        <p className="y-muted">{of.name}</p>
        <dl className="y-facts">
          {facts.filter(([, value]) => value).map(([label, value]) => <div key={label}><dt>{label}</dt><dd>{value}</dd></div>)}
        </dl>
        {(edit ?? cut) && (
          <div className="y-acts">
            {edit && <Button icon="duzenle" onClick={edit}>Adresi ayarla</Button>}
            {cut && <Button onClick={cut}>Bağlantıyı kes</Button>}
          </div>
        )}
      </div>
    </Panel>
  )
}

function Address({ of, close, save }: { of: Saved; close: () => void; save: (given: object) => Promise<void> }) {
  const [method, setMethod] = useState(of.method === 'manual' ? 'manual' : 'auto')
  const [address, setAddress] = useState(of.address)
  const [gateway, setGateway] = useState(of.gateway)
  const [dns, setDns] = useState(of.dns.join(', '))
  const field = (label: string, value: string, set: (value: string) => void, hint: string) => (
    <div className="y-set">
      <span>{label}</span>
      <div><input className="y-field y-field--wide" value={value} placeholder={hint} aria-label={label} spellcheck={false} onInput={(e) => set(e.currentTarget.value)} /></div>
    </div>
  )
  return (
    <Panel title={`Adres: ${of.name}`} side={<Button kind="plain" icon="kapat" aria-label="Kapat" onClick={close} />}>
      <form onSubmit={(e) => {
        e.preventDefault()
        void save({ uuid: of.uuid, method, address: address.trim(), gateway: gateway.trim(), dns: dns.split(/[\s,;]+/).filter(Boolean) })
      }}>
        <div className="y-set">
          <span>Adres</span>
          <div><Tabs now={method} choose={setMethod} tabs={[['auto', 'Kendiliğinden'], ['manual', 'Sabit']]} /></div>
        </div>
        {method === 'manual' && field('IP adresi', address, setAddress, '192.168.1.50/24')}
        {method === 'manual' && field('Ağ geçidi', gateway, setGateway, '192.168.1.1')}
        {field('DNS sunucuları', dns, setDns, method === 'auto' ? 'Boşsa ağın verdikleri' : '192.168.1.1, 8.8.8.8')}
        <div className="y-set"><span /><div><Button type="submit" kind="main">{of.active ? 'Dene' : 'Kaydet'}</Button></div></div>
      </form>
    </Panel>
  )
}

/** Each step of the way out, in words. */
function steps({ gateway, names, page, servers, speed }: Checked): [string, string, 'is-green' | 'is-amber' | 'is-red'][] {
  const ms = (n: number | null) => (n === null ? 'ulaşılamıyor' : n < 1 ? '1 ms altında' : `${Math.round(n)} ms`)
  const open = servers.filter((s) => s.ok)
  return [
    ['Yerel ağ', gateway ? (gateway.ms === null ? `${gateway.at} yanıt vermiyor` : `${gateway.at}, ${ms(gateway.ms)}`) : 'Ağ geçidi yok', gateway ? (gateway.ms === null ? 'is-amber' : 'is-green') : 'is-red'],
    ['Adlar (DNS)', names.ok ? `Çözülüyor, ${ms(names.ms)}` : 'Site adları çözülemiyor', names.ok ? 'is-green' : 'is-red'],
    ['İnternet', page.ok ? `Açık, ${ms(page.ms)}` : 'Sayfalar açılmıyor', page.ok ? 'is-green' : 'is-red'],
    // One of them is enough; a school's filter may hold back another.
    ['TahtaPilot sunucusu', open.length ? `Ulaşılıyor${open.length < servers.length ? `, ${servers.length} yoldan ${open.length} tanesi açık` : ''}` : 'Ulaşılamıyor; telefon ve uzaktan kontrol çalışmaz', open.length ? 'is-green' : 'is-red'],
    ['İndirme hızı', speed === null ? 'Ölçülemedi' : `${size(speed)}/sn`, speed === null ? 'is-amber' : 'is-green'],
  ]
}

function Check() {
  const [got, setGot] = useState<Checked>()
  const [busy, setBusy] = useState(false)
  const run = async () => {
    setBusy(true)
    setGot(await attempt(ask<Checked>('net.check')))
    setBusy(false)
  }
  return (
    <Panel title="Bağlantı denetimi" side={<Button icon={busy ? 'yukleniyor' : 'guncelleme'} disabled={busy} onClick={() => void run()}>{busy ? 'Denetleniyor' : got ? 'Yeniden denetle' : 'Denetle'}</Button>}>
      {!got ? <p className="y-note y-note--last">{busy ? 'Ağ, internet ve hız sırayla deneniyor.' : 'İnternet yavaşsa ya da açılmıyorsa sorunun nerede olduğunu gösterir.'}</p> : (
        <ul className="y-steps">
          {steps(got).map(([name, text, look]) => <li key={name} className={look}><i /><span>{name}</span><strong>{text}</strong></li>)}
        </ul>
      )}
    </Panel>
  )
}

type Join = { name: string; password: string; security: string; hidden?: boolean }

function Around({ wifi, busy, turn, join }: { wifi: boolean; busy: boolean; turn: (on: boolean) => void; join: (given: Join) => Promise<boolean> }) {
  const { data, error, again, busy: looking } = useAsk<Wireless[]>('net.scan', {}, { skip: !wifi })
  const [chosen, setChosen] = useState<string | null>(null)
  const [name, setName] = useState('')
  const [password, setPassword] = useState('')
  const can = useCan()
  const choose = (one: string | null) => {
    setChosen(one)
    setPassword('')
  }
  const hidden = chosen === ''
  const send = async (security: string) => {
    const given = { name: hidden ? name : chosen ?? '', password, security, ...(hidden ? { hidden } : {}) }
    if (await join(given)) choose(null)
  }
  const form = (security: string) => (
    <form className="y-join" onSubmit={(e) => {
      e.preventDefault()
      void send(security)
    }}>
      {hidden && <input className="y-field" value={name} placeholder="Ağın adı" aria-label="Ağın adı" onInput={(e) => setName(e.currentTarget.value)} />}
      {(security || hidden) && <input className="y-field" type="password" autocomplete="off" value={password} placeholder="Ağın parolası" aria-label="Ağın parolası" onInput={(e) => setPassword(e.currentTarget.value)} />}
      <Button type="submit" kind="main" disabled={busy || (hidden && !name) || (Boolean(security) && password.length < 8)}>Bağlan</Button>
      <Button onClick={() => choose(null)}>Vazgeç</Button>
    </form>
  )
  return (
    <Panel title="Çevredeki kablosuz ağlar" side={can('net.wifi') ? <Switch on={wifi} label={wifi ? 'Açık' : 'Kapalı'} disabled={busy} onChange={turn} /> : null}>
      {!wifi ? <p className="y-note y-note--last">Kablosuz ağ kapalı.</p>
      : !data ? <Waiting error={error} again={again} text="Ağlar aranıyor" />
      : (
        <>
          {!data.length && <State icon="baglanti" title="Çevrede kablosuz ağ bulunamadı" />}
          <ul className="y-rows">
            {data.map((w) => (
              <li key={w.name} className="y-service">
                <span className="y-rows__text"><strong>{w.name}</strong><small>{w.security ? w.security : 'Parolasız, herkese açık'}</small></span>
                <span className="y-level"><Readout value={w.signal} digits={3} before="%" title="Sinyal gücü" /></span>
                {w.used ? <span className="y-tag is-green">Bağlı</span> : can('net.join') && chosen !== w.name && <Button disabled={busy} onClick={() => choose(w.name)}>Bağlan</Button>}
                {chosen === w.name && form(w.security)}
              </li>
            ))}
            <li className="y-service">
              {can('net.join') && (hidden ? form('') : <Button kind="plain" onClick={() => choose('')}>Adı görünmeyen bir ağ ekle</Button>)}
              <Button kind="plain" icon="guncelleme" disabled={looking} onClick={again}>Yeniden ara</Button>
            </li>
          </ul>
        </>
      )}
    </Panel>
  )
}
