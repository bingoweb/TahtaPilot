import { useEffect, useRef, useState } from 'preact/hooks'
import type { BoardStateV2 } from '@tahtapilot/protocol'
import { Icon } from '@tahtapilot/assets/preact'
import { strings } from '@tahtapilot/theme'
import type { BoardLink, ScreenFrame } from '../link/BoardLink.ts'
import { TouchView } from './TouchView.tsx'
import { fitted, type Point } from './touch.ts'
import type { Send } from './ui.tsx'
import { fadeIn, useBeforePaint } from '../motion.ts'

/** `screen.view {live: true}` lasts this long on the board (ADR 0020 §7). */
const LIVE_MS = 60_000

/** Where the picture was pointed at; `null` for a press without a pointer (keyboard, screen reader). */
export function pointedAt(event: MouseEvent, image: HTMLImageElement): Point | null {
  if (event.detail === 0) return null
  const edge = image.getBoundingClientRect()
  const stage = { w: edge.width, h: edge.height }
  const aspect = image.naturalWidth / image.naturalHeight
  const { w, h } = fitted(stage, aspect)
  const inside = (at: number) => Math.min(1, Math.max(0, at))
  return {
    x: inside((event.clientX - edge.left - (stage.w - w) / 2) / w),
    y: inside((event.clientY - edge.top - (stage.h - h) / 2) / h),
  }
}

/**
 * The board's real screen, framed like the class white board. A tap opens the picture enlarged at that
 * place, to be touched; "Canlı izle" asks for a frame a second for 60 s.
 */
export function ScreenView({ link, state, send, now, canAsk, confirmed, notice }: {
  link: BoardLink
  state: BoardStateV2 | null
  send: Send
  now: number
  canAsk: boolean
  confirmed: ReadonlySet<string>
  notice: string | null
}) {
  const [frame, setFrame] = useState<ScreenFrame | null>(null)
  const [liveSince, setLiveSince] = useState<number | null>(null)
  const [touching, setTouching] = useState<{ place: Point | null; aspect: number } | null>(null)
  const asked = useRef(false)
  const picture = useRef<HTMLImageElement>(null)

  useEffect(() => link.subscribeFrames(setFrame), [link])
  useBeforePaint(() => { if (frame) fadeIn(picture.current) }, [frame?.url])

  // One fresh look when the tab opens (each action brings its own frame).
  useEffect(() => {
    if (!canAsk || asked.current) return
    asked.current = true
    if (!frame || Date.now() - frame.at > 10_000) void send('view', 'screen.view', { live: false })
  }, [canAsk, frame, send])

  const boardLive = state?.screen?.live === true
  useEffect(() => {
    if (!boardLive) setLiveSince(null)
  }, [boardLive])
  // The board ends live frames after LIVE_MS; never show a live view that stopped.
  const live = boardLive && (liveSince === null || now - liveSince < LIVE_MS + 2_000)
  const left = liveSince === null ? null : Math.max(0, Math.ceil((LIVE_MS - (now - liveSince)) / 1000))

  const touch = (place: Point | null) => {
    const image = picture.current
    if (image?.naturalWidth) setTouching({ place, aspect: image.naturalWidth / image.naturalHeight })
    else void send('view', 'screen.view', { live: false })
  }

  return (
    <figure className={live ? 'k-screen k-screen--live' : 'k-screen'} data-reveal>
      <button className="k-screen__glass" aria-label={frame ? strings.screenView.touch : strings.screenView.refreshPicture}
        onClick={(event) => {
          const image = picture.current
          touch(image && pointedAt(event, image))
        }}>
        {frame
          ? <img ref={picture} src={frame.url} alt={strings.screenView.label} />
          : <span className="k-screen__empty"><Icon name="tahta" size={34} />{strings.screenView.empty}</span>}
      </button>
      <figcaption className="k-screen__bar">
        {live ? (
          <>
            <span className="k-screen__live" role="status"><span aria-hidden="true" />{left === null ? strings.screenView.liveNow : strings.screenView.liveOn(left)}</span>
            <button className="k-screen__btn tp-press" onClick={() => void send('view', 'screen.view', { live: false })}>
              {strings.screenView.liveStop}
            </button>
          </>
        ) : (
          <>
            <button className="k-screen__refresh tp-press" onClick={() => void send('view', 'screen.view', { live: false })}>
              <Icon name="sifirla" size={18} />{strings.screenView.refresh}
              {frame && <span>{new Date(frame.at).toLocaleTimeString('tr-TR', { hour: '2-digit', minute: '2-digit' })}</span>}
            </button>
            {frame && (
              <button className="k-screen__btn tp-press" onClick={() => touch(null)}>
                <Icon name="dokun" size={18} />{strings.screenView.touchKey}
              </button>
            )}
            <button className="k-screen__btn tp-press" onClick={() => {
              setLiveSince(now)
              void send('live', 'screen.view', { live: true })
            }}><Icon name="video" size={18} />{strings.screenView.live}</button>
          </>
        )}
      </figcaption>
      {touching && frame && (
        <TouchView {...touching} link={link} state={state} frame={frame} send={send} confirmed={confirmed} notice={notice}
          onClose={() => setTouching(null)} />
      )}
    </figure>
  )
}
