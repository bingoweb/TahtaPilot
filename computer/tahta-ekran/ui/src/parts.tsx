// The pieces every page is made of (docs/DESIGN.md).
import type { ButtonHTMLAttributes, ComponentChildren, RefObject } from 'preact'
import { useEffect, useLayoutEffect, useRef, useState } from 'preact/hooks'
import { Icon } from '@tahtapilot/assets/preact'
import type { IconName } from '@tahtapilot/assets'
import type { Result } from './others.ts'
import { unseen, useBoard } from './state.ts'

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & { icon?: IconName; kind?: 'main' | 'quiet' | 'danger' | 'plain' }

export function Button({ icon, kind = 'quiet', className, children, ...rest }: ButtonProps) {
  return (
    <button type="button" className={['y-button', `y-button--${kind}`, !children && 'y-button--icon', className].filter(Boolean).join(' ')} {...rest}>
      {icon && <Icon name={icon} size={18} />}
      {children}
    </button>
  )
}

/** The page's name, what it is, and what it does. */
export function Head({ title, note, actions, under }: { title: string; note?: ComponentChildren; actions?: ComponentChildren; under?: ComponentChildren }) {
  return (
    <header className="y-head">
      <div className="y-head__name">
        <h1>{title}</h1>
        {note && <p>{note}</p>}
      </div>
      {actions && <div className="y-head__actions">{actions}</div>}
      {under && <div className="y-head__under">{under}</div>}
    </header>
  )
}

/** `under`: a row of its own that stays in sight while the page scrolls. */
export function Page({ title, note, actions, under, children }: { title: string; note?: ComponentChildren; actions?: ComponentChildren; under?: ComponentChildren; children: ComponentChildren }) {
  return (
    <>
      <Head title={title} note={note} actions={actions} under={under} />
      <div className="y-body">{children}</div>
    </>
  )
}

/** `body` names the panel's device body when its title is something a person typed (see panel/govde.ts). */
export function Panel({ title, side, children, className, body }: { title: string; side?: ComponentChildren; children: ComponentChildren; className?: string; body?: string }) {
  return (
    <section className={['y-panel', className].filter(Boolean).join(' ')} data-kind={body}>
      <div className="y-panel__head">
        <h2>{title}</h2>
        {side}
      </div>
      {children}
    </section>
  )
}

