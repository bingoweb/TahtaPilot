// The board's accounts: passwords, rights, new ones and old ones.
import { useState } from 'preact/hooks'
import { ask } from '../bridge.ts'
import { Button, Page, Panel, Switch, Waiting } from '../parts.tsx'
import type { Of } from '../requests.ts'
import { attempt, confirm, useAsk, useBoard, useCan } from '../state.ts'
import { fold } from '../text.ts'
import type { Person } from '../types.ts'

const SHORT = 6
const day = (since: number) => new Date(since * 86_400_000).toLocaleDateString('tr-TR', { dateStyle: 'long', timeZone: 'UTC' })

export function Users() {
  const { data, error, again } = useAsk<Person[]>('users.get')
  const [open, setOpen] = useState('')
  const can = useCan()
  const act = async (what: Of<'users'>, given: object, done: string) => {
    const fine = (await attempt(ask(`users.${what}`, given), done)) !== undefined
    if (fine) setOpen('')
    again()
    return fine
  }
  return (
    <Page title="Kullanıcılar" note="Tahtada oturum açabilen hesaplar" actions={can('users.new') ? <Button icon="kullanici" onClick={() => setOpen(open === '+' ? '' : '+')}>Yeni hesap</Button> : null}>
      {!data ? <Waiting error={error} again={again} /> : (
        <div className="y-narrow">
          {open === '+' && <New close={() => setOpen('')} save={(given, name) => act('new', given, `“${name}” hesabı açıldı.`)} />}
          {data.map((p) => <One key={p.user} of={p} open={open === p.user} toggle={() => setOpen(open === p.user ? '' : p.user)} act={act} again={again} />)}
        </div>
      )}
    </Page>
  )
}

type Act = (what: Of<'users'>, given: object, done: string) => Promise<boolean>

function One({ of, open, toggle, act, again }: { of: Person; open: boolean; toggle: () => void; act: Act; again: () => void }) {
  const { user, name } = of
  const can = useCan()
  const windows = useBoard((s) => s.status?.os === 'windows')
  const admin = async (on: boolean) => {
    const yes = await confirm(on
      ? { title: `“${name}” yönetici olsun mu?`, text: 'Yönetici, kendi parolasıyla tahtada program kurabilir ve her ayarı değiştirebilir. Sonraki girişinde geçerli olur.', yes: 'Yönetici yap' }
      : { title: `“${name}” artık yönetici olmasın mı?`, text: 'Program kuramaz ve tahtanın ayarlarını değiştiremez. Sonraki girişinde geçerli olur.', yes: 'Yetkiyi kaldır', danger: true })
    if (yes) await act('admin', { user, on }, on ? `“${name}” artık yönetici.` : `“${name}” artık yönetici değil.`)
    else again()
  }
  const lock = async (on: boolean) => {
    const yes = !on || await confirm({ title: `“${name}” kapatılsın mı?`, text: 'Bu hesapla oturum açılamaz. Dosyaları durur; hesabı istediğinizde yeniden açabilirsiniz. Şu anda açık olan oturum kapanmaz.', yes: 'Hesabı kapat', danger: true })
    if (yes) await act('lock', { user, on }, on ? `“${name}” hesabı kapatıldı.` : `“${name}” hesabı yeniden açıldı.`)
    else again()
  }
  const remove = async (files: boolean) => {
    const yes = await confirm(files
      ? { title: `“${name}” dosyalarıyla birlikte silinsin mi?`, text: 'Hesabın masaüstü, belgeleri ve bütün dosyaları kalıcı olarak silinir, geri getirilemez.', yes: 'Hesabı ve dosyaları sil', danger: true }
      : { title: `“${name}” silinsin mi?`, text: `Hesap geri getirilemez. Dosyaları tahtada ${windows ? `C:\\Users\\${user}` : `/home/${user}`} klasöründe kalır.`, yes: 'Hesabı sil', danger: true })
    if (yes) await act('delete', { user, files }, `“${name}” hesabı silindi.`)
  }
  return (
    <Panel title={name} body="bordo" side={(
      <span className="y-acts">
        {of.here && <span className="y-tag is-green">Oturumu açık</span>}
        {of.admin && <span className="y-tag">Yönetici</span>}
        {of.locked && <span className="y-tag is-amber">Kapalı</span>}
        {of.bare && <span className="y-tag is-amber">Parolasız</span>}
      </span>
    )}>
      <ul className="y-rows">
        <li>
          <span className="y-rows__text"><strong>{user}</strong><small>{of.bare ? 'Bu hesabın parolası yok.' : of.since ? `Parola ${day(of.since)} tarihinde değişti.` : of.bare === false ? 'Parolası var.' : of.name}</small></span>
          {can('users.password') && <Button icon={open ? 'kapat' : 'duzenle'} onClick={toggle}>{open ? 'Kapat' : 'Düzenle'}</Button>}
        </li>
      </ul>
      {open && (
        <>
          <Secret save={async (password) => {
            // Windows loses what only the old password could open.
            if (windows && !await confirm({ title: `“${name}” hesabının parolası değişsin mi?`, text: 'Bu hesapta kayıtlı tarayıcı parolaları, ağ parolaları ve şifrelenmiş dosyalar bir daha açılamaz.', yes: 'Parolayı değiştir', danger: true })) return false
            return act('password', { user, password }, `“${name}” hesabının parolası değişti.`)
          }} />
          <Name of={name} save={(next) => act('name', { user, name: next }, 'Görünen ad değişti.')} />
          <div className="y-set"><span>Yetki</span><div><Switch on={of.admin} label="Tahtayı yönetebilir" onChange={(on) => void admin(on)} /></div></div>
          <div className="y-set"><span>Giriş</span><div><Switch on={!of.locked} label={of.locked ? 'Bu hesapla girilemez' : 'Bu hesapla girilebilir'} onChange={(on) => void lock(!on)} /></div></div>
          <div className="y-set">
            <span>Silme</span>
            <div>
              <Button kind="danger" disabled={of.here} onClick={() => void remove(false)}>Yalnız hesabı sil</Button>
              <Button kind="danger" disabled={of.here} onClick={() => void remove(true)}>Dosyalarıyla sil</Button>
            </div>
            {of.here && <small>Oturumu açık olan hesap silinemez.</small>}
          </div>
        </>
      )}
    </Panel>
  )
}

