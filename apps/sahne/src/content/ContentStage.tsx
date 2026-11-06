import { useEffect, useRef, useState, type PointerEvent } from 'react'
import { convertFileSrc } from '@tauri-apps/api/core'
import { Icon } from '@tahtapilot/assets/react'
import { Highlight, MarkerLine } from '@tahtapilot/scenes'
import type { BoardState, IntentType } from '@tahtapilot/protocol'
import { strings } from '@tahtapilot/theme'
import { clampPan, contentButtons, fitToStage, mediaProgress, playFailure } from './contentModel.ts'
import { createPdfBackend } from './pdfDoc.ts'
import { loadMediaUrl } from './mediaUrl.ts'

export type VaultEntry = { path: string; media: string }
type Content = Extract<BoardState['scene'], { kind: 'content' }>
type PdfDocument = Awaited<ReturnType<ReturnType<typeof createPdfBackend>['open']>>
type Dispatch = (type: IntentType, args?: Record<string, unknown>) => void

const PEN_CIRCLE = 'M54 8 C 82 8, 95 30, 92 54 C 89 80, 66 95, 42 92 C 18 89, 5 68, 8 44 C 11 22, 30 8, 58 10'
export function ContentStage({ scene, entry, dispatch, from = null }: { scene: Content; entry: VaultEntry | null; dispatch: Dispatch; from?: string | null }) {
  const root = useRef<HTMLDivElement>(null)
  const canvas = useRef<HTMLCanvasElement>(null)
  const video = useRef<HTMLVideoElement>(null)
  const audio = useRef<HTMLAudioElement>(null)
  const drag = useRef<{ id: number; x: number; y: number; startX: number; startY: number } | null>(null)
  // 2.4v: the new page slides in from the side it was turned to (look only; set once per page).
  const turn = useRef<{ page: number; dir?: 'next' | 'prev' }>({ page: scene.page })
  if (turn.current.page !== scene.page) turn.current = { page: scene.page, dir: scene.page > turn.current.page ? 'next' : 'prev' }
  const [document, setDocument] = useState<PdfDocument | null>(null)
  const [error, setError] = useState(false)
  const [progress, setProgress] = useState<{ current: number; duration: number }>({ current: 0, duration: 0 })
  const shown = mediaProgress(progress.current, progress.duration)
  const [bounds, setBounds] = useState({ width: 0, height: 0 })
  const [pan, setPan] = useState({ x: 0, y: 0 })
  const path = entry ? convertFileSrc(entry.path) : null
  const [media, setMedia] = useState<{ path: string; url: string } | null>(null)
  // D100: only the blob URL of the current file reaches the media element.
  const mediaUrl = media && media.path === path ? media.url : null

  useEffect(() => {
    setError(!entry || entry.media !== scene.media)
    setDocument(null)
    setPan({ x: 0, y: 0 })
    setBounds({ width: 0, height: 0 })
    if (scene.media !== 'pdf' || !path || entry?.media !== scene.media) return
    const controller = new AbortController()
    const backend = createPdfBackend()
    let opened: PdfDocument | null = null
    let cancelled = false
    void (async () => {
      try {
        const response = await fetch(path, { signal: controller.signal })
        if (!response.ok) throw new Error('pdf fetch failed')
        opened = await backend.open(new Uint8Array(await response.arrayBuffer()))
        if (cancelled) return
        setDocument(opened)
        dispatch('content.pages', { materialId: scene.materialId, count: opened.total })
      } catch {
        if (!cancelled) setError(true)
      }
    })()
    return () => {
      cancelled = true
      controller.abort()
      if (opened) void opened.destroy()
      backend.destroy()
    }
  }, [path, scene.materialId, scene.media])

  useEffect(() => {
    if ((scene.media !== 'video' && scene.media !== 'audio') || !path || entry?.media !== scene.media) return
    const controller = new AbortController()
    let loaded: { release: () => void } | null = null
    let cancelled = false
    void (async () => {
      try {
        const source = await loadMediaUrl(path, controller.signal)
        if (cancelled) {
          source.release()
          return
        }
        loaded = source
        setMedia({ path, url: source.url })
      } catch {
        if (!cancelled) setError(true)
      }
    })()
    return () => {
      cancelled = true
      controller.abort()
      loaded?.release()
    }
  }, [path, scene.materialId, scene.media])

  useEffect(() => {
    if (scene.media !== 'pdf' || !document || !canvas.current || !root.current) return
    let cancelled = false
    const size = root.current.getBoundingClientRect()
    void document.render(scene.page, canvas.current, size.width, size.height).then(() => {
      if (cancelled || !canvas.current) return
      setBounds({ width: Number.parseFloat(canvas.current.style.width), height: Number.parseFloat(canvas.current.style.height) })
    }).catch(() => { if (!cancelled) setError(true) })
    return () => { cancelled = true }
  }, [scene.page, scene.media, document])

  useEffect(() => {
    let live = true
    const element = scene.media === 'video' ? video.current : scene.media === 'audio' ? audio.current : null
    if (!element || error) return
    if (scene.playing) void element.play().catch((error: unknown) => {
      if (!live) return
      if (playFailure(error) === 'pause') dispatch('content.pause')
      else setError(true)
    })
    else element.pause()
    return () => { live = false }
  }, [scene.media, scene.playing, path, mediaUrl, error])

  useEffect(() => {
    if (!root.current) return
    const size = root.current.getBoundingClientRect()
    setPan((current) => clampPan(current.x, current.y, bounds.width, bounds.height, scene.zoom, size.width, size.height))
  }, [scene.zoom, bounds.width, bounds.height])

  const onPointerDown = (event: PointerEvent<HTMLDivElement>) => {
    if (scene.zoom <= 1 || (scene.media !== 'pdf' && scene.media !== 'image')) return
    if ((event.target as HTMLElement).closest('button')) return
    drag.current = { id: event.pointerId, x: event.clientX, y: event.clientY, startX: pan.x, startY: pan.y }
    event.currentTarget.setPointerCapture(event.pointerId)
  }
  const onPointerMove = (event: PointerEvent<HTMLDivElement>) => {
    const start = drag.current
    if (!start || start.id !== event.pointerId || !root.current) return
    const size = root.current.getBoundingClientRect()
    setPan(clampPan(start.startX + event.clientX - start.x, start.startY + event.clientY - start.y,
      bounds.width, bounds.height, scene.zoom, size.width, size.height))
  }
  const onPointerEnd = (event: PointerEvent<HTMLDivElement>) => {
    if (drag.current?.id === event.pointerId) drag.current = null
  }

  const onImageLoad = (image: HTMLImageElement) => {
    if (!root.current) return
    const size = root.current.getBoundingClientRect()
    setBounds(fitToStage(image.naturalWidth, image.naturalHeight, size.width, size.height))
  }
  const button = (action: 'close' | 'previous' | 'next' | 'play' | 'pause') => {
    const icons = { close: 'kapat', previous: 'onceki', next: 'sonraki', play: 'devam', pause: 'duraklat' } as const
    const labels = { close: strings.edge.close, previous: strings.pdfSpike.previous, next: strings.pdfSpike.next,
      play: strings.content.play, pause: strings.content.pause }
    const act = () => {
      if (action === 'close') dispatch('content.close')
      else if (action === 'previous') dispatch('content.page', { delta: -1 })
      else if (action === 'next') dispatch('content.page', { delta: 1 })
      else dispatch(action === 'play' ? 'content.play' : 'content.pause')
    }
    return <button key={action} data-lab={action === 'close' ? 'content.close' : undefined} type="button" className={`s-content__button s-content__button--${action} tp-press`}
      aria-label={labels[action]} onClick={act}>
      <Icon name={icons[action]} size={40} />
    </button>
  }

  // 2.4v (DESIGN.md §7.8): the sheet is pinned to the board by two painted magnets at its top corners.
  const pins = <>
    <span className="s-pin s-pin--kirmizi s-pin--left tp-magnet-snap" aria-hidden="true" />
    <span className="s-pin s-pin--mavi s-pin--right tp-magnet-snap" aria-hidden="true" />
  </>
  const imageSize = bounds.width > 0 ? { width: bounds.width, height: bounds.height } : { visibility: 'hidden' as const }

  return (
    <div ref={root} className="s-content" data-media={scene.media}
      data-first={scene.media === 'pdf' && scene.page <= 1 ? '' : undefined} data-last={scene.media === 'pdf' && scene.pageCount > 0 && scene.page >= scene.pageCount ? '' : undefined} onPointerDown={onPointerDown}
      onPointerMove={onPointerMove} onPointerUp={onPointerEnd} onPointerCancel={onPointerEnd}>
      {error ? <div className="s-content__error tp-magnet-in"><span className="s-content__error-sheet s-slip">
        <span className="s-pin s-pin--kirmizi s-pin--top tp-magnet-snap" aria-hidden="true" />
        <span className="s-content__error-icon"><span className="s-doodle s-doodle--uyari" aria-hidden="true" />
          <MarkerLine d={PEN_CIRCLE} color="#C8302A" width={5} viewBox="0 0 100 100" w="100%" h="100%" delayMs={250} className="s-content__error-circle" />
        </span>
        {strings.content.openFailed}</span></div> : (
        <>
          <div className="s-content__enter tp-magnet-in">
            {scene.media === 'pdf' && <div className="s-content__media" data-dir={turn.current.dir} key={scene.page}
              style={{ transform: `translate(${pan.x}px, ${pan.y}px) scale(${scene.zoom})` }}>
              <span className="s-content__sheet tp-sheet"><canvas ref={canvas} />{document && pins}</span>
            </div>}
            {scene.media === 'image' && path && <div className="s-content__media"
              style={{ transform: `translate(${pan.x}px, ${pan.y}px) scale(${scene.zoom})` }}>
              <span className="s-content__sheet tp-sheet">
                <img src={path} alt="" style={imageSize} onLoad={(event) => onImageLoad(event.currentTarget)} onError={() => setError(true)} />
                {bounds.width > 0 && pins}
              </span>
            </div>}
            {scene.media === 'audio' && path && <div className="s-content__audio">
              <span className="s-content__audio-card s-card"><span className="s-doodle s-doodle--ses" aria-hidden="true" />
                {/* The play state is written on the card so it reads from the back row; a pen underline while playing. */}
                <span className="s-content__audio-state" key={scene.playing ? 'on' : 'off'}>
                  {scene.playing ? strings.content.playing : strings.content.paused}
                  {scene.playing && <MarkerLine d="M4 10 C 60 4, 140 14, 196 6" color="#C8302A" width={6} viewBox="0 0 200 16" w="100%" h="calc(16 * var(--tp-u))" preserveAspectRatio="none" className="s-content__audio-line" />}
                </span>
                {pins}</span>
              {mediaUrl && <audio ref={audio} src={mediaUrl} onEnded={() => dispatch('content.pause')} onError={() => setError(true)}
                onTimeUpdate={(event) => setProgress({ current: event.currentTarget.currentTime, duration: event.currentTarget.duration })}
                onLoadedMetadata={(event) => setProgress({ current: event.currentTarget.currentTime, duration: event.currentTarget.duration })}
                onDurationChange={(event) => setProgress({ current: event.currentTarget.currentTime, duration: event.currentTarget.duration })} />}
            </div>}
            {scene.media === 'video' && mediaUrl && <div className="s-content__media">
              <span className="s-content__sheet s-content__sheet--video tp-sheet">
                <video ref={video} src={mediaUrl} playsInline
                  className="s-content__video" onEnded={() => dispatch('content.pause')} onError={() => setError(true)}
                  onTimeUpdate={(event) => setProgress({ current: event.currentTarget.currentTime, duration: event.currentTarget.duration })}
                  onLoadedMetadata={(event) => setProgress({ current: event.currentTarget.currentTime, duration: event.currentTarget.duration })}
                  onDurationChange={(event) => setProgress({ current: event.currentTarget.currentTime, duration: event.currentTarget.duration })} />
                {pins}
              </span>
            </div>}
          </div>
          {(scene.media === 'audio' || scene.media === 'video') && shown && !error && (
            <div className="s-content__progress" role="progressbar" aria-label={strings.content.progressLabel}
              aria-valuemin={0} aria-valuemax={Math.floor(progress.duration)} aria-valuenow={Math.floor(progress.current)}>
              <span className="s-content__progress-line"><span className="s-content__progress-fill" style={{ width: `${shown.fraction * 100}%` }} /></span>
              <span className="s-content__progress-time">{shown.text}</span>
            </div>
          )}
          {scene.media === 'pdf' && scene.pageCount > 0 && <span className="s-content__page" key={scene.page}>{strings.content.pageOf(scene.page, scene.pageCount)}</span>}
          <div className="s-content__arrived" role="status">
            <span className="s-star s-star--big tp-sticker" aria-hidden="true" />
            <div className="s-content__arrived-text">
              <strong><Highlight>{strings.content.arrived}</Highlight></strong>
              {from && <span>{strings.content.arrivedFrom(from)}</span>}
            </div>
            <span className="s-star s-star--small tp-sticker" aria-hidden="true" />
          </div>
        </>
      )}
      <div className="s-content__buttons">{contentButtons(scene.media, scene.playing).map(button)}</div>
    </div>
  )
}
