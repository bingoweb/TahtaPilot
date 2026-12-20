// What happened at the board, day by day: one line of time and its events.
import type { TargetedMouseEvent } from 'preact'
import { useMemo, useState } from 'preact/hooks'
import { Icon } from '@tahtapilot/assets/preact'
import { dayName, dayOf, GROUPS, spans, timeline, type Event, type Group } from '../events.ts'
import { useHere } from '../pages.ts'
import { Button, Page, Panel, State, Tabs, Waiting } from '../parts.tsx'
import { useAsk, useBoard } from '../state.ts'
import type { Happened, Past } from '../types.ts'

/** The journal does not go back further than this. */
const DAYS = 60
const time = new Intl.DateTimeFormat('tr-TR', { hour: '2-digit', minute: '2-digit', second: '2-digit' })
const clock = new Intl.DateTimeFormat('tr-TR', { hour: '2-digit', minute: '2-digit' })
/** Each answer brings new ones; this stays. */
const keyOf = (e: Event) => `${e.at} ${e.text}`

export function Events() {
  const [ago, setAgo] = useState(0)
  const [group, setGroup] = useState<Group | 'all'>('all')
  const [near, setNear] = useState('')
  const { from, to } = dayOf(ago)
  const { data, error, again, busy } = useAsk<Happened>('events.get', { from, to }, ago ? {} : { every: 30_000 })
  const past = useAsk<Past[]>('packages.history').data
  const names = useBoard((s) => s.names)
  const all = useMemo(() => (data ? timeline(data, past ?? [], names, from, to) : []), [data, past, names, from, to])
  const shown = group === 'all' ? all : all.filter((e) => e.group === group)
  const turn = (by: number) => {
    setAgo(ago + by)
    setNear('')
  }
  const reach = (e: Event | undefined) => {
    setNear(e ? keyOf(e) : '')
    if (e) document.getElementById(`event-${shown.indexOf(e)}`)?.scrollIntoView({ block: 'center', behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' })
  }
  return (
    <Page
      title="Olaylar"
      note="Tahtanın açılıp kapanması, oturumlar, takılan aygıtlar, kesintiler ve buradan yapılanlar"
      actions={(
        <div className="y-day">
          <Button icon="onceki" aria-label="Önceki gün" title="Önceki gün" disabled={ago >= DAYS} onClick={() => turn(1)} />
          <strong aria-live="polite">{dayName(ago)}</strong>
          <Button icon="sonraki" aria-label="Sonraki gün" title="Sonraki gün" disabled={!ago} onClick={() => turn(-1)} />
        </div>
      )}
    >
      {!data ? <Waiting error={error} again={again} text="Tahtanın kayıtları okunuyor" /> : (
        <div className="y-stack">
          <Strip of={data} all={shown} from={from} to={to} near={near} reach={reach} />
          <Panel title={busy ? 'Okunuyor' : `${shown.length} olay`} side={<Tabs now={group} choose={(g) => { setGroup(g); setNear('') }} tabs={GROUPS} />}>
            {!shown.length ? (
              <State icon="gecmis" title={group === 'all' ? (ago ? 'Bu güne ait kayıt yok' : 'Bugün henüz kayıt yok') : 'Bu türde bir olay yok'} text={group === 'all' ? (ago ? 'Tahta o gün kapalıymış ya da eski kayıtlar silinmiş.' : 'Bugün kaydedilen bir olay olunca burada görünür.') : 'Öteki türlere ya da başka bir güne bakın.'} />
            ) : (
              <ol className="y-events">
                {shown.map((e, i) => <Line key={keyOf(e)} id={`event-${i}`} of={e} near={keyOf(e) === near} />)}
              </ol>
            )}
            {data.more && <p className="y-note y-note--last">O gün çok olay olmuş; en yeni 500 kayıt gösteriliyor.</p>}
          </Panel>
        </div>
      )}
    </Page>
  )
}

function Line({ of, id, near = false }: { of: Event; id?: string; near?: boolean }) {
  return (
    <li id={id} className={[of.tone && `is-${of.tone}`, near && 'is-near'].filter(Boolean).join(' ')}>
      <time>{time.format(of.at * 1000)}</time>
      <Icon name={of.icon} size={18} />
      <span>{of.text}{of.count && <b> {of.count} kez</b>}</span>
      {of.raw && <code>{of.raw}</code>}
    </li>
  )
}

/** The day from midnight to midnight: lit while the board was on, with a mark for each event. */
function Strip({ of, all, from, to, near, reach }: { of: Happened; all: Event[]; from: number; to: number; near: string; reach: (e: Event | undefined) => void }) {
  const [over, setOver] = useState<number | null>(null)
  const part = (at: number) => (at - from) / (to - from)
  const at = (e: TargetedMouseEvent<HTMLDivElement>) => {
    const box = e.currentTarget.getBoundingClientRect()
    return from + ((e.clientX - box.left) / box.width) * (to - from)
  }
  const nearest = (when: number) => all.reduce<Event | undefined>((best, e) => (!best || Math.abs(e.at - when) < Math.abs(best.at - when) ? e : best), undefined)
  const close = over === null ? undefined : nearest(over)
  // Half an hour around the pointer.
  const said = close && over !== null && Math.abs(close.at - over) < 1800 ? close : undefined
  return (
    <section className="y-strip" aria-hidden>
      <div className="y-strip__day" onMouseMove={(e) => setOver(at(e))} onMouseLeave={() => setOver(null)} onClick={(e) => reach(nearest(at(e)))}>
        {spans(of, from, to).map(({ left, width }) => <i key={left} className="y-strip__on" style={{ left: `${left * 100}%`, width: `${width * 100}%` }} />)}
        {all.map((e) => <i key={keyOf(e)} className={['y-strip__mark', e.tone && `is-${e.tone}`, (keyOf(e) === near || e === said) && 'is-near'].filter(Boolean).join(' ')} style={{ left: `${part(e.at) * 100}%` }} />)}
        {over !== null && <i className="y-strip__cross" style={{ left: `${part(over) * 100}%` }} />}
      </div>
      <div className="y-strip__hours">{[0, 3, 6, 9, 12, 15, 18, 21, 24].map((h) => <span key={h}>{String(h).padStart(2, '0')}</span>)}</div>
      <p>{over === null ? 'Açık renkli yerlerde tahta açıktı. Bir işarete basınca o olaya gidilir.' : said ? `${clock.format(said.at * 1000)}  ${said.text}` : clock.format(over * 1000)}</p>
    </section>
  )
}

/** The last few of today, for the first page. */
export function Recent() {
  const { go } = useHere()
  const { from, to } = dayOf(0)
  const { data } = useAsk<Happened>('events.get', { from, to }, { every: 60_000 })
  // An older board has none.
  if (!data) return null
  const last = timeline(data, [], {}, from, to).slice(0, 5)
  return (
    <Panel title="Son olaylar" side={<button type="button" className="y-link" onClick={() => go('events')}>Hepsi</button>}>
      {last.length ? <ol className="y-events">{last.map((e) => <Line key={keyOf(e)} of={e} />)}</ol> : <p className="y-note y-note--last">Bugün kayda değer bir şey olmadı.</p>}
    </Panel>
  )
}
