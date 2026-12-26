// Scenes: several things the board does with one press, kept on the board.
import { useEffect, useState } from 'preact/hooks'
import { Icon } from '@tahtapilot/assets/preact'
import { ask } from '../bridge.ts'
import { CopyKey } from '../CopyDialog.tsx'
import { useHere } from '../pages.ts'
import { Readout, Slider, Button, Page, Panel, State, Switch, Waiting } from '../parts.tsx'
import { detail, free, KINDS, MOST, ready, readyFor, run, sentence } from '../scenes.ts'
import { attempt, confirm, learnPrograms, useAsk, useBoard, useCan, useConnected } from '../state.ts'
import type { Program, Scene, Step } from '../types.ts'

/** `of`: the name of the one that is changed; null for a new one. */
type Draft = { of: string | null; scene: Scene }

export function Scenes() {
  const { data, error, again } = useAsk<Scene[]>('scene.get')
  const programs = useAsk<Program[]>('programs.list')
  const names = useBoard((s) => s.names)
  const running = useBoard((s) => s.notice?.tone === 'busy')
  const [draft, setDraft] = useState<Draft | null>(null)
  const [laid, setLaid] = useState<Scene[]>()
  const [busy, setBusy] = useState(false)
  const can = useCan()
  useEffect(() => {
    if (programs.data) learnPrograms(programs.data)
  }, [programs.data])
  // What the board says counts from then on.
  useEffect(() => setLaid(undefined), [data])
  if (!data) return <Page title="Senaryolar"><Waiting error={error} again={again} /></Page>
  const all = laid ?? data
  const full = all.length >= MOST.scenes
  const set = async (scenes: Scene[], done: string) => {
    setBusy(true)
    const went = await attempt(ask('scene.set', { was: all, scenes }), done)
    setBusy(false)
    if (went !== undefined) setLaid(scenes)
    // Until the board says what it has.
    void again().then((now) => now && setLaid(undefined))
    return went !== undefined
  }
  const save = async ({ of, scene }: Draft) => {
    const there = all.some((s) => s.name === of)
    if (await set(there ? all.map((s) => (s.name === of ? scene : s)) : [...all, scene], `“${scene.name}” kaydedildi.`)) setDraft(null)
  }
  const remove = async (scene: Scene) => {
    const yes = await confirm({ title: 'Senaryo silinsin mi?', text: `“${scene.name}” tahtadan silinir. Tahtadaki programlara ve dosyalara dokunulmaz.`, yes: 'Sil', danger: true })
    if (yes) await set(all.filter((s) => s !== scene), `“${scene.name}” silindi.`)
  }
  const now = async () => {
    setBusy(true)
    const steps = await attempt(ask<Step[]>('scene.now'))
    setBusy(false)
    if (steps) setDraft({ of: null, scene: { name: free('Şimdiki hâl', all), steps } })
  }
  if (draft) {
    const others = all.map((s) => s.name).filter((name) => name !== draft.of)
    return <Editor draft={draft} others={others} programs={programs.data ?? []} busy={busy} save={save} close={() => setDraft(null)} />
  }
  const offered = readyFor(can).filter((r) => !all.some((s) => s.name === r.name))
  return (
    <Page
      title="Senaryolar"
      note="Birkaç işi tek düğmeyle, sırayla yaptırın"
      actions={(
        <>
          {all.length > 0 && <CopyKey what="scenes" names={all.map((s) => s.name)} off={busy ? 'Değişiklik kaydediliyor' : undefined} />}
          {can('scene.now') && <Button icon="kamera" disabled={busy || full} onClick={() => void now()}>Tahtanın şimdiki hâlinden oluştur</Button>}
          <Button kind="main" icon="duzenle" disabled={busy || full} onClick={() => setDraft({ of: null, scene: { name: '', steps: [] } })}>Yeni senaryo</Button>
        </>
      )}
    >
      <div className="y-stack">
        {!all.length && <State icon="devam" title="Henüz senaryo yok" text="Aşağıdaki hazır senaryolardan birini ekleyin ya da kendinizinkini oluşturun." />}
        {all.length > 0 && (
          <div className="y-scenes">
            {all.map((scene) => (
              <Panel key={scene.name} title={scene.name} body="krem" className="y-scene" side={(
                <div className="y-acts">
                  <Button kind="plain" icon="duzenle" disabled={busy} aria-label={`“${scene.name}” senaryosunu düzenle`} title="Düzenle" onClick={() => setDraft({ of: scene.name, scene })} />
                  <Button kind="plain" icon="cop" disabled={busy} aria-label={`“${scene.name}” senaryosunu sil`} title="Sil" onClick={() => void remove(scene)} />
                </div>
              )}>
                <Script steps={scene.steps} names={names} />
                <Button kind="main" icon="devam" disabled={running || !scene.steps.length} onClick={() => void run(scene, names)}>Çalıştır</Button>
              </Panel>
            ))}
          </div>
        )}
        {offered.length > 0 && !full && (
          <Panel title="Hazır senaryolar">
            <ul className="y-rows">
              {offered.map((scene) => (
                <li key={scene.name}>
                  <Icon name="gorev" size={20} />
                  <span className="y-rows__text"><strong>{scene.name}</strong><small>{scene.steps.map((s) => sentence(s, names)).join(', ')}</small></span>
                  <Button disabled={busy} aria-label={`“${scene.name}” senaryosunu ekle`} onClick={() => void set([...all, scene], `“${scene.name}” eklendi.`)}>Ekle</Button>
                </li>
              ))}
            </ul>
          </Panel>
        )}
      </div>
    </Page>
  )
}

