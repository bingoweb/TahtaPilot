import { useEffect, useRef, useState } from 'preact/hooks'
import type { BoardStateV2 } from '@tahtapilot/protocol'
import { Icon } from '@tahtapilot/assets/preact'
import { strings } from '@tahtapilot/theme'
import type { BoardLink, ScreenFrame } from '../link/BoardLink.ts'
import { useBeforePaint } from '../motion.ts'
import { frontWindow, padFor } from './remote.ts'
import { DEAF_MS, Fingers, STALE_MS, ZOOM_STEP, fitted, isLookDue, moved, placeAt, shownIn, steps, type Point, type Size, type View } from './touch.ts'
import { ActionIcon, useModal, type Send } from './ui.tsx'

/**
 * The board's picture over the whole phone (ADR 0062). A tap clicks at that place on the board, one
 * finger moves the picture, two enlarge it. The picture is renewed while the teacher uses it.
 */
export function TouchView({ link, state, frame, place, aspect, send, confirmed, notice, onClose }: {
  link: BoardLink
  state: BoardStateV2 | null
  frame: ScreenFrame
  /** The place on the small picture that opened this view, shown enlarged; `null` shows all of it. */
  place: Point | null
  /** The picture's width by its height. */
  aspect: number
  send: Send
  confirmed: ReadonlySet<string>
  /** What went wrong with the last command. */
  notice: string | null
  onClose: () => void
}) {
  const dialog = useRef<HTMLDialogElement>(null)
  const stage = useRef<HTMLDivElement>(null)
  const [size, setSize] = useState<Size | null>(null)
  const [view, setView] = useState<View | null>(null)
  const [mark, setMark] = useState<(Point & { key: number }) | null>(null)
  /** The picture that was too old to be clicked; the message about it stays until the next touch. */
  const [old, setOld] = useState<number | null>(null)
  const fingers = useRef(new Fingers())
  /** What the finger was put on: the picture may change before it is lifted. */
  const pressed = useRef<{ place: Point; frame: ScreenFrame } | null>(null)
  const times = useRef({ opened: Date.now(), looked: frame.at, tapped: null as number | null, used: Date.now() })
  useModal(dialog)

  useBeforePaint(() => {
    const element = stage.current
    if (!element) return
    let before: Size | null = null
    const measure = () => {
      const now = { w: element.clientWidth, h: element.clientHeight }
      const was = before
      if (now.w === 0 || now.h === 0 || (was?.w === now.w && was.h === now.h)) return
      before = now
      setSize(now)
      setView((shown) => shownIn(now, was && shown && { view: shown, stage: was }, place, aspect))
    }
    measure()
    const observer = new ResizeObserver(measure)
    observer.observe(element)
    return () => observer.disconnect()
  }, [])

  const look = () => {
    times.current.looked = Date.now()
    link.send('screen.view', { live: false }).catch(() => {})
  }
  useEffect(() => {
    const timer = setInterval(() => {
      if (document.visibilityState === 'visible' && isLookDue(Date.now(), times.current)) look()
    }, 500)
    return () => clearInterval(timer)
  }, [link])

  const tap = async (at: Point, seen: ScreenFrame) => {
    // The phone may have slept meanwhile: what is under the finger may be long gone from the board.
    if (Date.now() - seen.at > STALE_MS) {
      setOld(seen.seq)
      times.current.looked = Date.now()
      if (!await send('view', 'screen.view', { live: false })) setOld(null)
      return
    }
    setMark({ ...at, key: Date.now() })
    times.current.tapped = Date.now()
    void send('tap', 'screen.tap', steps(at))
  }

  const within = (event: PointerEvent): Point => {
    const edge = (event.currentTarget as HTMLElement).getBoundingClientRect()
    return { x: event.clientX - edge.left, y: event.clientY - edge.top }
  }
  const zoom = (factor: number) => () => {
    if (!size || !view) return
    times.current.used = Date.now()
    const centre = { x: size.w / 2, y: size.h / 2 }
    setView(moved(view, centre, centre, factor, size, aspect))
  }

  const front = frontWindow(state)
  const picture = size && fitted(size, aspect)
  const renewal = old === frame.seq ? strings.touch.renewing : strings.touch.renewed
  const message = notice ?? (old === null ? null : renewal)
  return (
    <dialog ref={dialog} className="k-touch" aria-label={strings.touch.title}
      onCancel={(event) => {
        event.preventDefault()
        onClose()
      }}>
      <div className="k-sheet__head">
        <h2>{strings.touch.title}</h2>
        <button className="k-round tp-press" type="button" aria-label={strings.send.close} onClick={onClose}>
          <Icon name="kapat" size={22} />
        </button>
      </div>
      <p className={message ? 'k-touch__say is-problem' : 'k-touch__say'} role="status" onClick={() => setOld(null)}>{message ?? strings.touch.hint}</p>
      <div ref={stage} className="k-touch__stage"
        onPointerDown={(event) => {
          const now = Date.now()
          if (event.button !== 0 || now - times.current.opened < DEAF_MS) return
          times.current.used = now
          event.currentTarget.setPointerCapture(event.pointerId)
          const point = within(event)
          fingers.current.press(event.pointerId, point, now)
          setOld(null)
          const on = size && view && placeAt(point, view, size, aspect)
          pressed.current = on && { place: on, frame }
        }}
        onPointerMove={(event) => {
          const point = within(event)
          // From the newest view: two moves can come before the page is drawn again.
          if (size) setView((now) => now && fingers.current.move(event.pointerId, point, now, size, aspect))
        }}
        onPointerUp={(event) => {
          const on = pressed.current
          if (fingers.current.lift(event.pointerId, Date.now()) && on) void tap(on.place, on.frame)
        }}
        onPointerCancel={(event) => fingers.current.drop(event.pointerId)}
        onLostPointerCapture={(event) => fingers.current.drop(event.pointerId)}>
        {picture && view && (
          <>
            <img src={frame.url} alt={strings.screenView.label} draggable={false} style={{
              width: `${picture.w * view.scale}px`, height: `${picture.h * view.scale}px`,
              transform: `translate(${view.x}px, ${view.y}px)`,
            }} />
            {mark && <span key={mark.key} className="k-touch__mark" aria-hidden="true" style={{
              left: `${view.x + mark.x * picture.w * view.scale}px`, top: `${view.y + mark.y * picture.h * view.scale}px`,
            }} />}
          </>
        )}
      </div>
      <div className="k-touch__bar">
        {front && padFor(front.kind, front.fullscreen).step.map((key) => (
          <button key={key.action} className="k-pad__key tp-press" onClick={() => {
            times.current.used = times.current.tapped = Date.now()
            void send(key.action, 'program.act', { action: key.action })
          }}>
            <ActionIcon name={key.icon} done={confirmed.has(key.action)} />
            <span>{key.label}</span>
          </button>
        ))}
        <button className="k-pad__key tp-press" onClick={zoom(1 / ZOOM_STEP)}>
          <Icon name="uzaklastir" size={24} />
          <span>{strings.touch.smaller}</span>
        </button>
        <button className="k-pad__key tp-press" onClick={zoom(ZOOM_STEP)}>
          <Icon name="yakinlastir" size={24} />
          <span>{strings.touch.larger}</span>
        </button>
      </div>
    </dialog>
  )
}
