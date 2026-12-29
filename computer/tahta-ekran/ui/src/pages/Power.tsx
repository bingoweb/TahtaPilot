// The lock, the restart and the end, at once or every evening.
import { useState } from 'preact/hooks'
import { ask } from '../bridge.ts'
import { Button, Page, Panel, Switch } from '../parts.tsx'
import { lock, restart, unlock } from '../power.ts'
import { attempt, confirm, loadTasks, useAsk, useBoard, useConnected, useCan } from '../state.ts'
import { switchedOff } from '../tasks.ts'
import { account } from '../text.ts'
import type { BoardSettings, Clean, Login } from '../types.ts'
import { When } from './Tasks.tsx'

export function Power() {
  const state = useBoard((s) => s.status?.desktop.state)
  const busy = useBoard((s) => ['starting', 'downloading', 'installing'].includes(s.status?.job?.state ?? ''))
  const connected = useConnected()
  const can = useCan()
  const usb = useBoard((s) => s.pc.boards.find((b) => b.id === s.pc.board.id)?.usb)
  const off = async () => {
    const back = usb ? 'Bu tahtanın ağı USB dönüştürücüden geliyor; kapanınca büyük olasılıkla yalnız kendi düğmesinden açılır.' : 'Kapanan tahtayı açmak için düğmesine basmak gerekebilir: “Tahtalar” penceresindeki “Tahtayı aç”, yalnız aynı ağda açık başka bir tahta varsa çalışır.'
    const yes = await confirm({ title: 'Tahta kapatılsın mı?', text: `${back} Açık programlar kapanır, kaydedilmemiş çalışmalar kaybolur.`, yes: 'Tahtayı kapat', danger: true, apart: true })
    if (yes) await attempt(ask('power.off'), 'Tahta kapatılıyor.')
  }
  const sleep = async () => {
    const yes = await confirm({ title: 'Tahta uyutulsun mu?', text: 'Ekran kararır, açık programlar açık kalır. Uyuyan tahta buradan yönetilemez; “Tahtalar” penceresindeki “Tahtayı aç” ile ya da kendi düğmesinden uyanır. “Tahtayı aç” için aynı ağda başka bir tahta açık olmalı. Bu tahtayı ilk kez uyutuyorsanız yanında olun: uyanmazsa düğmesine kısa basın, yine açılmazsa kapanana kadar basılı tutup yeniden açın.', yes: 'Tahtayı uyut' })
    if (yes) await attempt(ask('power.sleep'), 'Tahta uyutuluyor.')
  }
  const now = { open: 'Oturum açık, ekran kilitli değil.', locked: 'Ekran şu anda kilitli.', out: 'Tahtada açık oturum yok.', unknown: 'Durum tahtadan bekleniyor.' }
  return (
    <Page title="Kilit ve güç" note="Tahtanın ekran kilidi, yeniden başlatılması ve kapatılması">
      <div className="y-narrow">
        <Panel title="Ekran kilidi">
          <ul className="y-rows">
            <li>
              <span className="y-rows__text"><strong>{now[state ?? 'unknown']}</strong><small>Kilitli ekranda programlar açık kalır; yalnız parolayla ya da buradan açılır.</small></span>
              {state === 'locked'
                ? <Button kind="main" icon="kilit" onClick={unlock}>Kilidi aç</Button>
                : <Button icon="kilit" disabled={state !== 'open'} onClick={lock}>Ekranı kilitle</Button>}
            </li>
          </ul>
        </Panel>
        <Panel title="Güç">
          <ul className="y-rows">
            <li>
              <span className="y-rows__text"><strong>Yeniden başlat</strong><small>Donan bir tahtayı düzeltir, güncellemeleri tamamlar. Bağlantı birkaç dakika kesilir.</small></span>
              <Button icon="sifirla" disabled={!connected || busy} onClick={() => void restart()}>Yeniden başlat</Button>
            </li>
            {can('power.sleep') && (
              <li>
                <span className="y-rows__text"><strong>Uyut</strong><small>Az elektrik harcar; aynı ağda başka bir tahta açıksa uzaktan uyandırılabilir. Tahtanın kendi güç düğmesine kısa basmak da uyutur; uyku iki kez sorun çıkarırsa düğme yeniden kapatır.</small></span>
                <Button kind="main" icon="duraklat" disabled={!connected || busy} onClick={() => void sleep()}>Tahtayı uyut</Button>
              </li>
            )}
            <li>
              <span className="y-rows__text"><strong>Kapat</strong><small>Tahta kendi düğmesinden, destekliyorsa “Tahtalar” penceresinden açılır.</small></span>
              <Button kind="danger" icon="guc" disabled={!connected || busy} onClick={() => void off()}>Tahtayı kapat</Button>
            </li>
          </ul>
          {busy && <p className="y-note">Tahtada bir kurulum sürüyor; bitene kadar uyutulamaz ve kapatılamaz.</p>}
        </Panel>
        <Logins />
        <Evening />
        <Profile />
      </div>
    </Page>
  )
}