const ENDS: Record<Result['state'], [string, string]> = { busy: ['is-amber', 'Yapılıyor'], done: ['is-green', 'Yapıldı'], failed: ['is-red', 'Yapılamadı'], unknown: ['is-amber', 'Sonucu bilinmiyor'] }
/** What came of a thing on one of several boards. */
export function Ended({ result: { state, text } }: { result: Result }) {
  const [tone, word] = ENDS[state]
  return <p className="y-fleet__result" role="status"><span className={`y-tag ${tone}`}>{word}</span>{text}</p>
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

/** What is on the board's screen, a new picture every two seconds. With `marked` the last one says
    that it is old once the connection is gone. */
export function LivePicture({ marked = false }: { marked?: boolean }) {
  const seen = useBoard((s) => s.pc.seen)
  const live = useBoard((s) => s.pc.link === 'live')
  const [turn, setTurn] = useState(0)
  const [failed, setFailed] = useState(false)
  useEffect(() => {
    if (!live) return
    // Not for a window that nobody sees.
    const timer = setInterval(() => unseen() || setTurn((n) => n + 1), 2000)
    return () => clearInterval(timer)
  }, [live])
  const old = marked && !live
  return (
    <>
      {seen && <img className={old ? 'is-old' : ''} src={`/ekran.jpg?n=${turn}`} alt={live ? 'Tahtada şu anda görünenler' : 'Tahtada en son görünenler'} hidden={failed} onLoad={() => setFailed(false)} onError={() => setFailed(true)} />}
      {seen && !failed && old && <span className="y-picture__old">Son görüntü</span>}
      {(!seen || failed) && <State icon="tahta" title="Görüntü bekleniyor" />}
    </>
  )
}

export function Meter({ label, part, value, warn }: { label: string; part: number; value: string; warn?: string }) {
  const level = fullness(part)
  return (
    <div className={`y-meter y-meter--${level ?? 'fine'}`}>
      <Gauge name={label} value={String(Math.round(part * 100))} unit="%" part={part} tone={level} />
      <div className="y-meter__text">
        <span>{label}</span>
        <strong>{value}</strong>
        {level && warn && <p className="y-meter__warn"><Icon name="uyari" size={16} />{warn}</p>}
      </div>
    </div>
  )
}

/** How near its limit something that fills up is: amber from 85 %, red from 95 %. */
export const fullness = (part: number): 'near' | 'high' | undefined => part >= 0.95 ? 'high' : part >= 0.85 ? 'near' : undefined

const TICKS = 31
/** A round dial, as on a car's cluster: a ring of ticks that light up to the reading, the number in the middle.
    `inside` prints the name on the face; `tone` lights the whole ring amber or red, `state` says why in a word. */
export function Gauge({ name, value, unit, part, note, inside, tone, state }: { name: string; value: string; unit: string; part: number; note?: string; inside?: boolean; tone?: 'near' | 'high'; state?: string }) {
  const at = Math.min(Math.max(part, 0), 1), lit = Math.round(at * TICKS)
  return (
    <div className={`y-gauge-box${tone ? ` is-${tone}` : ''}`}>
      <div className="y-gauge" role="meter" aria-label={name} aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(at * 100)} aria-valuetext={`${value} ${unit}${state ? `, ${state}` : ''}`}>
        <svg viewBox="0 0 100 100" aria-hidden="true">
          {Array.from({ length: TICKS }, (_, i) => (
            <line key={i} x1="50" y1="7" x2="50" y2={i % 5 === 0 ? 16 : 13} transform={`rotate(${-135 + (270 * i) / (TICKS - 1)} 50 50)`} className={i < lit ? (i >= TICKS * 0.85 ? 'is-lit is-hot' : 'is-lit') : undefined} />
          ))}
          <rect className="y-gauge__needle" x="48.5" y="4.5" width="3" height="14.5" rx="1.5" style={{ transform: `rotate(${-135 + 270 * at}deg)` }} />
        </svg>
        <span className="y-gauge__value" aria-hidden="true"><Lcd value={value} digits={3} /><em>{unit}</em></span>
        {inside && <span className="y-gauge__name" aria-hidden="true">{name}</span>}
      </div>
      {note && <small>{note}</small>}
      {state && <strong className="y-gauge__state" aria-hidden="true">{state}</strong>}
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

const PART = 80
const STEP = 10
/** Which rows of a long table stand in or near the view, all of them `high` pixels tall. Only these are drawn: hundreds
    of rows laid out anew every few seconds would hold everything else up. */
export function useNear(count: number, high: number): { list: RefObject<HTMLTableSectionElement | null>; from: number; to: number } {
  const list = useRef<HTMLTableSectionElement>(null)
  const [first, setFirst] = useState(0)
  const [tall, setTall] = useState(innerHeight)
  useEffect(() => {
    const roll = list.current?.closest('.y-body')
    if (!roll || !list.current) return
    const look = () => {
      setTall(innerHeight)
      const above = roll.getBoundingClientRect().top - (list.current?.getBoundingClientRect().top ?? 0)
      // In steps, so that not every pixel draws.
      setFirst(Math.max(0, Math.floor(above / high / STEP) * STEP - STEP))
    }
    look()
    roll.addEventListener('scroll', look, { passive: true })
    addEventListener('resize', look)
    return () => {
      roll.removeEventListener('scroll', look)
      removeEventListener('resize', look)
    }
  }, [count, high])
  const many = Math.ceil(tall / high) + 3 * STEP
  const from = Math.min(first, Math.max(0, count - many))
  return { list, from, to: Math.min(count, from + many) }
}

/** A long list grows by a part with every picture, so that typing over it is not held up; `of` says what it lists. */
export function useParts<T>(rows: T[], of: string): T[] {
  const [had, setHad] = useState({ of, many: PART })
  const many = had.of === of ? had.many : PART
  useEffect(() => {
    if (many >= rows.length) return
    const next = requestAnimationFrame(() => setHad({ of, many: many + PART }))
    return () => cancelAnimationFrame(next)
  }, [of, many, rows.length])
  return many < rows.length ? rows.slice(0, many) : rows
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

/** A level that is set by dragging; `--part` draws the filled side. */
export function Slider({ value, set, label, text, min = 0, max = 100, step, disabled }: { value: number; set: (to: number) => void; label: string; text?: string; min?: number; max?: number; step?: number; disabled?: boolean }) {
  return (
    <input
      type="range" min={min} max={max} step={step} value={value} disabled={disabled} aria-label={label} aria-valuetext={text}
      style={{ '--part': `${((value - min) / (max - min)) * 100}%` }}
      onInput={(e) => set(Number(e.currentTarget.value))}
    />
  )
}

/** A number on a seven-segment display. The unlit segments show faintly behind it, as on a real one; `digits` keeps
    its width while the number changes. A decimal comma is a point there. */
export function Lcd({ value, digits = 0 }: { value: string; digits?: number }) {
  const shown = value.replace(',', '.').padStart(digits, '!')
  return (
    <span className="y-lcd">
      <i aria-hidden>{shown.replaceAll(/[^.:]/g, '8')}</i>
      <b aria-hidden>{shown}</b>
      <span className="y-unseen">{value}</span>
    </span>
  )
}

/** A small glass with one number in segments: a level that is set, or a time of day. */
export function Readout({ value, digits, before, after, title }: { value: string | number; digits?: number; before?: string; after?: string; title?: string }) {
  return (
    <span className="y-readout" title={title}>
      {before && <em>{before}</em>}
      <Lcd value={String(value)} digits={digits} />
      {after && <em>{after}</em>}
    </span>
  )
}
