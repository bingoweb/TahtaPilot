// The board's journal: newest first, growing by itself.
import { useEffect, useRef, useState } from 'preact/hooks'
import { ask } from '../bridge.ts'
import { Button, Page, Search, State, Switch, Waiting } from '../parts.tsx'
import { attempt, keeping, recall, unseen, useConnected } from '../state.ts'
import { moment, why } from '../text.ts'
import type { LogLine, LogPage } from '../types.ts'

const KEPT = 3000
const LEVELS = ['acil', 'acil', 'kritik', 'hata', 'uyarı']

export function Logs({ unit, forget }: { unit: string; forget: () => void }) {
  const connected = useConnected()
  const [level, setLevel] = useState('7')
  const [boot, setBoot] = useState('0')
  const [typed, setTyped] = useState('')
  const [find, setFind] = useState('')
  const [live, setLive] = useState(true)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [turn, setTurn] = useState(0)
  useEffect(() => {
    const timer = setTimeout(() => setFind(typed.trim()), 500)
    return () => clearTimeout(timer)
  }, [typed])

  const query = JSON.stringify({ unit, find, level: Number(level), ...(boot && { boot: Number(boot) }) })
  const [first] = useState(() => recall<LogPage>(query)?.data)
  const [rows, setRows] = useState(first?.rows)
  const [more, setMore] = useState(first?.more ?? false)
  const now = useRef(query)
  now.current = query
  /** Where the journal ended when nothing was found. */
  const tail = useRef<string>(undefined)
  const newest = useRef<string>(undefined)
  newest.current = rows?.[0]?.cursor ?? tail.current
  /** Grows with what was asked for. */
  const most = useRef(KEPT)

  useEffect(() => {
    const held = recall<LogPage>(query)?.data
    setRows(held?.rows)
    setMore(held?.more ?? false)
    setError('')
    most.current = KEPT
    if (!connected) return
    let here = true
    const keep = keeping('logs.read', query)
    ask<LogPage>('logs.read', JSON.parse(query) as object, false).then(
      (page) => {
        keep({ data: page, at: Date.now() })
        if (!here) return
        tail.current = page.tail ?? undefined
        setRows(page.rows)
        setMore(page.more)
      },
      (e: unknown) => {
        if (!here) return
        setRows(undefined)
        setError(why(e))
      },
    )
    return () => {
      here = false
    }
  }, [query, connected, turn])

  const loaded = rows !== undefined
  const length = useRef(0)
  length.current = rows?.length ?? 0
  // An earlier start of the board writes nothing more.
  const grows = boot !== '-1'
  useEffect(() => {
    if (!live || !grows || !loaded || !connected) return
    let here = true
    let timer: ReturnType<typeof setTimeout>
    const look = async () => {
      let wait = 2500
      if (unseen()) {
        timer = setTimeout(() => void look(), wait)
        return
      }
      try {
        const after = newest.current
        const page = await ask<LogPage>('logs.read', { ...(JSON.parse(query) as object), ...(after && { after }) }, false)
        if (!here) return
        if (page.rows.length) {
          setRows((old) => [...page.rows, ...(after ? old ?? [] : [])].slice(0, most.current))
          // What was cut off can be asked for again.
          if (length.current + page.rows.length > most.current) setMore(true)
        }
        // Many came at once: the rest at once too.
        if (after && page.more) wait = 0
      } catch {
        // The next try may do; the connection's state stands at the side.
      }
      if (here) timer = setTimeout(() => void look(), wait)
    }
    timer = setTimeout(() => void look(), 2500)
    return () => {
      here = false
      clearTimeout(timer)
    }
  }, [live, grows, loaded, connected, query])

  const older = async () => {
    const before = rows?.at(-1)?.cursor
    setBusy(true)
    const page = await attempt(ask<LogPage>('logs.read', { ...(JSON.parse(query) as object), before }, false))
    setBusy(false)
    if (!page || now.current !== query) return
    most.current = Math.max(KEPT, length.current + page.rows.length + KEPT)
    // Only right below the one it was asked for.
    setRows((old) => (old && old.at(-1)?.cursor === before ? [...old, ...page.rows] : old))
    setMore(page.more)
  }
  return (
    <Page title="Günlükler" note="Tahtanın ve programların tuttuğu kayıtlar, en yenisi üstte" actions={<Search value={typed} onChange={setTyped} label="Kayıtlarda ara" />}>
      <div className="y-bar">
        <div className="y-acts">
          <select className="y-field" aria-label="Önem" value={level} onChange={(e) => setLevel(e.currentTarget.value)}>
            <option value="7">Bütün kayıtlar</option>
            <option value="4">Uyarılar ve hatalar</option>
            <option value="3">Yalnız hatalar</option>
          </select>
          <select className="y-field" aria-label="Zaman" value={boot} onChange={(e) => setBoot(e.currentTarget.value)}>
            <option value="0">Bu açılış</option>
            <option value="-1">Önceki açılış</option>
            <option value="">Hepsi</option>
          </select>
          {unit && <span className="y-chip">{unit}<button type="button" aria-label="Bütün hizmetleri göster" onClick={forget}>×</button></span>}
        </div>
        {grows && <Switch on={live} onChange={setLive} label="Canlı izle" />}
      </div>
      <section className="y-panel y-list-device" data-kind="gumus">
        <div className="y-panel__head y-list-head"><h2>Kayıtlar</h2>{rows && <span className="y-count">{rows.length}</span>}</div>
        {!rows ? <Waiting error={error} again={() => setTurn((n) => n + 1)} text="Kayıtlar alınıyor" />
        : !rows.length ? <State icon="arama" title="Eşleşen kayıt yok" />
        : (
          <>
            <ol className="y-log">
              {rows.map((r) => (
                <li key={r.cursor} className={r.level <= 3 ? 'is-red' : r.level === 4 ? 'is-amber' : undefined}>
                  <time>{r.at && moment(new Date(r.at))}</time>
                  <b>{r.who}</b>
                  <span>{r.level <= 4 && <em>{LEVELS[r.level]}</em>}{r.text || <i>Metni yok ya da gösterilemeyecek kadar uzun.</i>}</span>
                </li>
              ))}
            </ol>
            {more && <div className="y-last"><Button disabled={busy} onClick={() => void older()}>{busy ? 'Alınıyor' : 'Daha eski kayıtlar'}</Button></div>}
          </>
        )}
      </section>
    </Page>
  )
}
