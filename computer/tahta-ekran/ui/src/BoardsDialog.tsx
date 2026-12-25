// The boards this computer manages: which one the window is for, and one that
// has just been installed made ready (ADR 0023, point 15).
import { useEffect, useLayoutEffect, useRef, useState } from 'preact/hooks'
import { Icon } from '@tahtapilot/assets/preact'
import { ask, tell } from './bridge.ts'
import { boardFacts, boardsToAsk, orderNewBoards, raised, recent } from './boards.ts'
import { Button } from './parts.tsx'
import { confirm, say, useBoard } from './state.ts'
import { date, why } from './text.ts'
import type { BoardFacts, BoardName, NewBoard } from './types.ts'

export const LONGEST_BOARD = 40

export function BoardsDialog({ close }: { close: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null)
  const now = useBoard((s) => s.pc.board.id)
  const boards = useBoard((s) => s.pc.boards)
  const known = useRef(boards)
  known.current = boards
  const [found, setFound] = useState<NewBoard[]>()
  const [error, setErrorState] = useState('')
  const [looking, setLooking] = useState(false)
  const [facts, setFacts] = useState<Record<string, BoardFacts>>({})
  const [showing, setShowing] = useState<string[]>([])
  const [shown, setShown] = useState('')
  const asked = useRef(new Set<string>())
  const setError = (message: string) => {
    setErrorState(message)
    if (message) setShown('')
  }
  // The window knows it: it goes on when this dialog is closed.
  const adding = useBoard((s) => s.pc.adding)
  const look = async (pressed = true) => {
    setLooking(true)
    // By itself it takes no one's message away.
    if (pressed) { setError(''); setShown('') }
    try {
      const list = await ask<NewBoard[]>('pc.boards.find', {}, false, 120_000)
      setFound(list)
      for (const board of boardsToAsk(list, known.current.map((b) => b.id), asked.current)) {
        asked.current.add(board.id)
        void ask<BoardFacts>('pc.boards.who', { id: board.id }, false, 100_000)
          .then((value) => setFacts((old) => ({ ...old, [board.id]: value })))
          .catch(() => { asked.current.delete(board.id) })
      }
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
  const show = async (id: string) => {
    setError('')
    setShown('')
    setShowing((old) => [...old, id])
    try {
      await ask('pc.boards.show', { id }, true, 100_000)
      setShown(id.slice(0, 8))
    } catch (e) {
      setError(why(e))
    } finally {
      setShowing((old) => old.filter((value) => value !== id))
    }
  }
  const open = (id: string) => {
    // Closed first: a transfer or a recording may ask for a second try, and says so on the page.
    dialog.current?.close()
    tell('boards.open', { id })
  }
  const change = async (what: 'remove' | 'order', given: object) => {
    setError('')
    try {
      await ask(`pc.boards.${what}`, given, true, 20_000)
    } catch (e) {
      setError(why(e))
    }
  }
  const remove = async ({ id, name }: BoardName) => {
    const yes = await confirm({ title: `“${name}” listeden çıkarılsın mı?`, text: 'Tahtadaki TahtaPilot ve dosyalar yerinde kalır. Tahta açıksa “Yeni tahtalar” altında yeniden görünür ve istediğinizde eklenebilir.', yes: 'Listeden çıkar' })
    if (yes) await change('remove', { id })
  }
  const waking = useBoard((s) => s.pc.waking)
  const wake = async ({ id, name }: BoardName) => {
    setError('')
    try {
      await ask('pc.boards.wake', { id }, true, 270_000)
      say(`“${name}” açıldı.`)
    } catch (e) {
      if (dialog.current) setError(`“${name}” açılamadı. ${why(e)}`)
      else say(`“${name}” açılamadı. ${why(e)}`, 'failed')
    }
  }
  // Also when another opening of this dialog asked for it.
  const called = useRef(waking.length)
  useEffect(() => {
    if (waking.length < called.current) void look(false)
    called.current = waking.length
  }, [waking.length])
  const asleep = boards.filter((b) => waking.includes(b.id))
  const unknown = found?.filter((f) => !boards.some((b) => b.id === f.id))
  const fresh = unknown && orderNewBoards(recent(unknown, Date.now() / 1000))
  const away = unknown && fresh ? unknown.length - fresh.length : 0
  return (
    <dialog ref={dialog} className="y-dialog y-boards" aria-labelledby="boards" onClose={close}>
      <h2 id="boards">Tahtalar</h2>
      <div className="y-dialog__body">
        <ul className="y-boards__list">
          {boards.map((b, i) => <Known key={b.id} board={b} raise={i > 0 ? () => void change('order', { ids: raised(boards.map((one) => one.id), b.id) }) : undefined} remove={b.id && b.id !== now ? () => void remove(b) : undefined} now={b.id === now} online={found?.find((f) => f.id === b.id)?.online} waking={waking.includes(b.id)} busy={adding !== ''} open={() => open(b.id)} wake={() => void wake(b)} failed={setError} />)}
        </ul>
        {boards.length > 1 && <p className="y-muted">Program ilk sıradaki tahtayla açılır.</p>}
        {asleep.length > 0 && (
          <p className="y-muted" role="status">
            Açılma isteği gönderiliyor. Tahtanın açılıp bağlanması birkaç dakika sürebilir; bu kutuyu kapatabilirsiniz.
            {asleep.some((b) => b.usb) && ' Ağ kablosu USB dönüştürücüye takılı tahta kapalıyken uyanmayabilir.'}
          </p>
        )}
        <div className="y-boards__new">
          <h3>Yeni tahtalar</h3>
          <Button icon="guncelleme" disabled={looking || adding !== ''} onClick={() => void look()}>{looking ? 'Aranıyor' : 'Yeniden ara'}</Button>
        </div>
        {fresh?.length === 0 && away === 0 && !looking && <p className="y-muted">Eklenmemiş tahta yok. TahtaPilot’u kurduğunuz tahta, internete bağlanınca burada görünür.</p>}
        {!!fresh?.length && (
          <ul className="y-boards__list">
            {fresh.map((f) => <Fresh key={f.id} board={f} facts={facts[f.id]} showing={showing.includes(f.id)} show={() => void show(f.id)} adding={adding === f.id} busy={adding !== ''} add={(name) => void add(f.id, name)} />)}
          </ul>
        )}
        {away > 0 && <p className="y-muted">30 günden uzun süredir bağlanmayan {away} tahta gösterilmiyor.</p>}
        {shown && <p role="status">{shown} kodu tahtanın ekranında gösterildi.</p>}
        {adding && <p className="y-muted" role="status">Tahta hazırlanıyor. Gerekli programlar indiği için birkaç dakika sürebilir. Bu kutuyu kapatabilirsiniz; program açık kalsın.</p>}
        {error && <p className="y-wrong" role="alert">{error}</p>}
      </div>
      <div className="y-dialog__foot">
        <Button onClick={() => dialog.current?.close()}>Kapat</Button>
      </div>
    </dialog>
  )
}

function Known({ board, raise, remove, now, online, waking, busy, open, wake, failed }: { board: BoardName; raise: (() => void) | undefined; remove: (() => void) | undefined; now: boolean; online: boolean | undefined; waking: boolean; busy: boolean; open: () => void; wake: () => void; failed: (why: string) => void }) {
  const [typed, setTyped] = useState<string | null>(null)
  const field = useRef<HTMLInputElement>(null)
  useLayoutEffect(() => field.current?.select(), [typed === null])
  const save = async () => {
    const name = typed?.trim()
    if (!name) return
    failed('')
    try {
      if (name !== board.name) await ask('pc.boards.name', { id: board.id, name }, true, 20_000)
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
  const about = [now && 'Bu pencerenin tahtası', online === true && 'Çevrimiçi', online === false && 'Kapalı ya da internete bağlı değil', online === false && !board.wakes && 'Uzaktan açılması için kayıtlı ağ kartı yok'].filter(Boolean).join(' · ')
  return (
    <li>
      <Icon name="tahta" size={20} />
      <p><strong>{board.name}</strong>{about && <small>{about}</small>}</p>
      {board.wakes && (online === false || waking) && <Button icon="guc" disabled={waking} onClick={wake}>{waking ? 'Açılıyor' : 'Tahtayı aç'}</Button>}
      <Button icon="duzenle" aria-label={`${board.name}: adını değiştir`} title="Adını değiştir" onClick={() => setTyped(board.name)} />
      {raise && <Button icon="yukari" aria-label={`${board.name}: yukarı taşı`} title="Yukarı taşı" onClick={raise} />}
      {remove && <Button icon="cop" aria-label={`${board.name}: listeden çıkar`} title="Listeden çıkar" onClick={remove} />}
      {!now && <Button kind="main" disabled={busy} onClick={open}>Bu tahtaya geç</Button>}
    </li>
  )
}

function Fresh({ board, facts, showing, show, adding, busy, add }: { board: NewBoard; facts?: BoardFacts; showing: boolean; show: () => void; adding: boolean; busy: boolean; add: (name: string) => void }) {
  const [name, setName] = useState('')
  const seen = board.online ? 'Çevrimiçi' : board.seen ? `Çevrimdışı, son görülme: ${date(new Date(board.seen * 1000))}` : 'Çevrimdışı'
  return (
    <li>
      <form onSubmit={(e) => { e.preventDefault(); if (name.trim() && board.online && !busy) add(name.trim()) }}>
        <p><strong>{board.id.slice(0, 8)}</strong><small>{seen}{board.version && `, sürüm ${board.version}`}</small>{facts && <small className="y-boards__facts">{boardFacts(facts).join(' · ')}</small>}</p>
        {board.online && <Button icon="mesaj" disabled={showing} onClick={show}>{showing ? 'Gösteriliyor' : 'Ekranda göster'}</Button>}
        <input className="y-field" value={name} maxLength={LONGEST_BOARD} disabled={!board.online || busy} placeholder="Örneğin: 3-B sınıfı" aria-label="Tahtaya verilecek ad" spellcheck={false} autocomplete="off" onInput={(e) => setName(e.currentTarget.value)} />
        <Button type="submit" kind="main" disabled={!name.trim() || !board.online || busy}>{adding ? 'Ekleniyor' : 'Ekle'}</Button>
      </form>
    </li>
  )
}
