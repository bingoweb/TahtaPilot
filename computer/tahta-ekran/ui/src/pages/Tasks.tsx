// What the board does by itself at night and in the morning.
import { useEffect, useState } from 'preact/hooks'
import { Icon } from '@tahtapilot/assets/preact'
import { ask } from '../bridge.ts'
import { CopyKey } from '../CopyDialog.tsx'
import { Slider, Button, Page, Panel, Switch, Waiting } from '../parts.tsx'
import { attempt, confirm, learnPrograms, loadTasks, useAsk, useBoard } from '../state.ts'
import { cleaned, prepared } from '../tasks.ts'
import type { Clean, Program, Settings } from '../types.ts'

const MOST = 8

export function Tasks() {
  const tasks = useBoard((s) => s.tasks)
  const names = useBoard((s) => s.names)
  const windows = useBoard((s) => s.status?.os === 'windows')
  const programs = useAsk<Program[]>('programs.list')
  const [draft, setDraft] = useState<Settings | null>(null)
  const [saving, setSaving] = useState(false)
  useEffect(() => {
    if (programs.data) learnPrograms(programs.data)
  }, [programs.data])
  if (!tasks) return <Page title="Otomatik görevler"><Waiting error="" again={() => void loadTasks()} /></Page>

  const now = draft ?? tasks.settings
  const change = (part: Partial<Settings>) => setDraft({ ...now, ...part })
  const save = async () => {
    setSaving(true)
    if ((await attempt(ask('tasks.set', { settings: now }), 'Otomatik görevler kaydedildi.')) !== undefined) {
      await attempt(loadTasks())
      setDraft(null)
    }
    setSaving(false)
  }
  const run = async (name: 'clean' | 'prepare') => {
    if (name === 'prepare') {
      const yes = await confirm({ title: 'Sabah hazırlığı şimdi yapılsın mı?', text: 'Tahtadaki açık pencereler kapatılır; kapanırken kaydetmeyi soran program açık kalır.', yes: 'Şimdi hazırla' })
      if (!yes) return
    }
    await attempt(ask('tasks.run', { name }), name === 'clean' ? 'Temizlik başladı.' : 'Hazırlık başladı.')
  }
  const last = (name: 'clean' | 'prepare', text: string, label: string) => {
    const running = tasks.running.includes(name)
    return (
      <div className="y-last">
        <p>{running ? 'Şu anda çalışıyor.' : text}</p>
        <Button disabled={running || !!draft} title={draft ? 'Önce değişiklikleri kaydedin' : undefined} onClick={() => void run(name)}>{label}</Button>
      </div>
    )
  }
  const { clean, prepare } = now
  const left = (programs.data ?? []).filter((p) => !prepare.programs.includes(p.id)).toSorted((a, b) => a.name.localeCompare(b.name, 'tr-TR'))
  return (
    <Page
      title="Otomatik görevler"
      note="Tahtanın gece ve sabah kendiliğinden yaptığı işler"
      actions={(
        <>
          <CopyKey what="tasks" off={draft ? 'Önce değişiklikleri kaydedin' : undefined} />
          {draft && <Button disabled={saving} onClick={() => setDraft(null)}>Vazgeç</Button>}
          {draft && <Button kind="main" icon="onay" disabled={saving} onClick={() => void save()}>Değişiklikleri kaydet</Button>}
        </>
      )}
    >
      <div className="y-two">
        <Panel title="Gece temizliği" side={<Switch on={clean.on} label={clean.on ? 'Açık' : 'Kapalı'} onChange={(on) => change({ clean: { ...clean, on } })} />}>
          <p className="y-note">{windows
            ? 'Windows’un ve oturum açmış kullanıcının 30 gündür kullanılmayan geçici dosyaları ve tarayıcı önbellekleri silinir. Belgelere, İndirilenler klasörüne ve geri dönüşüm kutusuna dokunulmaz.'
            : '30 günden eski sistem günlükleri, bilinen programların 30 gündür kullanılmayan önbelleği ve indirilmiş kurulum paketleri silinir. Belgelere, İndirilenler klasörüne ve çöp kutusuna dokunulmaz.'}</p>
          <When plan={clean} onChange={(part) => change({ clean: { ...clean, ...part } })} />
          {last('clean', cleaned(tasks.clean), 'Şimdi temizle')}
        </Panel>
        <Panel title="Sabah hazırlığı" side={<Switch on={prepare.on} label={prepare.on ? 'Açık' : 'Kapalı'} onChange={(on) => change({ prepare: { ...prepare, on } })} />}>
          <p className="y-note">Açık kalan pencereler kapatılır, ses ayarlanır ve seçtiğiniz programlar açılır. {windows ? 'Ses çalıyorsa' : 'Telefon bağlıysa, ses çalıyorsa'} ya da son 10 dakikada tahtaya dokunulduysa hiçbir şey yapılmaz.</p>
          <When plan={prepare} onChange={(part) => change({ prepare: { ...prepare, ...part } })} />
          <div className="y-set">
            <span>Ses düzeyi</span>
            <div>
              <Switch on={prepare.volume !== null} label={prepare.volume === null ? 'Değiştirilmez' : `%${prepare.volume}`} onChange={(on) => change({ prepare: { ...prepare, volume: on ? 50 : null } })} />
              {prepare.volume !== null && <Slider step={5} value={prepare.volume} label="Ses düzeyi" set={(volume) => change({ prepare: { ...prepare, volume } })} />}
            </div>
          </div>
          <div className="y-set y-set--top">
            <span>Açılacak programlar</span>
            <div className="y-chosen">
              {prepare.programs.map((id) => (
                <span key={id} className="y-chip">
                  {names[id] ?? id}
                  <button type="button" aria-label={`${names[id] ?? id} çıkar`} onClick={() => change({ prepare: { ...prepare, programs: prepare.programs.filter((p) => p !== id) } })}><Icon name="kapat" size={14} /></button>
                </span>
              ))}
              {prepare.programs.length < MOST && (
                <select className="y-field" value="" disabled={!programs.data} aria-label="Program ekle" onChange={(e) => change({ prepare: { ...prepare, programs: [...prepare.programs, e.currentTarget.value] } })}>
                  <option value="" disabled selected>Program ekle</option>
                  {left.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
                </select>
              )}
            </div>
          </div>
          {last('prepare', prepared(tasks.prepare, names), 'Şimdi hazırla')}
        </Panel>
      </div>
    </Page>
  )
}

export function When({ plan, onChange }: { plan: Clean; onChange: (part: Partial<Clean>) => void }) {
  const at = (field: HTMLInputElement) => {
    if (field.value) onChange({ at: field.value })
    // There is always a time: an emptied field shows the last one again.
    else field.value = plan.at
  }
  return (
    <>
      <div className="y-set">
        <span>Saat</span>
        <div><input type="time" className="y-field" value={plan.at} aria-label="Saat" onInput={(e) => at(e.currentTarget)} /></div>
      </div>
      <div className="y-set">
        <span>Günler</span>
        <div>
          <select className="y-field" value={plan.days} aria-label="Günler" onChange={(e) => onChange({ days: e.currentTarget.value as Clean['days'] })}>
            <option value="all">Her gün</option>
            <option value="weekdays">Hafta içi</option>
          </select>
        </div>
      </div>
    </>
  )
}
