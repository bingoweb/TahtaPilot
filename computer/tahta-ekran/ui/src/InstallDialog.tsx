// The programs the chosen boards can install, each once.
import { useLayoutEffect, useMemo, useRef, useState } from 'preact/hooks'
import { useAnswers } from './answers.ts'
import { aimOf, offersOf, type Aim, type Offered } from './others.ts'
import { Button, Search } from './parts.tsx'
import { fold } from './text.ts'
import type { BoardName, Offer } from './types.ts'

export function InstallDialog({ boards, windows, own, close, pick }: { boards: BoardName[]; /** Those of them that run Windows. */ windows: string[]; own: string; close: () => void; pick: (offer: Offered, aim: Aim) => void }) {
  const dialog = useRef<HTMLDialogElement>(null)
  const { asked, had, not, waiting } = useAnswers<Offer[]>(boards, own, 'packages.store')
  const [filter, setFilter] = useState('')
  useLayoutEffect(() => dialog.current?.showModal(), [])
  const all = useMemo(() => (waiting ? [] : offersOf(had.map(({ id, got }) => ({ id, offers: got, windows: windows.includes(id) })))), [had, waiting])
  const wanted = fold(filter.trim())
  const seen = all.filter((o) => fold(`${o.name} ${Object.values(o.packages).join(' ')} ${o.kind}`).includes(wanted))
  const choose = (offer: Offered) => {
    dialog.current?.close()
    pick(offer, aimOf(offer, asked, had.map((h) => h.id)))
  }
  const count = (o: Offered) => Object.keys(o.packages).length
  const about = (o: Offered) => [
    o.kind,
    count(o) < had.length && `${count(o)} / ${had.length} tahtanın listesinde`,
    o.installed.length > 0 && `${o.installed.length} / ${had.length} tahtada kurulu`,
  ].filter(Boolean).join(' · ')
  return (
    <dialog ref={dialog} className="y-dialog y-boards" aria-labelledby="install" onClose={close}>
      <h2 id="install">{asked.length} tahtaya program kur</h2>
      {!waiting && all.length > 0 && <div className="y-copy__said"><Search value={filter} onChange={setFilter} label="Program ara" /></div>}
      <div className="y-dialog__body">
        {waiting && <p className="y-muted" role="status">Tahtaların program listeleri alınıyor. Bu iki dakikayı bulabilir.</p>}
        {!waiting && seen.length > 0 && (
          <ul className="y-boards__list y-install">
            {seen.map((o) => (
              <li key={Object.values(o.packages)[0]}>
                <p><strong>{o.name}</strong><small>{about(o)}</small></p>
                <Button disabled={o.installed.length === count(o)} aria-label={`${o.name} programını kur`} onClick={() => choose(o)}>Kur</Button>
              </li>
            ))}
          </ul>
        )}
        {!waiting && had.length > 0 && !seen.length && <p className="y-muted">{all.length ? 'Eşleşen program yok.' : 'Kurulabilecek program bulunamadı.'}</p>}
      </div>
      <div className="y-copy__said">{not.map(({ text }) => <p key={text} className="y-wrong">{text}</p>)}</div>
      <div className="y-dialog__foot"><Button onClick={() => dialog.current?.close()}>Vazgeç</Button></div>
    </dialog>
  )
}
