// The lock, the restart and the end, at once or every evening.
import { useState } from 'preact/hooks'
import { ask } from '../bridge.ts'
import { Button, Page, Panel, Switch } from '../parts.tsx'
import { lock, restart, unlock } from '../power.ts'
import { attempt, confirm, loadTasks, useAsk, useBoard, useConnected } from '../state.ts'
import { switchedOff } from '../tasks.ts'
import type { BoardSettings, Clean } from '../types.ts'
import { When } from './Tasks.tsx'

export function Power() {
  const state = useBoard((s) => s.status?.desktop.state)
  const busy = useBoard((s) => ['starting', 'downloading', 'installing'].includes(s.status?.job?.state ?? ''))
  const connected = useConnected()
  const off = async () => {
    const yes = await confirm({ title: 'Tahta kapatılsın mı?', text: 'Kapanan tahta buradan açılamaz; açmak için tahtanın düğmesine basmak gerekir. Açık programlar kapanır, kaydedilmemiş çalışmalar kaybolur.', yes: 'Tahtayı kapat', danger: true })
    if (yes) await attempt(ask('power.off'), 'Tahta kapatılıyor.')
  }
  const now = { open: 'Oturum açık, ekran kilitli değil.', locked: 'Ekran şu anda kilitli.', out: 'Tahtada açık oturum yok.' }
  return (
    <Page title="Kilit ve güç" note="Tahtanın ekran kilidi, yeniden başlatılması ve kapatılması">
      <div className="y-narrow">
        <Panel title="Ekran kilidi">
          <ul className="y-rows">
            <li>
              <span className="y-rows__text"><strong>{state ? now[state] : 'Durum tahtadan bekleniyor.'}</strong><small>Kilitli ekranda programlar açık kalır; yalnız parolayla ya da buradan açılır.</small></span>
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
            <li>
              <span className="y-rows__text"><strong>Kapat</strong><small>Tahta yeniden ancak kendi düğmesinden açılır.</small></span>
              <Button kind="danger" icon="guc" disabled={!connected || busy} onClick={() => void off()}>Tahtayı kapat</Button>
            </li>
          </ul>
          {busy && <p className="y-note">Tahtada bir kurulum sürüyor; bitene kadar kapatılamaz.</p>}
        </Panel>
        <Evening />
        <Profile />
      </div>
    </Page>
  )
}

function Evening() {
  const tasks = useBoard((s) => s.tasks)
  const [draft, setDraft] = useState<Clean | null>(null)
  const [saving, setSaving] = useState(false)
  const saved = tasks?.settings.off
  if (!tasks || !saved) return null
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
      <p className="y-note">Tahta seçtiğiniz saatte kendiliğinden kapanır. Kullanımdaysa, ses çalıyorsa ya da kurulum sürüyorsa en çok iki saat bekler. Bir dakika önce ekranda uyarı çıkar; ekrana dokunmak kapanmayı erteler. Kapanan tahta buradan açılamaz; gece temizliği ve güncellemeler tahta açılınca yapılır.</p>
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
