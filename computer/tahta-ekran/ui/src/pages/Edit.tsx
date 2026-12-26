// A text of the board, changed in place.
import { useEffect, useRef, useState } from 'preact/hooks'
import { ask } from '../bridge.ts'
import { nameOf } from '../files.ts'
import { Button, Waiting } from '../parts.tsx'
import { attempt, confirm, useAsk } from '../state.ts'
import type { Text } from '../types.ts'

export function Edit({ path, close }: { path: string; close: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null)
  const { data, error, again } = useAsk<Text>('files.text', { path })
  // Read anew when the connection comes back; what is being written stays.
  const [first, setFirst] = useState<Text>()
  const [text, setText] = useState('')
  const [busy, setBusy] = useState(false)
  useEffect(() => dialog.current?.showModal(), [])
  useEffect(() => {
    if (!data || first) return
    setFirst(data)
    setText(plain(data.text))
  }, [data, first])
  const changed = !!first && text !== plain(first.text)
  /** Asks, and goes back to where the person was writing. */
  const sure = async (question: Parameters<typeof confirm>[0]) => {
    const before = document.activeElement
    // Its text was read when it was opened, and the board refuses it when the file is another by now.
    const yes = await confirm({ ...question, apart: true })
    if (before instanceof HTMLElement) before.focus()
    return yes
  }

  const save = async () => {
    if (!first || !changed || busy) return
    const yes = !first.system || (await sure({ title: 'Sistem dosyası', text: `“${first.path}” tahtanın çalışması için gereken bir dosya olabilir. Yanlış bir değişiklik tahtanın açılmamasına neden olabilir.`, yes: 'Yine de kaydet', danger: true }))
    if (!yes) return
    setBusy(true)
    // A text from Windows keeps its line ends.
    const whole = first.text.includes('\r\n') ? text.replaceAll('\n', '\r\n') : text
    const done = await attempt(ask<{ stamp: string }>('files.write', { path: first.path, text: whole, stamp: first.stamp, system: first.system }), `“${nameOf(first.path)}” kaydedildi.`)
    if (done) setFirst({ ...first, text: whole, stamp: done.stamp })
    setBusy(false)
    // The button that was pressed goes dead and would take the keyboard with it.
    dialog.current?.querySelector('textarea')?.focus()
  }
  const leave = async () => {
    if (changed && !(await sure({ title: 'Kaydedilmeden kapatılsın mı?', text: 'Yaptığınız değişiklikler kaybolur.', yes: 'Kaydetmeden kapat', danger: true }))) return
    close()
  }
  return (
    <dialog
      ref={dialog}
      className="y-dialog y-edit"
      // Else one Escape in the question above can close this too, and what was written with it.
      closedby="none"
      tabIndex={-1}
      aria-label={`${nameOf(path)} düzenleniyor`}
      onCancel={(e) => { e.preventDefault(); void leave() }}
      onKeyDown={(e) => {
        e.stopPropagation()
        if (e.key === 'Escape') { e.preventDefault(); void leave() }
        if (e.ctrlKey && e.key.toLowerCase() === 's') { e.preventDefault(); void save() }
      }}
    >
      <h2>{nameOf(path)}{changed && ' *'}</h2>
      <div className="y-dialog__body">
        {first
          ? <textarea className="y-edit__text" value={text} readOnly={busy} spellcheck={false} aria-label="Metin" onInput={(e) => setText(e.currentTarget.value)} />
          : <Waiting error={error} again={again} text="Metin alınıyor" />}
      </div>
      <div className="y-dialog__foot">
        <span className="y-muted y-edit__path">{first?.path ?? path}</span>
        <Button onClick={() => void leave()}>Kapat</Button>
        <Button kind="main" disabled={!changed || busy} onClick={() => void save()}>Kaydet</Button>
      </div>
    </dialog>
  )
}

/** As a text field gives it back. */
const plain = (text: string) => text.replaceAll(/\r\n?/g, '\n')
