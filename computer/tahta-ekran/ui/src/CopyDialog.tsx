// This board's settings for others: which boards, and for scenes which ones.
import { useEffect, useLayoutEffect, useRef, useState } from 'preact/hooks'
import { ask } from './bridge.ts'
import { copyRules, copyScenes, copyTasks } from './copy.ts'
import { doOn, isBusy, lookAtAll, type Steps } from './others.ts'
import { Button, Ended } from './parts.tsx'
import { say, useBoard, useCan, useKept } from './state.ts'
import { why } from './text.ts'
import type { Scene, Tasks, Web } from './types.ts'

export type Copied = 'scenes' | 'tasks' | 'web'
const TITLES: Record<Copied, string> = { scenes: 'Senaryoları kopyala', tasks: 'Otomatik görevleri kopyala', web: 'Tarayıcı kurallarını kopyala' }
const NOTES: Record<Copied, string> = {
  scenes: 'Öteki tahtada aynı adlı senaryo varsa yerine bu geçer, geri kalanlara dokunulmaz. Senaryodaki program ya da dosya öteki tahtada yoksa o adım atlanır.',
  tasks: 'Seçili tahtalardaki gece temizliği, sabah hazırlığı ve akşam kapanması ayarları bu tahtadakilerle değiştirilir. Sabah açılacak program öteki tahtada yoksa açılmaz.',
  web: 'Seçili tahtalardaki tarayıcı kuralları bunlarla değiştirilir.',
}

/** The key that opens the dialog, only where there is another board. `off` says why it cannot be pressed now. */
export function CopyKey({ what, names, off }: { what: Copied; names?: string[]; off?: string | undefined }) {
  const [open, setOpen] = useState(false)
  const several = useBoard((s) => s.pc.boards.length > 1)
  // What this board can do is said with its first status.
  const known = useBoard((s) => s.status !== null)
  const why = off ?? (known ? undefined : 'Tahtanın durumu bekleniyor')
  if (!several) return null
  return (
    <>
      <Button icon="kopya" disabled={why !== undefined} title={why} onClick={() => setOpen(true)}>Başka tahtalara kopyala</Button>
      {open && <CopyDialog what={what} names={names ?? []} close={() => setOpen(false)} />}
    </>
  )
}

const SKIPPED = { state: 'failed', text: 'Önceki iş sürdüğü için yapılmadı.' } as const
const flip = (old: string[], one: string) => (old.includes(one) ? old.filter((o) => o !== one) : [...old, one])

