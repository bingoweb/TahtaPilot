// The boards this computer manages: which one the window is for, and one that
// has just been installed made ready (ADR 0023, point 15).
import { useEffect, useLayoutEffect, useRef, useState } from 'preact/hooks'
import { Icon } from '@tahtapilot/assets/preact'
import { ask, tell } from './bridge.ts'
import { Button } from './parts.tsx'
import { say, useBoard } from './state.ts'
import { date, why } from './text.ts'
import type { BoardName, NewBoard } from './types.ts'

export const LONGEST_BOARD = 40

export function BoardsDialog({ close }: { close: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null)
  const now = useBoard((s) => s.pc.board.id)
  const boards = useBoard((s) => s.pc.boards)
  const [found, setFound] = useState<NewBoard[]>()
  const [error, setError] = useState('')
  const [looking, setLooking] = useState(false)
  // The window knows it: it goes on when this dialog is closed.
  const adding = useBoard((s) => s.pc.adding)
  const look = async () => {
    setLooking(true)
    setError('')
    try {
      setFound(await ask<NewBoard[]>('pc.boards.find', {}, false))
    } catch (e) {
      setError(why(e))
    }
    setLooking(false)
  }
  const add = async (id: string, name: string) => {
    setError('')
    try {
      await ask('pc.boards.add', { id, name })
      if (!dialog.current) say(`“${name}” eklendi.`)
    } catch (e) {
      if (dialog.current) setError(why(e))
      else say(`“${name}” eklenemedi. ${why(e)}`, 'failed')
    }
  }
  useLayoutEffect(() => dialog.current?.showModal(), [])
  useEffect(() => void look(), [])
  const open = (id: string) => {
    // Closed first: a transfer or a recording may ask for a second try, and says so on the page.
    dialog.current?.close()
    tell('boards.open', { id })
  }
  const fresh = found?.filter((f) => !boards.some((b) => b.id === f.id))
  return (
    <dialog ref={dialog} className="y-dialog y-boards" aria-labelledby="boards" onClose={close}>
      <h2 id="boards">Tahtalar</h2>
      <div className="y-dialog__body">
        <ul className="y-boards__list">
          {boards.map((b) => <Known key={b.id} board={b} now={b.id === now} busy={adding !== ''} open={() => open(b.id)} failed={setError} />)}
        </ul>
        <div className="y-boards__new">
          <h3>Yeni tahtalar</h3>
          <Button icon="guncelleme" disabled={looking || adding !== ''} onClick={() => void look()}>{looking ? 'Aranıyor' : 'Yeniden ara'}</Button>
        </div>
        {fresh?.length === 0 && !looking && <p className="y-muted">Eklenmemiş tahta yok. TahtaPilot’u kurduğunuz tahta, internete bağlanınca burada görünür.</p>}
        {!!fresh?.length && (
          <ul className="y-boards__list">
            {fresh.map((f) => <Fresh key={f.id} board={f} adding={adding === f.id} busy={adding !== ''} add={(name) => void add(f.id, name)} />)}
          </ul>
        )}
        {adding && <p className="y-muted" role="status">Tahta hazırlanıyor. Gerekli programlar indiği için birkaç dakika sürebilir. Bu kutuyu kapatabilirsiniz; program açık kalsın.</p>}
        {error && <p className="y-wrong" role="alert">{error}</p>}
      </div>
      <div className="y-dialog__foot">
        <Button onClick={() => dialog.current?.close()}>Kapat</Button>
      </div>
    </dialog>
  )
}

function Known({ board, now, busy, open, failed }: { board: BoardName; now: boolean; busy: boolean; open: () => void; failed: (why: string) => void }) {
  const [typed, setTyped] = useState<string | null>(null)
  const field = useRef<HTMLInputElement>(null)
  useLayoutEffect(() => field.current?.select(), [typed === null])
  const save = async () => {
    const name = typed?.trim()
    if (!name) return
    failed('')
    try {
      if (name !== board.name) await ask('pc.boards.name', { id: board.id, name })
      setTyped(null)
    } catch (e) {
      failed(why(e))
    }
  }
  if (typed !== null) {
    return (
      <li>
        <form onSubmit={(e) => { e.preventDefault(); void save() }}>
          <input ref={field} className="y-field" value={typed} maxLength={LONGEST_BOARD} aria-label="Tahtanın adı" spellcheck={false} autocomplete="off" onInput={(e) => setTyped(e.currentTarget.value)} />
          <Button type="submit" kind="main" disabled={!typed.trim()}>Kaydet</Button>
          <Button onClick={() => setTyped(null)}>Vazgeç</Button>
        </form>
      </li>
    )
  }
  return (
    <li>
      <Icon name="tahta" size={20} />
      <p><strong>{board.name}</strong>{now && <small>Bu pencerede açık</small>}</p>
      <Button icon="duzenle" aria-label={`${board.name}: adını değiştir`} title="Adını değiştir" onClick={() => setTyped(board.name)} />
      {!now && <Button kind="main" disabled={busy} onClick={open}>Bu tahtaya geç</Button>}
    </li>
  )
}

function Fresh({ board, adding, busy, add }: { board: NewBoard; adding: boolean; busy: boolean; add: (name: string) => void }) {
  const [name, setName] = useState('')
  const seen = board.online ? 'Çevrimiçi' : board.seen ? `Çevrimdışı, son görülme: ${date(new Date(board.seen * 1000))}` : 'Çevrimdışı'
  return (
    <li>
      <form onSubmit={(e) => { e.preventDefault(); if (name.trim() && board.online && !busy) add(name.trim()) }}>
        <p><strong>{board.id.slice(0, 8)}</strong><small>{seen}{board.version && `, sürüm ${board.version}`}</small></p>
        <input className="y-field" value={name} maxLength={LONGEST_BOARD} disabled={!board.online || busy} placeholder="Örneğin: 3-B sınıfı" aria-label="Tahtaya verilecek ad" spellcheck={false} autocomplete="off" onInput={(e) => setName(e.currentTarget.value)} />
        <Button type="submit" kind="main" disabled={!name.trim() || !board.online || busy}>{adding ? 'Ekleniyor' : 'Ekle'}</Button>
      </form>
    </li>
  )
}
