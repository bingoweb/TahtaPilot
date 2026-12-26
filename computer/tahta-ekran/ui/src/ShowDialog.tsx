// What those in the room are to see: a message, or a page of the internet.
import { useLayoutEffect, useRef, useState } from 'preact/hooks'
import { ask } from './bridge.ts'
import { address } from './commands.ts'
import type { Shown } from './pages.ts'
import { Button, Switch, Tabs } from './parts.tsx'
import { attempt, useBoard } from './state.ts'

const LONGEST = 300

/** `to`: several boards instead of the window's own; each says itself when it can show nothing. */
export type To = { count: number; send: (what: 'show.message' | 'show.page', given: object) => void }

export function ShowDialog({ first, close, to }: { first: Shown; close: () => void; to?: To }) {
  const dialog = useRef<HTMLDialogElement>(null)
  const field = useRef<HTMLTextAreaElement & HTMLInputElement>(null)
  const [what, setWhat] = useState(first.what)
  const [texts, setTexts] = useState({ message: '', page: '', [first.what]: first.text })
  const [stays, setStays] = useState(false)
  const [busy, setBusy] = useState(false)
  // A board that is too busy to say how it is refuses by itself when it is locked.
  const unlocked = useBoard((s) => s.status?.desktop.state === 'open' || s.status?.desktop.state === 'unknown')
  const open = to !== undefined || unlocked
  useLayoutEffect(() => dialog.current?.showModal(), [])
  useLayoutEffect(() => field.current?.focus(), [what])
  const text = texts[what].replaceAll('\t', ' ').trim()
  const long = [...text].length > LONGEST
  const page = address(text)
  const fits = what === 'message' ? text !== '' && !long : page !== null
  const write = (text: string) => setTexts({ ...texts, [what]: text })
  const send = async () => {
    if (!fits || !open || busy) return
    if (to) {
      dialog.current?.close()
      if (what === 'message') to.send('show.message', { text, stays })
      else to.send('show.page', { address: page })
      return
    }
    setBusy(true)
    const done = what === 'message'
      ? await attempt(ask('show.message', { text, stays }), 'Mesaj tahtada gösterildi.')
      : await attempt(ask('show.page', { address: page }), 'Sayfa tahtada açılıyor.')
    setBusy(false)
    if (done !== undefined) dialog.current?.close()
  }
  return (
    <dialog ref={dialog} className="y-dialog" aria-labelledby="show" onClose={close}>
      <form onSubmit={(e) => {
        e.preventDefault()
        void send()
      }}>
        <h2 id="show">{to ? `${to.count} tahtada göster` : 'Tahtada göster'}</h2>
        <div className="y-dialog__body y-show">
          <Tabs now={what} choose={setWhat} tabs={[['message', 'Mesaj'], ['page', 'Web sayfası']]} />
          {what === 'message' ? (
            <>
              <textarea
                ref={field} className="y-show__text" rows={4} maxLength={LONGEST} value={texts.message} placeholder="Örneğin: Defterlerinizi hazırlayın." aria-label="Mesaj"
                onInput={(e) => write(e.currentTarget.value)}
                onKeyDown={(e) => {
                  if (e.key !== 'Enter' || e.shiftKey) return
                  e.preventDefault()
                  if (!e.repeat) void send()
                }}
              />
              <Switch on={stays} label="Tahtada kapatılana kadar kalsın" onChange={setStays} />
              <p className="y-muted">{long ? `Mesaj en çok ${LONGEST} karakter olabilir; şimdi ${[...text].length}.` : 'Mesaj, tahtanın sağ üst köşesinde bildirim olarak çıkar.'}</p>
            </>
          ) : (
            <>
              <input ref={field} className="y-field" value={texts.page} placeholder="eba.gov.tr" aria-label="Web adresi" spellcheck={false} autocomplete="off" onInput={(e) => write(e.currentTarget.value)} />
              <p className="y-muted">{text && !page ? 'Bu bir web adresi değil.' : 'Sayfa, tahtanın varsayılan tarayıcısında açılır.'}</p>
            </>
          )}
          {!open && <p className="y-wrong">Tahtanın ekranı kilitli ya da oturum kapalı; şu anda bir şey gösterilemez.</p>}
        </div>
        <div className="y-dialog__foot">
          <Button onClick={() => dialog.current?.close()}>Vazgeç</Button>
          <Button type="submit" kind="main" disabled={!fits || !open || busy}>{what === 'message' ? 'Göster' : 'Aç'}</Button>
        </div>
      </form>
    </dialog>
  )
}