const everything = ' Bu hesap yönetici: başına geçen her şeyi değiştirebilir.'

function Logins() {
  const { data, again } = useAsk<Login>('login.get')
  const now = useBoard((s) => s.status?.desktop)
  const [next, setNext] = useState('')
  const [asked, setAsked] = useState('')
  const [secret, setSecret] = useState('')
  const [saving, setSaving] = useState(false)
  const can = useCan()
  // A Windows board changes no account at once, and opens by itself only with
  // the account's password, which Windows then keeps.
  const [setting, switching] = [can('login.set'), can('login.now')]
  if (!data || !(setting || switching || can('login.out'))) return null
  const chosen = data.users.find((u) => u.user === next)
  const auto = data.users.find((u) => u.user === data.auto)
  const wanted = data.users.find((u) => u.user === asked)
  const leave = () => { setAsked(''); setSecret('') }
  const set = async (user: string, password?: string) => {
    const done = user ? 'Tahta bundan sonra bu hesapla açılacak.' : 'Tahta açılınca giriş ekranı gelecek.'
    setSaving(true)
    const answer = await attempt(ask('login.set', { user: user || null, ...(password === undefined ? {} : { password }) }), done)
    setSaving(false)
    if (answer !== undefined) leave()
    again()
  }
  const choose = (user: string) => {
    leave()
    if (user && !switching) setAsked(user)
    else void set(user)
  }
  const enter = async () => {
    if (!chosen) return
    const yes = await confirm({ title: `${account(chosen)} hesabıyla girilsin mi?`, text: 'Tahtadaki oturum kapanır ve bu hesapla yeni oturum açılır. Açık programlar kapanır, kaydedilmemiş çalışmalar kaybolur.', yes: 'Hesabı değiştir', danger: true })
    if (!yes) return
    await attempt(ask('login.now', { user: chosen.user }), 'Oturum değiştiriliyor, yarım dakika sürer.')
    setNext('')
  }
  const out = async () => {
    const yes = await confirm({ title: 'Oturum kapatılsın mı?', text: 'Tahtada giriş ekranı görünür. Açık programlar kapanır, kaydedilmemiş çalışmalar kaybolur.', yes: 'Oturumu kapat', danger: true, apart: true })
    if (yes) await attempt(ask('login.out'), 'Oturum kapatıldı.')
  }
  return (
    <Panel title="Oturum açma">
      {setting && (
        <div className="y-set">
          <span>Açılışta giriş</span>
          <div>
            <select className="y-field" aria-label="Açılışta giriş" value={wanted?.user ?? data.auto ?? ''} disabled={saving} onChange={(e) => choose(e.currentTarget.value)}>
              <option value="">Giriş ekranı gelsin</option>
              {data.users.map((u) => <option key={u.user} value={u.user} disabled={u.locked}>Kendiliğinden: {account(u)}{u.locked && ' (kapalı)'}</option>)}
            </select>
            {wanted && (
              <form style={{ display: 'contents' }} onSubmit={(e) => { e.preventDefault(); void set(wanted.user, secret) }}>
                <input className="y-field" type="password" autocomplete="off" aria-label={`${account(wanted)} hesabının parolası`} placeholder="Parolası (yoksa boş)" value={secret} onInput={(e) => setSecret(e.currentTarget.value)} />
                <Button kind="main" icon="onay" type="submit" disabled={saving}>Kaydet</Button>
                <Button disabled={saving} onClick={leave}>Vazgeç</Button>
              </form>
            )}
          </div>
          {wanted && <small>{account(wanted)} hesabının parolasını yazın. Windows parolayı kendi gizli deposunda saklar; tahtayı açan herkes parola yazmadan bu hesabı kullanabilir.{wanted.admin && everything}</small>}
          {!wanted && auto && <small>Tahtayı açan herkes parola yazmadan {account(auto)} hesabının dosyalarına ulaşır.{auto.admin && (switching ? ' Yönetim işleri için parola yine sorulur.' : everything)}{!switching && ' Parola tahtanın başında değiştirilirse hesabı buradan yeniden seçin.'}</small>}
        </div>
      )}
      <div className="y-set">
        <span>{switching ? 'Şimdi hesap değiştir' : 'Oturum'}</span>
        <div>
          {switching && (<>
            <select className="y-field" aria-label="Yeni hesap" value={next} onChange={(e) => setNext(e.currentTarget.value)}>
              <option value="">Hesap seçin</option>
              {data.users.map((u) => <option key={u.user} value={u.user} disabled={u.locked || u.user === now?.user}>{account(u)}{u.locked && ' (kapalı)'}</option>)}
            </select>
            <Button disabled={!chosen} onClick={() => void enter()}>Bu hesapla gir</Button>
          </>)}
          {can('login.out') && <Button kind="plain" disabled={!now || now.state === 'out'} onClick={() => void out()}>Oturumu kapat</Button>}
        </div>
      </div>
    </Panel>
  )
}

