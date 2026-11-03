import { useEffect, useRef, useState, type PointerEvent } from 'react'
import { convertFileSrc } from '@tauri-apps/api/core'
import { Icon } from '@tahtapilot/assets/react'
import type { BoardState, IntentType } from '@tahtapilot/protocol'
import { strings } from '@tahtapilot/theme'
import { clampPan, contentButtons, fitToStage, playFailure } from './contentModel.ts'
import { createPdfBackend } from './pdfDoc.ts'
import { loadMediaUrl } from './mediaUrl.ts'

export type VaultEntry = { path: string; media: string }
type Content = Extract<BoardState['scene'], { kind: 'content' }>
type PdfDocument = Awaited<ReturnType<ReturnType<typeof createPdfBackend>['open']>>
type Dispatch = (type: IntentType, args?: Record<string, unknown>) => void

export function ContentStage({ scene, entry, dispatch }: { scene: Content; entry: VaultEntry | null; dispatch: Dispatch }) {
  const root = useRef<HTMLDivElement>(null)
  const canvas = useRef<HTMLCanvasElement>(null)
  const video = useRef<HTMLVideoElement>(null)
  const audio = useRef<HTMLAudioElement>(null)
  const drag = useRef<{ id: number; x: number; y: number; startX: number; startY: number } | null>(null)
  const [document, setDocument] = useState<PdfDocument | null>(null)
  const [error, setError] = useState(false)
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
      play: strings.tools.timerResume, pause: strings.tools.timerPause }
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

  return (
    <div ref={root} className="s-content" data-media={scene.media} onPointerDown={onPointerDown}
      onPointerMove={onPointerMove} onPointerUp={onPointerEnd} onPointerCancel={onPointerEnd}>
      {error ? <div className="s-content__error"><Icon name="uyari" size={96} />{strings.content.openFailed}</div> : (
        <>
          {scene.media === 'pdf' && <div className="s-content__media tp-page-turn" key={scene.page}
            style={{ transform: `translate(${pan.x}px, ${pan.y}px) scale(${scene.zoom})` }}>
            <canvas ref={canvas} />
          </div>}
          {scene.media === 'image' && path && <div className="s-content__media"
            style={{ transform: `translate(${pan.x}px, ${pan.y}px) scale(${scene.zoom})` }}>
            <img src={path} alt="" onLoad={(event) => onImageLoad(event.currentTarget)} onError={() => setError(true)} />
          </div>}
          {scene.media === 'video' && mediaUrl && <video ref={video} src={mediaUrl} playsInline
            className="s-content__video" onEnded={() => dispatch('content.pause')} onError={() => setError(true)} />}
          {scene.media === 'audio' && path && <div className="s-content__audio">
            <Icon name="ses" size={160} />
            {mediaUrl && <audio ref={audio} src={mediaUrl} onEnded={() => dispatch('content.pause')} onError={() => setError(true)} />}
          </div>}
        </>
      )}
      <div className="s-content__buttons">{contentButtons(scene.media, scene.playing).map(button)}</div>
    </div>
  )
}
