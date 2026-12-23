import { useEffect, useRef, useState } from 'preact/hooks'
import type { BoardStateV2 } from '@tahtapilot/protocol'
import { Icon } from '@tahtapilot/assets/preact'
import { strings } from '@tahtapilot/theme'
import type { BoardLink, ScreenFrame } from '../link/BoardLink.ts'
import type { Send } from './ui.tsx'
import { fadeIn, useBeforePaint } from '../motion.ts'

/** `screen.view {live: true}` lasts this long on the board (ADR 0020 §7). */
export const LIVE_MS = 60_000

/**
 * The board's real screen, framed like the class white board. A tap asks
 * for a fresh frame; "Canlı izle" asks for one a second for 60 s.
 */
export function ScreenView({ link, state, send, now, canAsk }: {
  link: BoardLink
  state: BoardStateV2 | null
  send: Send
  now: number
  canAsk: boolean
}) {
  const [frame, setFrame] = useState<ScreenFrame | null>(null)
  const [liveSince, setLiveSince] = useState<number | null>(null)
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

  return (
    <figure className={live ? 'k-screen k-screen--live' : 'k-screen'} data-reveal>
      <button className="k-screen__glass" aria-label={strings.screenView.refreshPicture}
        onClick={() => void send('view', 'screen.view', { live: false })}>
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
            <button className="k-screen__btn tp-press" onClick={() => {
              setLiveSince(now)
              void send('live', 'screen.view', { live: true })
            }}><Icon name="video" size={18} />{strings.screenView.live}</button>
          </>
        )}
      </figcaption>
    </figure>
  )
}
