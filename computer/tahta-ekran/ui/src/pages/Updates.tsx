// Pardus' updates, what was installed before, and where packages come from.
import { useEffect, useRef, useState } from 'preact/hooks'
import { ask } from '../bridge.ts'
import { Button, Page, Panel, State, Switch, Tabs, Waiting } from '../parts.tsx'
import { restart } from '../power.ts'
import { attempt, confirm, say, useAsk, useBoard } from '../state.ts'
import { date } from '../text.ts'
import type { Past, Source, Updates as About } from '../types.ts'

export function Updates() {
  const about = useAsk<About>('packages.updates')
  const [tab, setTab] = useState<'waiting' | 'past' | 'sources'>('waiting')
  const job = useBoard((s) => s.status?.job)
  const busy = !!job && job.state !== 'done' && job.state !== 'failed'
  const { again } = about
  const was = useRef(busy)
  useEffect(() => {
    if (was.current && !busy) again()
    was.current = busy
  }, [busy, again])
  const upgrade = async () => {
    const yes = await confirm({ title: 'Pardus güncellensin mi?', text: 'Güncellemeler arka planda indirilip kurulur; tahta kullanılmaya devam edebilir. Kurulum bitene kadar tahta kapatılmamalıdır.', yes: 'Güncelle' })
    if (yes) await attempt(ask('packages.upgrade'))
  }
  const { data } = about
  return (
    <Page
      title="Güncellemeler"
      note={data?.checked ? `Güncelleme listesi en son yenilendi: ${date(new Date(data.checked * 1000))}` : 'Pardus ve TahtaPilot güncellemeleri'}
      actions={
        <>
          <Button icon="guncelleme" disabled={!data || busy} title="Depolara yeni güncelleme olup olmadığını sorar" onClick={() => void attempt(ask('packages.refresh'))}>Güncellemeleri denetle</Button>
          <Button kind="main" icon="indir" disabled={!data || busy} onClick={() => void upgrade()}>Pardus’u güncelle</Button>
        </>
      }
    >
      <div className="y-bar"><Tabs now={tab} choose={setTab} tabs={[['waiting', 'Bekleyenler'], ['past', 'Geçmiş'], ['sources', 'Depolar']]} /></div>
      {tab === 'past' ? <History key={String(busy)} /> : tab === 'sources' ? <Sources busy={busy} /> : !data ? <Waiting error={about.error} again={again} text="Güncellemelere bakılıyor" /> : (
        <div className="y-narrow">
          {data.restart && (
            <Panel title="Yeniden başlatma gerekiyor">
              <ul className="y-rows"><li>
                <span className="y-rows__text"><strong>Kurulan güncellemeler tahta yeniden başlayınca tamamlanır.</strong></span>
                <Button icon="sifirla" disabled={busy} onClick={() => void restart()}>Yeniden başlat</Button>
              </li></ul>
            </Panel>
          )}
          <Panel title="TahtaPilot">
            <ul className="y-rows"><li>
              <span className="y-rows__text"><strong>Sürüm {data.version}</strong><small>Yeni sürümler tahtaya kendiliğinden kurulur.</small></span>
            </li></ul>
          </Panel>
          <Panel title="Bekleyen Pardus güncellemeleri" side={<span className="y-count">{data.waiting.length}</span>}>
            {!data.waiting.length ? <State icon="onay" title="Pardus güncel" text="Bekleyen güncelleme yok." /> : (
              <table className="y-table">
                <thead><tr><th>Paket</th><th>Kurulu sürüm</th><th>Yeni sürüm</th></tr></thead>
                <tbody>{data.waiting.map((w) => <tr key={w.name}><td>{w.name}</td><td>{w.old || 'Yeni paket'}</td><td>{w.new}</td></tr>)}</tbody>
              </table>
            )}
          </Panel>
        </div>
      )}
    </Page>
  )
}

const DID = { install: 'Kuruldu', upgrade: 'Güncellendi', downgrade: 'Eski sürüme dönüldü', again: 'Yeniden kuruldu', remove: 'Kaldırıldı' }

function History() {
  const { data, error, again } = useAsk<Past[]>('packages.history')
  if (!data) return <Waiting error={error} again={again} text="Geçmiş alınıyor" />
  if (!data.length) return <State icon="gecmis" title="Henüz bir kurulum yok" />
  return (
    <section className="y-panel y-list-device" data-kind="bordo">
      <div className="y-panel__head y-list-head"><h2>Geçmiş</h2><span className="y-count">{data.reduce((n, p) => n + p.did.length, 0)}</span></div>
      <table className="y-table">
        <thead><tr><th>Zaman</th><th>İşlem</th><th>Paketler</th></tr></thead>
        <tbody>
          {data.flatMap((p) => p.did.map((d) => (
            <tr key={p.when + d.what}>
              <td>{date(new Date(p.when.replace(' ', 'T')))}{p.by && <><br /><small className="y-muted">{p.by}</small></>}</td>
              <td>{DID[d.what]}{p.failed && <> <span className="y-tag is-red">Hata verdi</span></>}</td>
              <td title={d.packages.map((one) => `${one.name} ${one.version}`).join('\n')}>
                {d.packages.slice(0, 4).map((one) => `${one.name} (${one.version})`).join(', ')}
                {d.packages.length > 4 && ` ve ${d.packages.length - 4} paket daha`}
              </td>
            </tr>
          )))}
        </tbody>
      </table>
    </section>
  )
}

function Sources({ busy }: { busy: boolean }) {
  const { data, error, again } = useAsk<Source[]>('sources.list')
  const [waits, setWaits] = useState(false)
  const turn = async (s: Source, on: boolean) => {
    const yes = on || (await confirm({ title: 'Depo kapatılsın mı?', text: `${s.at} (${s.suite}) kapatılırsa buradan gelen programların güncellemeleri artık kurulmaz. Yeniden açabilirsiniz.`, yes: 'Kapat', danger: true }))
    if (yes) {
      setWaits(true)
      if (on) say('Depo deneniyor.', 'busy')
      // The lists are fetched anew, or the change would not be seen.
      await attempt(ask('sources.set', { ...s, on }).then(() => ask('packages.refresh')), on ? 'Depo çalışıyor ve açıldı.' : 'Depo kapatıldı.')
      setWaits(false)
    }
    again()
  }
  if (!data) return <Waiting error={error} again={again} text="Depolar alınıyor" />
  if (!data.length) return <State icon="uyari" title="Kayıtlı depo yok" text="Programlar ve güncellemeler kurulamaz." />
  return (
    <div className="y-narrow">
      <Panel title="Programların geldiği depolar">
        <ul className="y-rows">
          {data.map((s, i) => (
            <li key={s.file + String(i)}>
              <span className="y-rows__text"><strong>{s.at}</strong><small>{s.suite}{s.areas && `: ${s.areas}`}</small><small>{s.file}</small></span>
              <Switch on={s.on} label="Açık" disabled={busy || waits} onChange={(on) => void turn(s, on)} />
            </li>
          ))}
        </ul>
      </Panel>
    </div>
  )
}
