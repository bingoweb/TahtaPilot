import { useEffect, useRef } from 'preact/hooks'
import { eye, type Gaze } from './eye.ts'
import { useBoard } from './state.ts'

/** Of one letter, in the page's pixels. */
const [WIDE, HIGH] = [5, 10]
const TONES = { white: '--tp-ink-muted', vein: '--tp-blood', iris: '--tp-lit', pupil: '--tp-page', lid: '--tp-line-strong' } as const

function draw(canvas: HTMLCanvasElement, gaze: Gaze) {
  const { clientWidth: w, clientHeight: h } = canvas
  const pen = canvas.getContext('2d')
  if (!pen || !w || !h) return
  const css = getComputedStyle(canvas)
  canvas.width = w * devicePixelRatio
  canvas.height = h * devicePixelRatio
  pen.scale(devicePixelRatio, devicePixelRatio)
  pen.font = `${HIGH}px ${css.getPropertyValue('--tp-mono')}`
  pen.textBaseline = 'top'
  const [columns, rows] = [Math.floor((w - 24) / WIDE), Math.floor((h - 16) / HIGH)]
  const [left, top] = [(w - columns * WIDE) / 2, (h - rows * HIGH) / 2]
  const inks = new Map(Object.entries(TONES).map(([tone, name]) => [tone, css.getPropertyValue(name)]))
  for (const [y, row] of eye(columns, rows, gaze).entries()) {
    for (const [x, cell] of row.entries()) {
      if (!cell) continue
      pen.fillStyle = inks.get(cell.tone) ?? ''
      pen.fillText(cell.mark, left + x * WIDE, top + y * HIGH)
    }
  }
}

/** It says nothing the words under it do not say. */
export function Eye() {
  const canvas = useRef<HTMLCanvasElement>(null)
  const connected = useBoard((s) => s.pc.down === null)
  const gaze = useRef<Gaze>({ x: 0, y: 0, open: 0 })
  useEffect(() => {
    const on = canvas.current
    if (!on) return
    const still = matchMedia('(prefers-reduced-motion: reduce)').matches
    const now = gaze.current
    const aim = { x: 0, y: 0, open: connected ? 1 : 0 }
    let frame = 0
    let last = 0
    let blink: ReturnType<typeof setTimeout> | undefined
    const step = (time: number) => {
      frame = 0
      // In steps, as all that moves here.
      if (time - last > 45) {
        last = time
        for (const key of ['x', 'y', 'open'] as const) now[key] = Math.abs(aim[key] - now[key]) < 0.04 ? aim[key] : now[key] + (aim[key] - now[key]) * 0.4
        draw(on, now)
      }
      if (now.x !== aim.x || now.y !== aim.y || now.open !== aim.open) move()
    }
    const move = () => {
      if (!frame && !document.hidden) frame = requestAnimationFrame(step)
    }
    const settle = () => {
      if (still) Object.assign(now, aim)
      draw(on, now)
    }
    const look = (e: PointerEvent) => {
      const box = on.getBoundingClientRect()
      if (!connected || !box.width) return
      aim.x = Math.max(-1, Math.min(1, (e.clientX - box.x - box.width / 2) / (innerWidth / 2)))
      aim.y = Math.max(-1, Math.min(1, (e.clientY - box.y - box.height / 2) / (innerHeight / 2)))
      move()
    }
    const later = () => {
      blink = setTimeout(() => {
        aim.open = 0
        move()
        blink = setTimeout(() => {
          aim.open = 1
          move()
          later()
        }, 420)
      }, 6000 + Math.random() * 9000)
    }
    const size = new ResizeObserver(settle)
    size.observe(on)
    void document.fonts.load(`${HIGH}px Iosevka`).finally(settle)
    if (!still) {
      addEventListener('pointermove', look)
      document.addEventListener('visibilitychange', move)
      move()
      if (connected) later()
    }
    return () => {
      size.disconnect()
      clearTimeout(blink)
      cancelAnimationFrame(frame)
      removeEventListener('pointermove', look)
      document.removeEventListener('visibilitychange', move)
    }
  }, [connected])
  return <canvas ref={canvas} className="y-eye" aria-hidden />
}
