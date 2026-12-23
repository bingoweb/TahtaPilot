// The board's programs: open, remove, install from Pardus' own store or,
// on a Windows board, from Windows' program repository.
import { useEffect, useMemo, useRef, useState } from 'preact/hooks'
import { Icon } from '@tahtapilot/assets/preact'
import { ask } from '../bridge.ts'
import { Button, Page, Search, State, Tabs, Waiting } from '../parts.tsx'
import { attempt, confirm, learn, learnPrograms, say, unsay, useAsk, useBoard, useCan } from '../state.ts'
import { fold } from '../text.ts'
import type { Offer, Plan, Program } from '../types.ts'

const names = new Intl.Collator('tr-TR')

export function Programs() {
  const [tab, setTab] = useState<'here' | 'store'>('here')
  const can = useCan()
  const [filter, setFilter] = useState('')
  const windows = useBoard((s) => s.status?.os === 'windows')
  const here = useAsk<Program[]>('programs.list')
  const store = useAsk<Offer[]>('packages.store', {}, { skip: tab !== 'store' })
  const job = useBoard((s) => s.status?.job)
  const open = useBoard((s) => s.status?.desktop.state === 'open')
  const busy = !!job && job.state !== 'done' && job.state !== 'failed'
  useEffect(() => {
    if (here.data) learnPrograms(here.data)
  }, [here.data])
  useEffect(() => {
    if (store.data) learn(Object.fromEntries(store.data.map((o) => [o.package, o.name])))
  }, [store.data])
  // What an installation changed.
  const was = useRef(busy)
  const [againHere, againStore] = [here.again, store.again]
  useEffect(() => {
    if (was.current && !busy) {
      againHere()
      againStore()
    }
    was.current = busy
  }, [busy, againHere, againStore])

  const wanted = fold(filter.trim())
  const programs = useMemo(
    () => (here.data ?? []).filter((p) => fold(p.name).includes(wanted)).toSorted((a, b) => names.compare(a.name, b.name)),
    [here.data, wanted],
  )
  const offers = useMemo(
    // The most used ones come first from the board.
    () => (store.data ?? []).filter((o) => fold(`${o.name} ${o.package} ${o.kind}`).includes(wanted)),
    [store.data, wanted],
  )
  const remove = async (pack: string, name: string) => {
    say(`“${name}” ile birlikte nelerin kaldırılacağına bakılıyor.`, 'busy')
    const plan = await attempt(ask<Plan>('packages.plan', { package: pack }))
    if (!plan) return
    unsay()
    if (plan.system) return say(`“${name}” kaldırılamaz: tahtanın sistemine ait “${plan.system}” paketi de birlikte gider.`, 'failed')
    if (!plan.goes.length) return say(`“${name}” kaldırılamıyor: Pardus buna izin vermedi.`, 'failed')
    const others = plan.goes.filter((p) => p !== pack)
    const yes = await confirm({
      title: `“${name}” kaldırılsın mı?`,
      text: others.length ? 'Belgeler silinmez. Birlikte kaldırılacak paketler:' : 'Belgeler silinmez.',
      list: others,
      yes: 'Kaldır',
      danger: true,
    })
    if (yes) await attempt(ask('packages.remove', { package: pack }))
  }
  const install = async (offer: Offer) => {
    const text = windows
      ? 'Program Windows’un program deposundan indirilip tahtaya kurulur; programın lisans koşulları kabul edilmiş olur. Tahta bu sırada kullanılabilir.'
      : 'Program Pardus deposundan indirilip tahtaya kurulur. Tahta bu sırada kullanılabilir.'
    const yes = await confirm({ title: `“${offer.name}” kurulsun mu?`, text, yes: 'Kur' })
    if (yes) await attempt(ask('packages.install', { package: offer.package }))
  }
  const now = tab === 'here' ? here : store
  const count = tab === 'here' ? programs.length : offers.length
  return (
    <Page title="Kur ve kaldır" note={can('packages.store') ? 'Tahtadaki programları açın, kaldırın ya da yenisini kurun' : 'Tahtadaki programları açın'} actions={<Search value={filter} onChange={setFilter} label="Program ara" />}>
      {can('packages.store') && <div className="y-bar">
        <Tabs now={tab} choose={setTab} tabs={[['here', 'Tahtadaki programlar'], ['store', windows ? 'Program kur ya da kaldır' : 'Yeni program kur']]} />
      </div>}
      <section className="y-panel y-list-device" data-kind="grafit">
        <div className="y-panel__head y-list-head"><h2>Programlar</h2>{now.data && <span className="y-count">{count}</span>}</div>
        {!now.data ? <Waiting error={now.error} again={now.again} text={tab === 'here' ? 'Programlar alınıyor' : windows ? 'Tahtadaki kurulu programlara bakılıyor' : 'Pardus deposu açılıyor'} />
        : !count ? <State icon="arama" title="Eşleşen program yok" />
        : tab === 'here' ? (
          <ul className="y-rows y-rows--long">
            {programs.map((p) => (
              <li key={p.id}>
                <Initial name={p.name} />
                <span className="y-rows__text"><strong>{p.name}</strong></span>
                <Button disabled={!open} onClick={() => void attempt(ask('programs.open', { id: p.id }), `“${p.name}” tahtada açıldı.`)}>Tahtada aç</Button>
                {/* A Windows board does not say which package a menu entry came with. */}
                {can('packages.remove') && !windows && <Button kind="danger" disabled={!p.package || busy} onClick={() => void remove(p.package ?? '', p.name)}>Kaldır</Button>}
              </li>
            ))}
          </ul>
        ) : (
          <ul className="y-rows y-rows--long">
            {offers.map((o) => (
              <li key={o.package}>
                <Initial name={o.name} />
                <span className="y-rows__text"><strong>{o.name}</strong><small>{o.kind}</small></span>
                {o.installed
                  ? <span className="y-tag is-green"><Icon name="onay" size={16} />Kurulu</span>
                  : <Button kind="main" disabled={busy} onClick={() => void install(o)}>Kur</Button>}
                {/* A Windows board says what is installed here only, not per program. */}
                {windows && o.installed && can('packages.remove') && <Button kind="danger" disabled={busy} onClick={() => void remove(o.package, o.name)}>Kaldır</Button>}
              </li>
            ))}
          </ul>
        )}
      </section>
    </Page>
  )
}

const Initial = ({ name }: { name: string }) => <span className="y-initial" aria-hidden>{name.charAt(0).toLocaleUpperCase('tr-TR')}</span>