function CopyDialog({ what, names, close }: { what: Copied; names: string[]; close: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null)
  const kept = useKept()
  const own = useBoard((s) => s.pc.board.id)
  const boards = useBoard((s) => s.pc.boards).filter((b) => b.id !== own)
  const can = useCan()
  const [scenes, setScenes] = useState(names.length === 1 ? names : [])
  const [marked, setMarked] = useState<string[]>([])
  const [stage, setStage] = useState<'choose' | 'read' | 'copy' | 'over'>('choose')
  const [error, setError] = useState('')
  const [end, setEnd] = useState('')
  /** Still at an earlier thing when this began: what comes of that is not of this. */
  const [skipped, setSkipped] = useState<string[]>([])
  // Only which are on: how they are is not asked.
  const look = () => void lookAtAll([], new AbortController().signal)
  useLayoutEffect(() => dialog.current?.showModal(), [])
  useEffect(look, [])
  const online = (id: string) => kept.found?.some((f) => f.id === id && f.online)
  const free = boards.filter((b) => !kept.wrong && online(b.id))
  const chosen = free.filter((b) => marked.includes(b.id))
  const choosing = stage === 'choose'
  const begun = stage === 'copy' || stage === 'over'
  // The key that was pressed is gone.
  useEffect(() => {
    if (begun) dialog.current?.querySelector<HTMLButtonElement>('.y-dialog__foot button')?.focus()
  }, [begun])
  /** What this board has now, not what the page shows. */
  const read = async (): Promise<Steps> => {
    if (what === 'tasks') return copyTasks((await ask<Tasks>('tasks.get', {}, false)).settings)
    if (what === 'web') return copyRules((await ask<Web>('web.get', {}, false)).rules, can('web.home'))
    const all = await ask<Scene[]>('scene.get', {}, false)
    const gone = scenes.filter((name) => !all.some((s) => s.name === name))
    if (gone.length) throw new Error(`Bu tahtada artık olmayan senaryo: ${gone.join(', ')}. Kutuyu kapatıp yeniden açın.`)
    return copyScenes(all.filter((s) => scenes.includes(s.name)))
  }
  const copy = async () => {
    setError('')
    setStage('read')
    let work: Steps
    try {
      work = await read()
    } catch (e) {
      setError(e instanceof Error && e.constructor === Error ? e.message : why(e))
      setStage('choose')
      return
    }
    // Closed meanwhile: nothing was begun yet.
    if (!dialog.current) return
    setStage('copy')
    setSkipped(chosen.filter(isBusy).map((b) => b.id))
    const { text, well } = await doOn(chosen, own, work)
    // It goes on when the dialog is closed, and is told on the page then.
    if (!dialog.current) return say(text, well ? 'done' : 'failed')
    setEnd(text)
    setStage('over')
  }
  const about = (id: string) => (kept.wrong || online(id) === undefined ? '' : online(id) ? 'Çevrimiçi' : 'Kapalı ya da internete bağlı değil')
  return (
    <dialog ref={dialog} className="y-dialog y-boards" aria-labelledby="copy" onClose={close}>
      <h2 id="copy">{TITLES[what]}</h2>
      <div className="y-dialog__body">
        <p>{NOTES[what]}</p>
        {what === 'scenes' && !begun && (
          <>
            <div className="y-boards__new">
              <h3 id="copy-scenes">Kopyalanacak senaryolar</h3>
              {scenes.length < names.length && <Button disabled={!choosing} aria-label="Bütün senaryoları seç" onClick={() => setScenes(names)}>Tümünü seç</Button>}
            </div>
            <ul className="y-boards__list y-copy" aria-labelledby="copy-scenes">
              {names.map((name) => (
                <li key={name}><label><input type="checkbox" checked={scenes.includes(name)} disabled={!choosing} onChange={() => setScenes((old) => flip(old, name))} /><strong>{name}</strong></label></li>
              ))}
            </ul>
          </>
        )}
        <div className="y-boards__new">
          <h3 id="copy-boards">Tahtalar</h3>
          {chosen.length < free.length && <Button disabled={!choosing} aria-label="Bütün tahtaları seç" onClick={() => setMarked(free.map((b) => b.id))}>Tümünü seç</Button>}
        </div>
        <ul className="y-boards__list y-copy" aria-labelledby="copy-boards">
          {boards.map((b) => {
            const mine = marked.includes(b.id) && begun
            const result = !mine ? undefined : skipped.includes(b.id) ? SKIPPED : kept.results[b.id]
            return (
              <li key={b.id}>
                <label><input type="checkbox" checked={chosen.includes(b)} disabled={!choosing || !free.includes(b)} onChange={() => setMarked((old) => flip(old, b.id))} /><span><strong>{b.name}</strong><small>{about(b.id)}</small></span></label>
                {result && <Ended result={result} />}
              </li>
            )
          })}
        </ul>
        {kept.busy && choosing && <p className="y-muted" role="status">Hangi tahtaların açık olduğuna bakılıyor</p>}
        {kept.wrong && !kept.busy && <p className="y-wrong" role="alert">{kept.wrong} <Button onClick={look}>Yeniden dene</Button></p>}
      </div>
      {/* Outside of what scrolls: seen however long the lists are. */}
      <div className="y-copy__said">
        {stage === 'read' && <p className="y-muted" role="status">Bu tahtadaki ayarlar okunuyor</p>}
        {stage === 'copy' && <p className="y-muted" role="status">Kopyalanıyor. Bu kutuyu kapatabilirsiniz; program açık kalsın.</p>}
        {end && <p role="status"><strong>{end}</strong></p>}
        {error && <p className="y-wrong" role="alert">{error}</p>}
      </div>
      <div className="y-dialog__foot">
        <Button onClick={() => dialog.current?.close()}>{begun ? 'Kapat' : 'Vazgeç'}</Button>
        {!begun && <Button kind="main" icon="kopya" disabled={!choosing || !chosen.length || (what === 'scenes' && !scenes.length)} onClick={() => void copy()}>Kopyala</Button>}
      </div>
    </dialog>
  )
}
