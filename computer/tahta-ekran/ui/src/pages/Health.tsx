// How the board is doing, and what it is made of.
import { useState } from 'preact/hooks'
import { Icon } from '@tahtapilot/assets/preact'
import { ask } from '../bridge.ts'
import { hot, problems, tooHot, total, type Problem } from '../health.ts'
import { Lcd, Button, Page, Panel, State, Waiting } from '../parts.tsx'
import { attempt, useAsk, useBoard } from '../state.ts'
import { date, duration } from '../text.ts'
import type { Disk, Health as Facts } from '../types.ts'

const CHIPS: [RegExp, string][] = [
  [/^(coretemp|k10temp)$/, 'İşlemci'], [/^acpitz$/, 'Anakart'], [/^nvme$/, 'Disk'], [/^(iwlwifi|ath|mt7)/, 'Kablosuz ağ kartı'], [/^(amdgpu|nouveau|i915)$/, 'Ekran kartı'],
]
const ENDS = { off: 'Kapatıldı', again: 'Yeniden başlatıldı' }

type Props = { go: (page: 'disks' | 'processes') => void; logs: (unit: string) => void }

export function Health({ go, logs }: Props) {
  const { data, error, again } = useAsk<Facts>('health.get', {}, { every: 30_000 })
  const disks = useAsk<Disk[]>('disks.get', {}, { every: 60_000 })
  const status = useBoard((s) => s.status)
  return (
    <Page title="Sağlık ve donanım" note="Tahtanın durumu, sıcaklığı, açılışı ve parçaları" actions={<Button icon="guncelleme" onClick={again}>Yenile</Button>}>
      {!data ? <Waiting error={error} again={again} /> : (
        <div className="y-stack">
          <Problems all={problems(data, status, disks.data)} disks={disks.data ? 'known' : disks.error ? 'unknown' : 'asked'} go={go} logs={logs} again={again} />
          <div className="y-two">
            <div className="y-stack">
              <Heat of={data.heat} disks={disks.data ?? []} />
              <Parts of={data} />
            </div>
            <div className="y-stack">
              <Start of={data.start} />
              <Boots of={data.boots} />
            </div>
          </div>
        </div>
      )}
    </Page>
  )
}

function Problems({ all, disks, go, logs, again }: Props & { all: Problem[]; disks: 'asked' | 'known' | 'unknown'; again: () => void }) {
  const [busy, setBusy] = useState('')
  const clear = async (name: string) => {
    setBusy(name)
    await attempt(ask('health.clear', { name }), 'Uyarı kaldırıldı. Yeniden hata verirse burada görünür.')
    setBusy('')
    again()
  }
  // Not called well before the disk has answered.
  if (!all.length && disks === 'asked') return <Panel title="Denetim"><State icon="yukleniyor" title="Disk denetleniyor" /></Panel>
  return (
    <Panel title="Denetim" side={<span className={`y-tag ${!all.length ? 'is-green' : all[0]?.bad ? 'is-red' : 'is-amber'}`}>{all.length ? `${all.length} uyarı` : 'Sorun yok'}</span>}>
      {!all.length ? <State icon="onay" title="Tahta sağlıklı" text={disks === 'known' ? 'Hizmetler, disk, bellek, sıcaklık ve son açılışlar denetlendi.' : 'Hizmetler, bellek, sıcaklık ve son açılışlar denetlendi; diskin sağlığı öğrenilemedi.'} /> : (
        <ul className="y-rows">
          {all.map((p) => {
            const { go: page, unit } = p
            return (
              <li key={p.title + p.text} className={`y-problem ${p.bad ? 'is-red' : 'is-amber'}`}>
                <Icon name="uyari" size={20} label={p.bad ? 'Sorun' : 'Uyarı'} />
                <span className="y-rows__text"><strong>{p.title}</strong><small>{p.text}</small></span>
                {page && <Button onClick={() => go(page)}>{page === 'disks' ? 'Depolama' : 'İşlemler'}</Button>}
                {unit && (
                  <>
                    <Button onClick={() => logs(unit)}>Günlüğünü aç</Button>
                    <Button kind="plain" disabled={busy === unit} onClick={() => void clear(unit)}>Uyarıyı kaldır</Button>
                  </>
                )}
              </li>
            )
          })}
        </ul>
      )}
    </Panel>
  )
}

