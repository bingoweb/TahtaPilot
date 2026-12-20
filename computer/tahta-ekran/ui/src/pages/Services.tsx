// What works in the background on the board: start, stop, with the board or not.
import { useMemo, useState } from 'preact/hooks'
import { Icon } from '@tahtapilot/assets/preact'
import { ask } from '../bridge.ts'
import { Button, Page, Search, State, Switch, Tabs, Waiting } from '../parts.tsx'
import { attempt, confirm, say, useAsk } from '../state.ts'
import { fold } from '../text.ts'
import type { Service } from '../types.ts'

type Tab = 'on' | 'failed' | 'all'
const short = (name: string) => name.replace(/\.service$/, '')

export function Services({ logs }: { logs: (unit: string) => void }) {
  const { data, error, again } = useAsk<Service[]>('services.list', {}, { every: 10_000 })
  const [tab, setTab] = useState<Tab>('on')
  const [filter, setFilter] = useState('')
  const [open, setOpen] = useState('')
  const [busy, setBusy] = useState('')
  const wanted = fold(filter.trim())
  const rows = useMemo(
    () => (data ?? []).filter((s) => (tab === 'all' || (tab === 'on' ? s.sub === 'running' : s.active === 'failed')) && fold(`${s.name} ${s.about}`).includes(wanted)),
    [data, tab, wanted],
  )
  const failed = data?.filter((s) => s.active === 'failed').length ?? 0

  const act = async (s: Service, what: 'start' | 'stop' | 'restart' | 'enable' | 'disable', done: string) => {
    const screen = s.name === 'lightdm.service'
    // What is neither on nor off by the user's choice is started by others, when it is its time.
    const rare = what === 'start' && s.start !== 'enabled' && s.start !== 'disabled'
    if (what === 'stop' || rare || (what === 'restart' && (screen || s.kept))) {
      const yes = await confirm({
        title: `“${short(s.name)}” ${{ stop: 'durdurulsun', start: 'başlatılsın', restart: 'yeniden başlatılsın' }[what]} mı?`.replace('durdurulsun mı', 'durdurulsun mu'),
        text: rare ? 'Bu hizmeti gerektiğinde sistem kendisi başlatır. Elle başlatmak yalnız ne yaptığını biliyorsanız gerekir.'
          : screen ? 'Tahtanın masaüstü kapanır, kaydedilmemiş bilgiler kaybolur.'
          : s.kept ? 'Tahtayla bağlantı kısa süre kesilebilir, sonra kendiliğinden kurulur.'
          : `${s.about || 'Bu hizmet'} bu sırada çalışmaz. Aynı yerden yeniden başlatabilirsiniz.`,
        yes: { stop: 'Durdur', start: 'Başlat', restart: 'Yeniden başlat' }[what],
        danger: !rare,
      })
      if (!yes) return
    }
    setBusy(s.name)
    say(`“${short(s.name)}” için tahta bekleniyor.`, 'busy')
    await attempt(ask(`services.${what}`, { name: s.name }), `“${short(s.name)}” ${done}.`)
    setBusy('')
    again()
  }
  return (
    <Page title="Hizmetler" note="Tahtanın arka planında çalışanlar" actions={<Search value={filter} onChange={setFilter} label="Hizmet ara" />}>
      <div className="y-bar">
        <Tabs now={tab} choose={setTab} tabs={[['on', 'Çalışanlar'], ['failed', failed ? `Sorunlu (${failed})` : 'Sorunlu'], ['all', 'Hepsi']]} />
      </div>
      <section className="y-panel y-list-device" data-kind="gumus">
        <div className="y-panel__head y-list-head"><h2>Hizmetler</h2>{data && <span className="y-count">{rows.length}</span>}</div>
        {!data ? <Waiting error={error} again={again} text="Hizmetler alınıyor" />
        : !rows.length ? <State icon={tab === 'failed' && !wanted ? 'onay' : 'arama'} title={tab === 'failed' && !wanted ? 'Sorunlu hizmet yok' : 'Eşleşen hizmet yok'} />
        : (
          <ul className="y-rows y-rows--long">
            {rows.map((s) => (
              <li key={s.name} className="y-service">
                <span className="y-rows__text"><strong>{short(s.name)}</strong><small>{s.about}</small></span>
                <Health of={s} />
                <div className="y-service__start">
                  {s.start === 'enabled' || s.start === 'disabled'
                    ? <Switch on={s.start === 'enabled'} label="Açılışta başlar" disabled={s.kept || busy === s.name} onChange={(on) => void act(s, on ? 'enable' : 'disable', on ? 'artık açılışta başlar' : 'artık açılışta başlamaz')} />
                    : <span className="y-muted">{s.start === 'masked' ? 'Kapatılmış' : 'Gerekince başlar'}</span>}
                </div>
                <div className="y-acts">
                  {s.active === 'active'
                    ? (
                      <>
                        <Button disabled={busy === s.name} onClick={() => void act(s, 'restart', 'yeniden başlatıldı')}>Yeniden başlat</Button>
                        <Button kind="danger" disabled={s.kept || busy === s.name} title={s.kept ? 'Tahta ya da bu bağlantı buna ihtiyaç duyuyor' : undefined} onClick={() => void act(s, 'stop', 'durduruldu')}>Durdur</Button>
                      </>
                    )
                    : <Button disabled={s.start === 'masked' || busy === s.name} onClick={() => void act(s, 'start', 'başlatıldı')}>Başlat</Button>}
                  <Button kind="plain" aria-expanded={open === s.name} onClick={() => setOpen(open === s.name ? '' : s.name)}>Ayrıntı</Button>
                </div>
                {open === s.name && <Details name={s.name} logs={logs} />}
              </li>
            ))}
          </ul>
        )}
      </section>
    </Page>
  )
}

function Health({ of }: { of: Service }) {
  if (of.active === 'failed') return <span className="y-tag is-red"><Icon name="uyari" size={16} />Hata verdi</span>
  if (of.sub === 'running') return <span className="y-tag is-green">Çalışıyor</span>
  if (of.active === 'active') return <span className="y-tag">İşini bitirdi</span>
  if (of.active === 'inactive') return <span className="y-tag">Durdu</span>
  return <span className="y-tag is-amber">Geçişte</span>
}

function Details({ name, logs }: { name: string; logs: (unit: string) => void }) {
  const { data, error, again } = useAsk<{ text: string }>('services.show', { name })
  return (
    <div className="y-service__more">
      {data ? <pre>{data.text}</pre> : <Waiting error={error} again={again} />}
      <Button onClick={() => logs(name)}>Bütün günlüğünü aç</Button>
    </div>
  )
}