/** The steps as the lines of a program. */
function Script({ steps, names }: { steps: Step[]; names: Record<string, string> }) {
  return (
    <ol className="y-script">
      {steps.map((step, i) => <li key={i}><span>{KINDS[step.do].label}</span> <b>{detail(step, names)}</b></li>)}
    </ol>
  )
}

type EditorProps = { draft: Draft; others: string[]; programs: Program[]; busy: boolean; save: (draft: Draft) => Promise<void>; close: () => void }
function Editor({ draft, others, programs, busy, save, close }: EditorProps) {
  const [name, setName] = useState(draft.scene.name)
  // Each with a number of its own, so that a moved one keeps its field.
  const [rows, setRows] = useState(() => draft.scene.steps.map((step, key) => ({ key, step })))
  const [next, setNext] = useState(rows.length)
  const can = useCan()
  const steps = rows.flatMap((r) => ready(r.step) ?? [])
  const taken = others.includes(name.trim())
  const whole = steps.length === rows.length
  const fits = name.trim() !== '' && !taken && whole && steps.length > 0
  const move = (at: number, by: number) => {
    const moved = [...rows]
    const [one] = moved.splice(at, 1)
    if (one) moved.splice(at + by, 0, one)
    setRows(moved)
  }
  const add = (kind: Step['do']) => {
    setRows([...rows, { key: next, step: KINDS[kind].blank }])
    setNext(next + 1)
  }
  return (
    <Page
      title="Senaryolar"
      note={draft.of === null ? 'Yeni senaryo' : `“${draft.scene.name}” düzenleniyor`}
      actions={(
        <>
          <Button disabled={busy} onClick={close}>Vazgeç</Button>
          <Button kind="main" icon="onay" disabled={busy || !fits} onClick={() => void save({ of: draft.of, scene: { name: name.trim(), steps } })}>Kaydet</Button>
        </>
      )}
    >
      <div className="y-narrow">
        <Panel title="Adı">
          <div className="y-web__add">
            <input className="y-field" autofocus aria-label="Senaryonun adı" placeholder="Örneğin: Derse başla" maxLength={MOST.name} value={name} onInput={(e) => setName(e.currentTarget.value)} />
            {taken && <p className="y-wrong">Bu adda bir senaryo var.</p>}
          </div>
        </Panel>
        <Panel title="Adımlar" side={<span className="y-count">{rows.length}</span>}>
          {!rows.length && <State icon="gorev" title="Henüz adım yok" text="Aşağıdan seçtiğiniz işler, yukarıdan aşağıya sırayla yapılır." />}
          <ol className="y-edit-steps">
            {rows.map(({ key, step }, at) => (
              <li key={key}>
                <b>{String(at + 1).padStart(2, '0')}</b>
                <Icon name={KINDS[step.do].icon} size={18} />
                <span>{KINDS[step.do].label}</span>
                <div><Field step={step} programs={programs} change={(to) => setRows(rows.map((r) => (r.key === key ? { key, step: to } : r)))} /></div>
                <div className="y-acts">
                  <Button kind="plain" icon="yukari" disabled={!at} aria-label={`${at + 1}. adımı yukarı taşı`} title="Yukarı taşı" onClick={() => move(at, -1)} />
                  <Button kind="plain" icon="yukari" className="y-down" disabled={at === rows.length - 1} aria-label={`${at + 1}. adımı aşağı taşı`} title="Aşağı taşı" onClick={() => move(at, 1)} />
                  <Button kind="plain" icon="cop" aria-label={`${at + 1}. adımı sil`} title="Sil" onClick={() => setRows(rows.filter((r) => r.key !== key))} />
                </div>
              </li>
            ))}
          </ol>
          {rows.length < MOST.steps && (
            <div className="y-add-steps" role="group" aria-label="Adım ekle">
              {Object.entries(KINDS).filter(([kind]) => can(`step.${kind}`)).map(([kind, { label, icon }]) => (
                <button key={kind} type="button" className="y-ready" onClick={() => add(kind as Step['do'])}><Icon name={icon} size={16} />{label}</button>
              ))}
            </div>
          )}
          {!whole && <p className="y-note y-note--last">Kaydetmek için boş ya da hatalı adımları tamamlayın.</p>}
        </Panel>
      </div>
    </Page>
  )
}

