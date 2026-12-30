import { newIntentId, STATE_MODEL, TAP_STEPS, type AckEnvelope, type BoardStateV2, type PhoneIntentV2, type ProgramKind, type WindowInfo } from '@tahtapilot/protocol'
import type { BoardLink, LinkStatus, ScreenFrame, UploadMeta, UploadOffer } from './BoardLink.ts'

/**
 * DEV ONLY. A pretend Pardus board (state model 2) so the phone UI can be
 * built and photographed without one. Must never ship in a production bundle
 * (main.tsx only imports it behind import.meta.env.DEV).
 */
export class DemoLink implements BoardLink {
  private state: BoardStateV2 = {
    model: STATE_MODEL,
    rev: 1,
    controller: { name: 'Ayşe Öğretmen', since: new Date().toISOString() },
    incoming: null,
    open: { materialId: 'A'.repeat(22), kind: 'slides' },
    focus: { window: '3a00004', kind: 'slides', fullscreen: false },
    windows: [
      { id: '3a00004', kind: 'slides', app: 'DesktopEditors', minimized: false },
      { id: '2c00007', kind: 'media', app: 'Celluloid', minimized: true },
      { id: '1e00003', kind: 'browser', app: 'Google-chrome', minimized: false },
    ],
    media: { status: 'paused', positionMs: 83_000, lengthMs: 241_000 },
    audio: { volume: 60, muted: false },
    screen: null,
    power: { canPowerOff: true, canReboot: true, pending: null },
  }
  private readonly listeners = new Set<(s: BoardStateV2) => void>()
  private readonly frameListeners = new Set<(f: ScreenFrame) => void>()
  private frame: ScreenFrame | null = null
  private seq = 0
  private slide = 1
  /** The last tap, drawn on the pretend screen: it shows whether the place is right. */
  private tapped: { x: number; y: number } | null = null
  private live: ReturnType<typeof setInterval> | undefined
  private powerTimer: ReturnType<typeof setTimeout> | undefined

  async send(type: PhoneIntentV2, args: Record<string, unknown> = {}): Promise<AckEnvelope> {
    const ok = this.apply(type, args)
    const id = newIntentId()
    if (!ok) return { v: 1, kind: 'ack', id, ok: false, code: 'invalid_state' }
    this.change({})
    if (type !== 'screen.view' && type !== 'lease.end') setTimeout(() => void this.shoot(), 600)
    return { v: 1, kind: 'ack', id, ok: true, rev: this.state.rev }
  }

  async requestUpload(meta: UploadMeta): Promise<UploadOffer> {
    const materialId = meta.sha256.slice(0, 22)
    if (meta.open === false) return { kind: 'dedup', materialId, open: false }
    setTimeout(() => void this.send('file.open', { materialId }), 1500)
    return { kind: 'dedup', materialId }
  }

  async requestFilm(): Promise<UploadOffer> {
    return { kind: 'error', code: 'unsupported' }
  }

  subscribe(onState: (s: BoardStateV2) => void, onStatus: (s: LinkStatus) => void): () => void {
    this.listeners.add(onState)
    onStatus('demo')
    onState(this.state)
    if (!this.frame) void this.shoot()
    return () => { this.listeners.delete(onState) }
  }

  subscribeFrames(onFrame: (f: ScreenFrame) => void): () => void {
    this.frameListeners.add(onFrame)
    if (this.frame) onFrame(this.frame)
    return () => { this.frameListeners.delete(onFrame) }
  }

  clockOffsetMs(): number {
    return 0
  }

  boardName(): string {
    return '3-A Sınıfı'
  }

  reconnect(): void {}

  private change(patch: Partial<BoardStateV2>): void {
    this.state = { ...this.state, ...patch, rev: this.state.rev + 1 }
    for (const l of this.listeners) l(this.state)
  }

  private window(id: unknown): WindowInfo | undefined {
    return this.state.windows.find((w) => w.id === id)
  }

  private focusOn(w: WindowInfo | undefined): void {
    this.state.focus = w ? { window: w.id, kind: w.kind, fullscreen: false } : null
  }