/** Twice, because nobody sees what is written. */
function Twice({ set }: { set: (password: string) => void }) {
  const [both, setBoth] = useState<[string, string]>(['', ''])
  const write = (next: [string, string]) => {
    setBoth(next)
    set(next[0] === next[1] && [...next[0]].length >= SHORT ? next[0] : '')
  }
  const [one, two] = both
  const wrong = two && one !== two ? 'İki parola aynı değil.' : one && [...one].length < SHORT ? `En az ${SHORT} karakter yazın.` : ''
  return (
    <>
      <input className="y-field y-field--wide" type="password" autocomplete="new-password" aria-label="Yeni parola" placeholder="Yeni parola" value={one} onInput={(e) => write([e.currentTarget.value, two])} />
      <input className="y-field y-field--wide" type="password" autocomplete="new-password" aria-label="Yeni parola, yeniden" placeholder="Yeniden yazın" value={two} onInput={(e) => write([one, e.currentTarget.value])} />
      {wrong && <em className="y-wrong">{wrong}</em>}
    </>
  )
}

function Secret({ save }: { save: (password: string) => Promise<boolean> }) {
  const [password, setPassword] = useState('')
  const windows = useBoard((s) => s.status?.os === 'windows')
  return (
    <form className="y-set" onSubmit={(e) => {
      e.preventDefault()
      if (password) void save(password)
    }}>
      <span>Parola</span>
      <div>
        <Twice set={setPassword} />
        <Button type="submit" kind="main" disabled={!password}>Parolayı değiştir</Button>
      </div>
      {!windows && <small>Hesapta kayıtlı parolalar varsa tahta ilk girişte bir kez eski parolayı sorabilir.</small>}
    </form>
  )
}

function Name({ of, save }: { of: string; save: (name: string) => Promise<boolean> }) {
  const [name, setName] = useState(of)
  return (
    <form className="y-set" onSubmit={(e) => {
      e.preventDefault()
      void save(name)
    }}>
      <span>Görünen ad</span>
      <div>
        <input className="y-field y-field--wide" value={name} maxLength={60} aria-label="Görünen ad" onInput={(e) => setName(e.currentTarget.value)} />
        <Button type="submit" disabled={!name.trim() || name === of}>Kaydet</Button>
      </div>
    </form>
  )
}

/** `Ayşe Öğretmen` → `ayse-ogretmen` */
const short = (name: string, long: number) => fold(name).replaceAll(/[^a-z0-9]+/g, '-').replaceAll(/^[^a-z]+/g, '').slice(0, long).replace(/-+$/, '')

function New({ close, save }: { close: () => void; save: (given: object, name: string) => Promise<boolean> }) {
  const [name, setName] = useState('')
  const [own, setOwn] = useState<string | null>(null)
  const [password, setPassword] = useState('')
  const [admin, setAdmin] = useState(false)
  // Windows lets an account's name be shorter.
  const long = useBoard((s) => s.status?.os === 'windows') ? 20 : 30
  const user = own ?? short(name, long)
  return (
    <Panel title="Yeni hesap" side={<Button kind="plain" icon="kapat" aria-label="Kapat" onClick={close} />}>
      <form onSubmit={(e) => {
        e.preventDefault()
        if (password) void save({ user, name, password, admin }, name)
      }}>
        <div className="y-set"><span>Görünen ad</span><div><input className="y-field y-field--wide" value={name} maxLength={60} placeholder="Ayşe Öğretmen" aria-label="Görünen ad" onInput={(e) => setName(e.currentTarget.value)} /></div></div>
        <div className="y-set">
          <span>Hesap adı</span>
          <div><input className="y-field y-field--wide" value={user} maxLength={long} spellcheck={false} aria-label="Hesap adı" onInput={(e) => setOwn(e.currentTarget.value)} /></div>
          <small>Küçük İngilizce harf, rakam ve tire. Sonradan değişmez.</small>
        </div>
        <div className="y-set"><span>Parola</span><div><Twice set={setPassword} /></div></div>
        <div className="y-set"><span>Yetki</span><div><Switch on={admin} label="Tahtayı yönetebilir" onChange={setAdmin} /></div></div>
        <div className="y-set"><span /><div><Button type="submit" kind="main" disabled={!password || !user || !name.trim()}>Hesabı aç</Button></div></div>
      </form>
    </Panel>
  )
}