function Field({ step, programs, change }: { step: Step; programs: Program[]; change: (step: Step) => void }) {
  const windows = useBoard((s) => s.status?.os === 'windows')
  switch (step.do) {
    case 'program': {
      const known = programs.some((p) => p.id === step.id)
      return (
        <select className="y-field" value={step.id} aria-label="Program" onChange={(e) => change({ ...step, id: e.currentTarget.value })}>
          <option value="" disabled>Program seçin</option>
          {step.id && !known && <option value={step.id}>{detail(step, {})}</option>}
          {programs.toSorted((a, b) => a.name.localeCompare(b.name, 'tr-TR')).map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
        </select>
      )
    }
    case 'page':
      return <input className="y-field" aria-label="Web adresi" placeholder="eba.gov.tr" spellcheck={false} value={step.address} onInput={(e) => change({ ...step, address: e.currentTarget.value })} />
    case 'file':
      return <input className="y-field" aria-label="Dosyanın tahtadaki yeri" placeholder={windows ? 'C:/Users/ogretmen/Desktop/Sunu.pptx' : '/home/ogretmen/Masaüstü/Sunu.pptx'} spellcheck={false} value={step.path} onInput={(e) => change({ ...step, path: e.currentTarget.value })} />
    case 'message':
      return (
        <>
          <input className="y-field" aria-label="Mesaj" placeholder="Defterlerinizi hazırlayın." maxLength={MOST.message} value={step.text} onInput={(e) => change({ ...step, text: e.currentTarget.value })} />
          <Switch on={step.stays} label="Kapatılana kadar kalsın" onChange={(stays) => change({ ...step, stays })} />
        </>
      )
    case 'volume': case 'brightness':
      return (
        <>
          <Slider min={step.do === 'volume' ? 0 : 5} step={5} label={KINDS[step.do].label} value={step.level} set={(level) => change({ ...step, level })} />
          <span className="y-level"><Readout value={step.level} digits={3} before="%" /></span>
        </>
      )
    case 'night':
      return <Switch on={step.on} label={step.on ? 'Açılsın' : 'Kapatılsın'} onChange={(on) => change({ ...step, on })} />
    case 'wait':
      return (
        <>
          <Slider min={1} max={60} label="Saniye" value={step.seconds} set={(seconds) => change({ ...step, seconds })} />
          <span className="y-level"><Readout value={step.seconds} digits={2} after="sn" /></span>
        </>
      )
    default: return null
  }
}

/** On the first page: each one a button. */
export function SceneButtons() {
  const { go } = useHere()
  const { data } = useAsk<Scene[]>('scene.get')
  const names = useBoard((s) => s.names)
  const running = useBoard((s) => s.notice?.tone === 'busy')
  const connected = useConnected()
  // An older board has none.
  if (!data) return null
  return (
    <Panel title="Senaryolar" side={<button type="button" className="y-link" onClick={() => go('scenes')}>Düzenle</button>}>
      {!data.length ? <p className="y-note y-note--last">Derse başlarken ya da sınavda yapılanları tek düğmede toplayabilirsiniz.</p> : (
        <div className="y-scene-buttons">
          {data.map((scene) => (
            <button key={scene.name} type="button" disabled={running || !connected || !scene.steps.length} title={scene.steps.map((s) => sentence(s, names)).join(', ')} onClick={() => void run(scene, names)}>
              <Icon name="devam" size={18} />{scene.name}
            </button>
          ))}
        </div>
      )}
    </Panel>
  )
}