function Evening() {
  const tasks = useBoard((s) => s.tasks)
  const [draft, setDraft] = useState<Clean | null>(null)
  const [saving, setSaving] = useState(false)
  const saved = tasks?.settings.off
  const can = useCan()
  // The tasks may still be another board's.
  if (!tasks || !saved || !can('tasks.set')) return null
  const off = draft ?? saved
  const save = async () => {
    setSaving(true)
    if ((await attempt(ask('tasks.set', { settings: { ...tasks.settings, off } }), 'Akşam kapanması kaydedildi.')) !== undefined) {
      await attempt(loadTasks())
      setDraft(null)
    }
    setSaving(false)
  }
  return (
    <Panel title="Akşam kapanması" side={<Switch on={off.on} label={off.on ? 'Açık' : 'Kapalı'} onChange={(on) => setDraft({ ...off, on })} />}>
      <p className="y-note">Tahta seçtiğiniz saatte kendiliğinden kapanır. Kullanımdaysa, ses çalıyorsa ya da kurulum sürüyorsa en çok iki saat bekler. Bir dakika önce ekranda uyarı çıkar; ekrana dokunmak kapanmayı erteler. Kapanan tahtayı açmak için düğmesine basmak gerekebilir; gece temizliği ve güncellemeler tahta açılınca yapılır.</p>
      <When plan={off} onChange={(part) => setDraft({ ...off, ...part })} />
      <div className="y-last">
        <p>{tasks.running.includes('off') ? 'Şu anda kapanmak için bekliyor.' : switchedOff(tasks.off)}</p>
        {draft && (
          <span className="y-acts">
            <Button disabled={saving} onClick={() => setDraft(null)}>Vazgeç</Button>
            <Button kind="main" icon="onay" disabled={saving} onClick={() => void save()}>Kaydet</Button>
          </span>
        )}
      </div>
    </Panel>
  )
}

const PROFILES: Record<string, [string, string]> = {
  'power-saver': ['Güç tasarrufu', 'Daha az elektrik harcar, ağır programlar yavaşlar.'],
  balanced: ['Dengeli', 'Günlük kullanım için önerilir.'],
  performance: ['Yüksek başarım', 'Ağır programlar hızlanır, tahta daha çok ısınır.'],
}

function Profile() {
  const { data, again } = useAsk<BoardSettings>('settings.get')
  const profile = data?.profile
  if (!profile?.all.length) return null
  const choose = async (name: string) => {
    await attempt(ask('power.profile', { name }), 'Çalışma biçimi değiştirildi.')
    again()
  }
  return (
    <Panel title="Çalışma biçimi">
      <ul className="y-rows">
        {Object.entries(PROFILES).filter(([name]) => profile.all.includes(name)).map(([name, [label, note]]) => (
          <li key={name}>
            <label className="y-choice">
              <input type="radio" name="profile" checked={profile.now === name} onChange={() => void choose(name)} />
              <span className="y-rows__text"><strong>{label}</strong><small>{note}</small></span>
            </label>
          </li>
        ))}
      </ul>
    </Panel>
  )
}
