// What the board does by itself at its time.
import { useState } from 'preact/hooks'
import { ask } from '../bridge.ts'
import { Button, Page, Search, State, Switch, Waiting } from '../parts.tsx'
import { attempt, confirm, useAsk, useCan } from '../state.ts'
import { date, fold } from '../text.ts'
import type { Timer } from '../types.ts'

/** Those every Pardus has, in words; the others bring their own. */
const KNOWN: Record<string, string> = {
  'anacron.timer': 'Tahta kapalıyken kaçan günlük işleri yapar',
  'apt-daily.timer': 'Güncelleme listesini yeniler',
  'apt-daily-upgrade.timer': 'Güvenlik güncellemelerini kurar',
  'dpkg-db-backup.timer': 'Kurulu programlar listesini yedekler',
  'e2scrub_all.timer': 'Disklerin dosya düzenini denetler',
  'fstrim.timer': 'SSD diskin boş yerlerini temizler',
  'logrotate.timer': 'Eski günlükleri sıkıştırır ve siler',
  'man-db.timer': 'Komut yardımlarının dizinini yeniler',
  'plocate-updatedb.timer': 'Dosya arama dizinini yeniler',
  'systemd-tmpfiles-clean.timer': 'Geçici dosyaları siler',
  'tahtapilot-update.timer': 'TahtaPilot’un yeni sürümüne bakar',
  'tahtapilot-hazirlik.timer': 'Tahtayı derse hazırlar',
  'tahtapilot-temizlik.timer': 'Tahtayı temizler',
  'tahtapilot-kapanma.timer': 'Tahtayı kapatır',
  'tahtapilot-system-update.timer': 'Pardus güncellemelerini kurar',
}
const time = (at: number | null) => (at ? date(new Date(at * 1000)) : '')

/** It decides by itself whether it is the time; that page does it at once. */
const UPDATE = 'tahtapilot-system-update.timer'

export function Timers({ go }: { go: (page: 'tasks' | 'updates') => void }) {
  const { data, error, again } = useAsk<Timer[]>('timers.list', {}, { every: 15_000 })
  const [filter, setFilter] = useState('')
  const [busy, setBusy] = useState('')
  const can = useCan()
  const wanted = fold(filter.trim())
  const about = (t: Timer) => KNOWN[t.name] ?? t.about ?? ''
  const short = (t: Timer) => t.name.replace(/\.timer$/, '')
  const rows = (data ?? []).filter((t) => fold(`${t.name} ${about(t)}`).includes(wanted))
  const act = async (t: Timer, what: 'set' | 'run', given: object, done: string) => {
    setBusy(t.name)
    await attempt(ask(`timers.${what}`, { name: t.name, ...given }), `“${short(t)}” ${done}.`)
    setBusy('')
    again()
  }
  const turn = async (t: Timer, on: boolean) => {
    const yes = on || (await confirm({ title: `“${short(t)}” kapatılsın mı?`, text: `${about(t) || 'Bu görev'}. Kapatılırsa bir daha kendiliğinden yapılmaz; buradan yeniden açabilirsiniz.`, yes: 'Kapat' }))
    if (yes) await act(t, 'set', { on }, on ? 'açıldı' : 'kapatıldı')
    else again()
  }
  const run = async (t: Timer) => {
    const yes = await confirm({ title: `“${short(t)}” şimdi yapılsın mı?`, text: `${about(t) || 'Bu görev'}. Zamanı beklenmeden arka planda başlar.`, yes: 'Şimdi yap' })
    if (yes) await act(t, 'run', {}, 'başlatıldı')
  }
  return (
    <Page title="Zamanlanmış görevler" note="Tahtanın zamanı gelince kendiliğinden yaptıkları" actions={<Search value={filter} onChange={setFilter} label="Görev ara" />}>
      <section className="y-panel y-list-device" data-kind="krem">
        <div className="y-panel__head y-list-head"><h2>Zamanlanmış görevler</h2>{data && <span className="y-count">{rows.length}</span>}</div>
        {!data ? <Waiting error={error} again={again} text="Görevler alınıyor" />
        : !rows.length ? <State icon="arama" title="Eşleşen görev yok" />
        : (
          <ul className="y-rows y-rows--long">
            {rows.map((t) => (
              <li key={t.name}>
                <span className="y-rows__text">
                  <strong>{short(t)}</strong>
                  <small>{about(t)}</small>
                  <small>{[t.on && t.next && `Sıradaki: ${time(t.next)}`, t.last && `Son: ${time(t.last)}`].filter(Boolean).join(', ')}</small>
                </span>
                {t.task ? <span className="y-muted">{t.start === 'enabled' ? 'Açık' : 'Kapalı'}</span> : t.start === 'enabled' || t.start === 'disabled'
                  ? !can('timers.set') ? <span className="y-muted">{t.start === 'enabled' ? 'Açık' : 'Kapalı'}</span> : <Switch on={t.start === 'enabled'} label={t.start === 'enabled' ? 'Açık' : 'Kapalı'} disabled={t.kept || busy === t.name} onChange={(on) => void turn(t, on)} />
                  : <span className="y-muted">{t.on ? 'Hep açık' : 'Kapalı'}</span>}
                {t.task ? <Button onClick={() => go('tasks')}>Otomatik görevler</Button>
                : t.name === UPDATE ? <Button onClick={() => go('updates')}>Güncellemeler</Button>
                : can('timers.run') && <Button disabled={busy === t.name} onClick={() => void run(t)}>Şimdi yap</Button>}
              </li>
            ))}
          </ul>
        )}
      </section>
    </Page>
  )
}
