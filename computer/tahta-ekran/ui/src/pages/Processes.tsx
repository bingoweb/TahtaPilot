// What runs on the board and how busy it keeps it.
import { useMemo, useRef, useState } from 'preact/hooks'
import { ask } from '../bridge.ts'
import { Button, Page, Search, State, Switch, useNear, Waiting } from '../parts.tsx'
import { busyness, type Busy } from '../processes.ts'
import { attempt, confirm, useAsk } from '../state.ts'
import { fold, size } from '../text.ts'
import type { Processes as All, Process } from '../types.ts'

/** The height of a row, as app.css has it. */
const ROW = 40
type Order = 'busy' | 'memory' | 'name'
const number = new Intl.NumberFormat('tr-TR', { minimumFractionDigits: 1, maximumFractionDigits: 1 })
const names = new Intl.Collator('tr-TR')
const same = (a: Process, b: Process) => a.pid === b.pid && a.start === b.start

export function Processes() {
  const { data, error, again } = useAsk<All>('proc.list', {}, { every: 3000 })
  const [order, setOrder] = useState<Order>('busy')
  const [filter, setFilter] = useState('')
  const [system, setSystem] = useState(false)
  const [chosen, setChosen] = useState<Process>()
  const before = useRef<All>(undefined)
  const busy = useRef<Busy>(new Map())
  if (data && data !== before.current) {
    busy.current = busyness(before.current, data)
    before.current = data
  }
  const wanted = fold(filter.trim())
  const rows = useMemo(() => {
    const load = (p: Process) => busy.current.get(p.pid) ?? 0
    const by: Record<Order, (a: Process, b: Process) => number> = {
      busy: (a, b) => load(b) - load(a) || b.memory - a.memory,
      memory: (a, b) => b.memory - a.memory,
      name: (a, b) => names.compare(a.name, b.name) || a.pid - b.pid,
    }
    return (data?.rows ?? [])
      .filter((p) => (system || !p.system) && (!wanted || fold(`${p.name} ${p.command} ${p.user} ${p.pid}`).includes(wanted)))
      .toSorted(by[order])
  }, [data, order, system, wanted])
  const { list, from, to } = useNear(rows.length, ROW)
  const now = chosen && data?.rows.find((p) => same(p, chosen))

  const end = async (p: Process, force: boolean) => {
    const yes = await confirm({
      title: force ? `“${p.name}” zorla sonlandırılsın mı?` : `“${p.name}” sonlandırılsın mı?`,
      text: force ? 'İşlem hemen durur; kaydedilmemiş bilgiler kaybolur.' : 'İşleme kapanması söylenir. Kaydedilmemiş bilgiler kaybolabilir.',
      list: p.command ? [p.command] : [],
      yes: 'Sonlandır',
      danger: true,
    })
    if (!yes) return
    await attempt(ask('proc.end', { pid: p.pid, start: p.start, force }), force ? `“${p.name}” sonlandırıldı.` : `“${p.name}” işlemine kapanması söylendi.`)
    again()
  }
  const nice = async (p: Process, to: number) => {
    await attempt(ask('proc.nice', { pid: p.pid, start: p.start, nice: to }), `“${p.name}” işleminin önceliği değişti.`)
    again()
  }
  const head = (id: Order, label: string) => (
    <th aria-sort={order === id ? (id === 'name' ? 'ascending' : 'descending') : undefined}>
      <button type="button" onClick={() => setOrder(id)}>{label}{order === id && (id === 'name' ? ' ↑' : ' ↓')}</button>
    </th>
  )
  return (
    <Page title="İşlemler" note="Tahtada çalışan her şey, üç saniyede bir yenilenir" actions={<Search value={filter} onChange={setFilter} label="İşlem ara" />}>
      <div className="y-bar">
        <div className="y-acts">
          <Button kind="danger" disabled={!now || now.system} onClick={() => now && void end(now, false)}>Sonlandır</Button>
          <Button kind="danger" disabled={!now || now.system} onClick={() => now && void end(now, true)}>Zorla sonlandır</Button>
          <label className="y-inline">
            Öncelik
            <select className="y-field" disabled={!now} value={now ? (now.nice < 0 ? '-5' : now.nice > 0 ? '10' : '0') : '0'} onChange={(e) => now && void nice(now, Number(e.currentTarget.value))}>
              <option value="-5">Yüksek</option>
              <option value="0">Olağan</option>
              <option value="10">Düşük</option>
            </select>
          </label>
        </div>
        <Switch on={system} onChange={setSystem} label="Çekirdeğin işlerini de göster" />
      </div>
      <section className="y-panel y-list-device" data-kind="gumus">
        <div className="y-panel__head y-list-head"><h2>İşlemler</h2>{data && <span className="y-count">{rows.length}</span>}</div>
        {!data ? <Waiting error={error} again={again} text="İşlemler alınıyor" />
        : !rows.length ? <State icon="arama" title="Eşleşen işlem yok" />
        : (
          <table className="y-table y-processes" aria-rowcount={rows.length + 1}>
            <thead><tr>{head('name', 'İşlem')}<th>Kullanıcı</th><th>No</th>{head('busy', 'İşlemci')}{head('memory', 'Bellek')}</tr></thead>
            <tbody ref={list}>
              {from > 0 && <Gap key="above" rows={from} />}
              {rows.slice(from, to).map((p, i) => (
                <tr key={`${p.pid}-${p.start}`} aria-rowindex={from + i + 2} aria-selected={!!chosen && same(p, chosen)} onClick={() => setChosen(p)}>
                  <td>
                    <button type="button" title={p.command || p.name}><strong>{p.name}</strong><small>{p.command}</small></button>
                  </td>
                  <td>{p.user}</td>
                  <td>{p.pid}</td>
                  <td>{busy.current.has(p.pid) ? `%${number.format((busy.current.get(p.pid) ?? 0) * 100)}` : '…'}</td>
                  <td>{size(p.memory)}</td>
                </tr>
              ))}
              {to < rows.length && <Gap key="below" rows={rows.length - to} />}
            </tbody>
          </table>
        )}
      </section>
    </Page>
  )
}

/** The place of the rows that are out of view. */
const Gap = ({ rows }: { rows: number }) => <tr aria-hidden style={{ height: `${rows * ROW}px` }}><td colSpan={5} /></tr>
