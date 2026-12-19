// What was thrown away at the board: put back, or gone for good one by one.
import { useState } from 'preact/hooks'
import { Icon } from '@tahtapilot/assets/preact'
import { ask } from '../bridge.ts'
import { kind, shortfall } from '../files.ts'
import { Button, State, Waiting } from '../parts.tsx'
import { attempt, confirm, say, useAsk } from '../state.ts'
import { date, quoted, size } from '../text.ts'
import type { Done, Trashed } from '../types.ts'

// With its time: another thing can have the same name in the bin later.
const key = (t: Trashed) => `${t.bin}/${t.id}/${t.when}`

export function Trash({ go }: { go: (path: string) => void }) {
  const trash = useAsk<Trashed[]>('trash.list', {}, { every: 10_000 })
  const [marked, setMarked] = useState<ReadonlySet<string>>(new Set())
  const rows = (trash.data ?? []).toSorted((a, b) => b.when.localeCompare(a.when))
  const chosen = rows.filter((t) => marked.has(key(t)))
  const mark = (t: Trashed) =>
    setMarked((now) => {
      const next = new Set(now)
      if (!next.delete(key(t))) next.add(key(t))
      return next
    })
  const work = async (what: 'restore' | 'delete', text: string) => {
    const items = chosen.map(({ bin, id, when }) => ({ bin, id, when }))
    const done = await attempt(ask<Done>(`trash.${what}`, { items }))
    if (done) {
      const short = shortfall(done)
      if (short) say(short, 'failed')
      else say(text)
    }
    trash.again()
  }
  const what = quoted(chosen.map((t) => t.name))
  const remove = async () => {
    const list = chosen.slice(0, 8).map((t) => t.name)
    if (chosen.length > 8) list.push(`ve ${chosen.length - 8} öğe daha`)
    const yes = await confirm({ title: 'Kalıcı olarak silinsin mi?', text: `${what} tahtadan tümüyle silinir. Bu işlem geri alınamaz.`, list: chosen.length > 1 ? list : [], yes: 'Kalıcı olarak sil', danger: true })
    if (yes) await work('delete', `${what} kalıcı olarak silindi.`)
  }
  return (
    <div className="y-folder">
      <div className="y-way"><strong className="y-way__title">Çöp kutusu</strong></div>
      <div className="y-tools" role="toolbar" aria-label="Çöp kutusu işlemleri">
        <Button kind="main" icon="geri-koy" disabled={!chosen.length} onClick={() => void work('restore', `${what} eski yerine kondu.`)}>Geri koy</Button>
        <Button kind="danger" icon="cop" disabled={!chosen.length} onClick={() => void remove()}>Kalıcı olarak sil</Button>
      </div>
      <div className="y-list y-list--trash" role="grid" aria-label="Çöp kutusu" aria-multiselectable>
        <div className="y-list__head" role="row"><span /><span>Ad</span><span>Eski yeri</span><span>Boyut</span><span>Silinme</span></div>
        {!trash.data ? <Waiting error={trash.error} again={trash.again} />
        : !rows.length ? <State icon="cop" title="Çöp kutusu boş" />
        : rows.map((t) => (
          <div key={key(t)} role="row" className="y-row" aria-selected={marked.has(key(t))} onClick={() => mark(t)}>
            <input type="checkbox" checked={marked.has(key(t))} aria-label={`${t.name} seç`} onClick={(e) => e.stopPropagation()} onChange={() => mark(t)} />
            <span className="y-row__name"><Icon name={kind(t).icon} size={20} className={t.folder ? 'is-folder' : 'is-file'} /><span title={t.name}>{t.name}</span></span>
            <button type="button" className="y-link" title={t.from} onClick={(e) => { e.stopPropagation(); go(t.from) }}>{t.from}</button>
            <span className="y-row__size">{size(t.size)}</span>
            <span className="y-muted">{t.when ? date(new Date(t.when)) : ''}</span>
          </div>
        ))}
      </div>
      <footer className="y-foot">{chosen.length ? `${chosen.length} öğe seçildi` : `${rows.length} öğe`}</footer>
    </div>
  )
}
