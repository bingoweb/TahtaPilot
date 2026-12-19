// Who a file belongs to, and who may do what with it.
import { useEffect, useRef, useState } from 'preact/hooks'
import { ask } from '../bridge.ts'
import { nameOf } from '../files.ts'
import { Button, Switch, Waiting } from '../parts.tsx'
import { attempt, useAsk } from '../state.ts'
import type { Rights } from '../types.ts'

const WHO: [string, number][] = [['Sahibi', 6], ['Grubu', 3], ['Diğer herkes', 0]]
/** The read and write bits of one; what is stranger stays as it is. */
const LEVELS: [number, string][] = [[0, 'Erişemez'], [4, 'Yalnız okur'], [6, 'Okur ve değiştirir']]

export function RightsDialog({ path, system, close }: { path: string; system: boolean; close: (changed: boolean) => void }) {
  const dialog = useRef<HTMLDialogElement>(null)
  const { data, error, again } = useAsk<Rights>('files.rights', { path })
  const [mode, setMode] = useState<number>()
  const [owner, setOwner] = useState<string>()
  const [all, setAll] = useState(false)
  const [busy, setBusy] = useState(false)
  useEffect(() => dialog.current?.showModal(), [])
  const now = mode ?? data?.mode ?? 0
  const runs = (now & 0o111) !== 0
  /** A folder that may be read may be opened; a program runs for who reads it. */
  const full = (bits: number, opens: boolean) => WHO.reduce((sum, [, at]) => {
    const own = (bits >> at) & 6
    return sum | ((own | (opens && own & 4 ? 1 : 0)) << at)
  }, 0)
  const set = (at: number, level: number) => setMode(full((now & ~(7 << at)) | (level << at), data?.folder === true || runs))
  const save = async () => {
    setBusy(true)
    const given = { ...(mode !== undefined || (all && owner === undefined) ? { mode: now } : {}), ...(owner !== undefined ? { owner } : {}) }
    const done = await attempt(ask('files.set-rights', { path, system, all, ...given }).then(() => true), `“${nameOf(path)}” için izinler değiştirildi.`)
    setBusy(false)
    if (done) close(true)
  }
  const known = data?.people.some((p) => p.user === data.owner)
  return (
    <dialog ref={dialog} className="y-dialog" aria-label="İzinler ve sahibi" onCancel={(e) => { e.preventDefault(); close(false) }} onKeyDown={(e) => e.stopPropagation()}>
      <h2>{nameOf(path)}</h2>
      <div className="y-dialog__body">
        {!data ? <Waiting error={error} again={again} /> : (
          <div className="y-rights">
            {system && <p className="y-wrong">Sistem klasöründesiniz. Yanlış izin tahtanın açılmamasına neden olabilir.</p>}
            <label><span>Dosya kime ait</span>
              <select className="y-field" value={owner ?? data.owner} onChange={(e) => setOwner(e.currentTarget.value)}>
                {!known && <option value={data.owner}>{data.owner}</option>}
                {data.people.map((p) => <option key={p.user} value={p.user}>{p.name}</option>)}
              </select>
            </label>
            {WHO.map(([name, at]) => {
              const level = (now >> at) & 6
              return (
                <label key={at}><span>{name}{at === 3 && ` (${data.group})`}</span>
                  <select className="y-field" value={level} onChange={(e) => set(at, Number(e.currentTarget.value))}>
                    {level === 2 && <option value={2}>Yalnız yazar</option>}
                    {LEVELS.map(([value, label]) => <option key={value} value={value}>{label}</option>)}
                  </select>
                </label>
              )
            })}
            {data.folder
              ? !system && <Switch on={all} label="İçindeki her şeye de uygula" onChange={setAll} />
              : <Switch on={runs} label="Program olarak çalışabilir" onChange={(on) => setMode(full(now, on))} />}
            <p className="y-muted">Sayıyla: {now.toString(8).padStart(3, '0')}</p>
          </div>
        )}
      </div>
      <div className="y-dialog__foot">
        <Button onClick={() => close(false)}>Vazgeç</Button>
        <Button kind="main" disabled={!data || busy || (mode === undefined && owner === undefined && !all)} onClick={() => void save()}>{busy ? 'Uygulanıyor' : 'Uygula'}</Button>
      </div>
    </dialog>
  )
}