  private apply(type: PhoneIntentV2, args: Record<string, unknown>): boolean {
    const s = this.state
    switch (type) {
      case 'program.act': {
        if (!s.focus) return false
        if (s.focus.kind === 'media' && s.media) {
          const playing = args.action === 'play' || (args.action === 'toggle' && s.media.status !== 'playing')
          if (['play', 'pause', 'toggle'].includes(String(args.action))) s.media = { ...s.media, status: playing ? 'playing' : 'paused' }
        }
        if (args.action === 'next') this.slide = Math.min(this.slide + 1, 12)
        if (args.action === 'prev') this.slide = Math.max(this.slide - 1, 1)
        if (args.action === 'first') this.slide = 1
        if (args.action === 'last') this.slide = 12
        if (args.action === 'fullscreen') s.focus = { ...s.focus, fullscreen: !s.focus.fullscreen }
        if (args.action === 'close') return this.apply('window.close', { id: s.focus.window })
        return true
      }
      case 'window.focus': {
        const w = this.window(args.id)
        if (!w) return false
        s.windows = [...s.windows.filter((x) => x !== w), { ...w, minimized: false }]
        this.focusOn(s.windows.at(-1))
        return true
      }
      case 'window.minimize': {
        const w = this.window(args.id)
        if (!w) return false
        s.windows = s.windows.map((x) => (x === w ? { ...x, minimized: true } : x))
        this.focusOn(s.windows.findLast((x) => !x.minimized))
        return true
      }
      case 'window.close': {
        const w = this.window(args.id)
        if (!w) return false
        s.windows = s.windows.filter((x) => x !== w)
        if (s.open?.kind === w.kind) s.open = null
        this.focusOn(s.windows.findLast((x) => !x.minimized))
        return true
      }
      case 'desktop.show':
        s.windows = s.windows.map((x) => ({ ...x, minimized: true }))
        s.focus = null
        return true
      case 'audio.set':
        s.audio = {
          volume: typeof args.volume === 'number' ? args.volume : (s.audio?.volume ?? 50),
          muted: typeof args.muted === 'boolean' ? args.muted : (s.audio?.muted ?? false),
        }
        return true
      case 'app.launch':
        return this.launch(String(args.app) === 'google-chrome' ? 'browser' : 'other', String(args.app))
      case 'link.open':
        return this.launch('browser', 'Google-chrome')
      case 'file.open':
        s.open = { materialId: String(args.materialId), kind: 'pdf' }
        return this.launch('pdf', 'Evince')
      case 'power.off':
      case 'power.reboot': {
        if (s.power.pending) return false
        s.power = { ...s.power, pending: { action: type === 'power.off' ? 'off' : 'reboot', at: Date.now() + 30_000 } }
        this.powerTimer = setTimeout(() => this.change({ power: { ...this.state.power, pending: null } }), 30_000)
        return true
      }
      case 'power.cancel':
        clearTimeout(this.powerTimer)
        s.power = { ...s.power, pending: null }
        return true
      case 'screen.view':
        this.view(args.live === true)
        return true
      case 'screen.tap':
        this.tapped = { x: Number(args.x) / TAP_STEPS, y: Number(args.y) / TAP_STEPS }
        return true
      case 'screen.lock':
      case 'lease.end':
        return true
    }
  }

  private launch(kind: ProgramKind, app: string): boolean {
    const id = (0x4000000 + this.state.windows.length * 0x10000 + this.seq).toString(16)
    const w: WindowInfo = { id, kind, app: app.replaceAll(/[^A-Za-z0-9._-]/g, '').slice(0, 64) || 'unknown', minimized: false }
    this.state.windows = [...this.state.windows, w].slice(-30)
    this.focusOn(w)
    return true
  }

  private view(live: boolean): void {
    clearInterval(this.live)
    this.live = undefined
    void this.shoot()
    if (!live) return
    const until = Date.now() + 60_000
    this.live = setInterval(() => {
      if (Date.now() > until) {
        clearInterval(this.live)
        this.live = undefined
        this.change({ screen: this.state.screen && { ...this.state.screen, live: false } })
        return
      }
      void this.shoot()
    }, 1000)
  }

  /** Draws a pretend board screen: the front program as a plain sheet. */
  private async shoot(): Promise<void> {
    const canvas = document.createElement('canvas')
    canvas.width = 960
    canvas.height = 540
    const g = canvas.getContext('2d')
    if (!g) return
    g.fillStyle = '#2E5E8C'
    g.fillRect(0, 0, 960, 540)
    g.fillStyle = '#1B2733'
    g.fillRect(0, 510, 960, 30)
    const kind = this.state.focus?.kind
    if (kind) {
      const full = this.state.focus?.fullscreen
      const [x, y, w, h] = full ? [0, 0, 960, 540] : [80, 40, 800, 440]
      g.fillStyle = '#FFFFFF'
      g.fillRect(x, y, w, h)
      g.fillStyle = kind === 'slides' ? '#C8302A' : kind === 'media' ? '#111111' : '#1D3F9E'
      g.fillRect(x, y, w, full ? 0 : 28)
      g.fillStyle = kind === 'media' ? '#111111' : '#1E2328'
      g.font = '700 48px sans-serif'
      g.textAlign = 'center'
      if (kind === 'media') g.fillRect(x, y + 28, w, h - 28)
      g.fillStyle = kind === 'media' ? '#FFFFFF' : '#1E2328'
      g.fillText(kind === 'slides' ? `Slayt ${this.slide}` : kind === 'media' ? '▶' : 'Sayfa', x + w / 2, y + h / 2)
    }
    if (this.tapped) {
      g.fillStyle = '#C8302A'
      g.fillRect(this.tapped.x * 960 - 4, this.tapped.y * 540 - 4, 8, 8)
    }
    const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, 'image/jpeg', 0.7))
    if (!blob) return
    if (this.frame) URL.revokeObjectURL(this.frame.url)
    this.seq++
    this.frame = { seq: this.seq, url: URL.createObjectURL(blob), at: Date.now() }
    this.change({ screen: { seq: this.seq, at: Date.now(), live: this.live !== undefined } })
    for (const l of this.frameListeners) l(this.frame)
  }
}