function Heat({ of, disks }: { of: Facts['heat']; disks: Disk[] }) {
  const name = (chip: string | null) => CHIPS.find(([like]) => like.test(chip ?? ''))?.[1] ?? chip ?? 'Adsız algılayıcı'
  const own = of.some((h) => h.chip === 'nvme') ? [] : disks.flatMap((d) => d.health?.heat == null ? [] : [{ name: d.usb ? 'USB disk' : 'Disk', now: d.health.heat, hot: tooHot(d.health.heat) }])
  const rows = [...of.map((h) => ({ name: name(h.chip), now: h.now, hot: hot(h) })), ...own]
  return (
    <Panel title="Sıcaklıklar">
      {!rows.length ? <div className="y-card"><p className="y-muted">Tahta sıcaklık bildirmiyor.</p></div> : (
        <div className="y-glass y-glass--dials">
          {rows.map((r, i) => (
            <div key={i} className={`y-dial${r.hot ? ' is-warm' : ''}`}>
              <span className="y-dial__name">{r.name}</span>
              <span className="y-dial__value"><Lcd value={String(Math.round(r.now))} digits={3} /><em>°C{r.hot && ', yüksek'}</em></span>
            </div>
          ))}
        </div>
      )}
    </Panel>
  )
}

function Parts({ of }: { of: Facts }) {
  return (
    <>
      {of.memory.length > 0 && (
        <Panel title="Bellek yuvaları">
          <ul className="y-rows">
            {of.memory.map((m, i) => (
              <li key={i}>
                <span className="y-rows__text">
                  <strong>{m.size ? [m.size, m.kind].filter(Boolean).join(' ') : 'Boş yuva'}</strong>
                  {m.size && <small>{[m.maker, m.speed].filter(Boolean).join(', ')}</small>}
                </span>
              </li>
            ))}
          </ul>
        </Panel>
      )}
      <Panel title="Takılı USB aygıtları" side={<span className="y-count">{of.usb.length}</span>}>
        {!of.usb.length ? <State icon="usb" title="Takılı aygıt yok" /> : (
          <ul className="y-rows">
            {of.usb.map((d, i) => (
              <li key={i}>
                <Icon name="usb" size={20} />
                {/* The screen's own sensor brings only its model number. */}
                {/touch/i.test(`${d.maker} ${d.name}`)
                  ? <span className="y-rows__text"><strong>Dokunmatik ekran</strong><small>{d.name}</small></span>
                  : <span className="y-rows__text"><strong>{d.name}</strong>{d.maker && <small>{d.maker}</small>}</span>}
              </li>
            ))}
          </ul>
        )}
      </Panel>
    </>
  )
}

function Start({ of }: { of: Facts['start'] }) {
  if (!of) return <Panel title="Son açılış"><State icon="yukleniyor" title="Tahta daha açılıyor" /></Panel>
  const parts: [string, number][] = [['Donanım denetimi', of.firmware], ['Açılış menüsü', of.loader], ['Çekirdek', of.kernel], ['Hizmetler', of.system]]
  return (
    <Panel title="Son açılış" side={<span className="y-count">{duration(total(of))}</span>}>
      <div className="y-card">
        <dl className="y-facts y-facts--first">
          {parts.map(([label, ms]) => ms > 0 && <div key={label}><dt>{label}</dt><dd>{duration(ms)}</dd></div>)}
        </dl>
        <p className="y-muted">En uzun süren hizmetler. Birçoğu aynı anda başlar; süreleri toplanmaz.</p>
        <dl className="y-facts y-facts--names">
          {of.slow.map((s) => <div key={s.name}><dt>{s.name.replace(/\.service$/, '')}</dt><dd>{duration(s.ms)}</dd></div>)}
        </dl>
      </div>
    </Panel>
  )
}

function Boots({ of }: { of: Facts['boots'] }) {
  const time = (at: number | null) => (at === null ? '' : date(new Date(at * 1000)))
  return (
    <Panel title="Açılıp kapanmalar">
      {!of.length ? <State icon="gecmis" title="Kayıt yok" /> : (
        <ul className="y-rows">
          {of.map((b, i) => (
            <li key={i}>
              <span className="y-rows__text"><strong>{time(b.from)}</strong>{!b.now && <small>{b.end ? 'Kapanış' : 'Son kayıt'}: {time(b.to)}</small>}</span>
              {b.now ? <span className="y-tag is-green">Şimdi açık</span> : b.end ? <span className="y-tag">{ENDS[b.end]}</span> : <span className="y-tag is-amber">Birden durdu</span>}
            </li>
          ))}
        </ul>
      )}
    </Panel>
  )
}
