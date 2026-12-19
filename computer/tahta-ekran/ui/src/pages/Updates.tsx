// Pardus' updates and TahtaPilot's own version.
import { useEffect, useRef } from 'preact/hooks'
import { ask } from '../bridge.ts'
import { Button, Page, Panel, State, Waiting } from '../parts.tsx'
import { restart } from '../power.ts'
import { attempt, confirm, useAsk, useBoard } from '../state.ts'
import { date } from '../text.ts'
import type { Updates as About } from '../types.ts'

export function Updates() {
  const about = useAsk<About>('packages.updates')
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
          <Button icon="guncelleme" disabled={about.busy} onClick={again}>Yenile</Button>
          <Button kind="main" icon="indir" disabled={!data || busy} onClick={() => void upgrade()}>Pardus’u güncelle</Button>
        </>
      }
    >
      {!data ? <Waiting error={about.error} again={again} text="Güncellemelere bakılıyor" /> : (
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
