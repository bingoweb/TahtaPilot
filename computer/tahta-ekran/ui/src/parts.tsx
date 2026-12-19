// The pieces every page is made of (docs/DESIGN.md).
import type { ButtonHTMLAttributes, ComponentChildren } from 'preact'
import { useEffect, useLayoutEffect, useRef, useState } from 'preact/hooks'
import { Icon } from '@tahtapilot/assets/preact'
import type { IconName } from '@tahtapilot/assets'
import { areaOf, PAGES, useHere } from './pages.ts'
import { useBoard } from './state.ts'

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & { icon?: IconName; kind?: 'main' | 'quiet' | 'danger' | 'plain' }

export function Button({ icon, kind = 'quiet', className, children, ...rest }: ButtonProps) {
  return (
    <button type="button" className={['y-button', `y-button--${kind}`, !children && 'y-button--icon', className].filter(Boolean).join(' ')} {...rest}>
      {icon && <Icon name={icon} size={18} />}
      {children}
    </button>
  )
}

/** Where you are, with the pages beside it; below it what the page is and what it does. */
export function Head({ title, note, actions }: { title: string; note?: ComponentChildren; actions?: ComponentChildren }) {
  const { page, go } = useHere()
  const area = areaOf(page)
  const beside = area?.pages ?? []
  return (
    <header className="y-head">
      {beside.length < 2 ? <h1>{title}</h1> : (
        <nav className="y-paths" aria-label="Bu bölümün sayfaları">
          <b aria-hidden>~/{area?.label}/</b>
          {beside.map((name) => name === page
            ? <h1 key={name} aria-current="page">{title}</h1>
            : <button key={name} type="button" onClick={() => go(name)}>{PAGES[name].title}</button>)}
        </nav>
      )}
      {(note ?? actions) && (
        <div className="y-head__line">
          <p>{note}</p>
          {actions && <div className="y-head__actions">{actions}</div>}
        </div>
      )}
    </header>
  )
}

export function Page({ title, note, actions, children }: { title: string; note?: ComponentChildren; actions?: ComponentChildren; children: ComponentChildren }) {
  return (
    <>
      <Head title={title} note={note} actions={actions} />
      <div className="y-body">{children}</div>
    </>
  )
}

export function Panel({ title, side, children, className }: { title: string; side?: ComponentChildren; children: ComponentChildren; className?: string }) {
  return (
    <section className={['y-panel', className].filter(Boolean).join(' ')}>
      <div className="y-panel__head">
        <h2>{title}</h2>
        {side}
      </div>
      {children}
    </section>
  )
}

export function State({ icon, title, text, children }: { icon: IconName; title: string; text?: string; children?: ComponentChildren }) {
  return (
    <div className="y-state">
      <span className="y-state__mark"><Icon name={icon} size={26} className={icon === 'yukleniyor' ? 'tp-spin' : ''} /></span>
      <strong>{title}</strong>
      {text && <p>{text}</p>}
      {children}
    </div>
  )
}

/** What a page shows while there is nothing to show. */
export function Waiting({ error, again, text = 'Tahtadan alınıyor' }: { error: string; again: () => void; text?: string }) {
  const pc = useBoard((s) => s.pc)
  if (pc.down) return <State icon="uyari" title="Tahtaya bağlı değilsiniz" text={pc.down} />
  if (error) {
    return (
      <State icon="uyari" title="Alınamadı" text={error}>
        <Button icon="guncelleme" onClick={again}>Yeniden dene</Button>
      </State>
    )
  }
  return <State icon="yukleniyor" title={text} />
}

/** What is on the board's screen, a new picture every two seconds. */
export function LivePicture() {
  const seen = useBoard((s) => s.pc.seen)
  const live = useBoard((s) => s.pc.link === 'live')
  const [turn, setTurn] = useState(0)
  const [failed, setFailed] = useState(false)
  useEffect(() => {
    if (!live) return
    const timer = setInterval(() => setTurn((n) => n + 1), 2000)
    return () => clearInterval(timer)
  }, [live])
  return (
    <>
      {seen && <img src={`/ekran.jpg?n=${turn}`} alt="Tahtada şu anda görünenler" hidden={failed} onLoad={() => setFailed(false)} onError={() => setFailed(true)} />}
      {(!seen || failed) && <State icon="tahta" title="Görüntü bekleniyor" />}
    </>
  )
}

export function Meter({ label, part, value, warn }: { label: string; part: number; value: string; warn?: string }) {
  const level = part >= 0.95 ? 'high' : part >= 0.85 ? 'near' : 'fine'
  return (
    <div className={`y-meter y-meter--${level}`}>
      <div className="y-meter__text">
        <span>{label}</span>
        <strong>{value}</strong>
      </div>
      <div className="y-meter__bar" role="meter" aria-label={label} aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(part * 100)} aria-valuetext={value}>
        <span style={{ width: `${Math.min(1, part) * 100}%` }} />
      </div>
      {level !== 'fine' && warn && <p className="y-meter__warn"><Icon name="uyari" size={16} />{warn}</p>}
    </div>
  )
}

export function Search({ value, onChange, label }: { value: string; onChange: (value: string) => void; label: string }) {
  return (
    <label className="y-search">
      <Icon name="arama" size={18} />
      <input type="search" value={value} placeholder={label} aria-label={label} spellcheck={false} onInput={(e) => onChange(e.currentTarget.value)} />
    </label>
  )
}

export function Tabs<T extends string>({ tabs, now, choose }: { tabs: [T, string][]; now: T; choose: (tab: T) => void }) {
  return (
    <div className="y-tabs" role="tablist">
      {tabs.map(([id, label]) => (
        <button key={id} type="button" role="tab" aria-selected={now === id} onClick={() => choose(id)}>{label}</button>
      ))}
    </div>
  )
}

export function Switch({ on, label, disabled = false, onChange }: { on: boolean; label: string; disabled?: boolean; onChange: (on: boolean) => void }) {
  return (
    <label className="y-switch">
      <input type="checkbox" role="switch" checked={on} disabled={disabled} onChange={(e) => onChange(e.currentTarget.checked)} />
      <span aria-hidden />
      {label}
    </label>
  )
}

export function QuestionDialog() {
  const question = useBoard((s) => s.question)
  const dialog = useRef<HTMLDialogElement>(null)
  useLayoutEffect(() => {
    if (question) dialog.current?.showModal()
  }, [question])
  if (!question) return null
  return (
    <dialog
      ref={dialog}
      className="y-dialog"
      aria-labelledby="question"
      onCancel={(e) => {
        e.preventDefault()
        question.answer(false)
      }}
    >
      <h2 id="question">{question.title}</h2>
      <div className="y-dialog__body">
        <p>{question.text}</p>
        {question.list && question.list.length > 0 && <ul>{question.list.map((one) => <li key={one}>{one}</li>)}</ul>}
      </div>
      <div className="y-dialog__foot">
        <Button autofocus onClick={() => question.answer(false)}>Vazgeç</Button>
        <Button kind={question.danger ? 'danger' : 'main'} onClick={() => question.answer(true)}>{question.yes}</Button>
      </div>
    </dialog>
  )
}
