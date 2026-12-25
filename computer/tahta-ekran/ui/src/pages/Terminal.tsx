// The board's own shell, as root. It stays open while other pages are looked at.
import { useEffect, useRef, useState } from 'preact/hooks'
import { FitAddon } from '@xterm/addon-fit'
import { Terminal as Screen } from '@xterm/xterm'
import '@xterm/xterm/css/xterm.css'
import { ask, listen, push } from '../bridge.ts'
import { Button, Head } from '../parts.tsx'
import { useConnected } from '../state.ts'
import { why } from '../text.ts'

type Told = { id: number; text?: string; end?: boolean }
type Open = { screen: Screen; fit: FitAddon }

/** Only written there; Enter is the user's. */
const READY: [string, string][] = [
  ['Disk doluluğu', 'df -h /'],
  ['Bellek', 'free -h'],
  ['Ağ adresleri', 'ip -br addr'],
  ['Açık bağlantı noktaları', 'ss -tulpn'],
  ['En büyük klasörler', 'du -xh --max-depth=1 /home | sort -h'],
  ['Son açılışlar', 'last reboot | head'],
]

const bytes = (text: string) => Uint8Array.from(atob(text), (c) => c.charCodeAt(0))

function look(): Open {
  const css = getComputedStyle(document.documentElement)
  const colour = (name: string) => css.getPropertyValue(`--tp-${name}`).trim()
  const [ink, muted, green, amber, red, blue, violet, cyan] = [colour('term-ink'), colour('term-muted'), colour('term-green'), colour('term-amber'), colour('term-red'), colour('term-blue'), colour('term-violet'), colour('term-cyan')]
  const screen = new Screen({
    fontFamily: colour('mono'),
    fontSize: 16,
    lineHeight: 1.25,
    cursorBlink: !matchMedia('(prefers-reduced-motion: reduce)').matches,
    scrollback: 5000,
    allowTransparency: true,
    theme: {
      // The glass it stands in is the page's.
      background: '#00000000', foreground: ink, cursor: ink, cursorAccent: colour('term'),
      selectionBackground: blue, selectionForeground: colour('term'),
      black: colour('term-line'), brightBlack: muted, white: ink, brightWhite: ink,
      red, brightRed: red, green, brightGreen: green, yellow: amber, brightYellow: amber,
      blue, brightBlue: blue, magenta: violet, brightMagenta: violet, cyan, brightCyan: cyan,
    },
  })
  const fit = new FitAddon()
  screen.loadAddon(fit)
  return { screen, fit }
}

/** `typed`: a command from the line over the pages, once for each `turn`. */
export function Terminal({ shown, typed }: { shown: boolean; typed: { command: string; turn: number } }) {
  const box = useRef<HTMLDivElement>(null)
  const open = useRef<Open>(undefined)
  const id = useRef(0)
  const alive = useRef(false)
  const waits = useRef('')
  const connected = useConnected()
  const [ready, setReady] = useState(false)
  const [ended, setEnded] = useState('')
  const [turn, setTurn] = useState(0)

  useEffect(() => {
    let here = true
    const all = look()
    const { screen, fit } = all
    screen.attachCustomKeyEventHandler((e) => {
      const key = e.key.toLowerCase()
      // The window's own keys.
      if (key === 'f11' || key === 'f12') return false
      if (!e.ctrlKey || e.altKey) return true
      // Copying only where something is marked: otherwise Ctrl+C stops a program.
      if (key === 'c' && (e.shiftKey || screen.hasSelection())) {
        if (e.type === 'keydown') {
          document.execCommand('copy')
          screen.clearSelection()
          e.preventDefault()
        }
        return false
      }
      return key !== 'v'
    })
    screen.onData((text) => {
      if (alive.current) push('term.write', { id: id.current, text })
      else if (text === '\r') setTurn((n) => n + 1)
    })
    screen.onResize(({ cols, rows }) => alive.current && push('term.size', { id: id.current, cols, rows }))
    const stop = listen((what, data) => {
      const told = data as Told
      if (what !== 'term' || told.id !== id.current) return
      if (told.text) {
        const raw = bytes(told.text)
        screen.write(raw, () => push('term.drawn', { id: told.id, bytes: raw.length }))
      }
      if (told.end) {
        alive.current = false
        setEnded('Terminal kapandı.')
      }
    })
    const sized = new ResizeObserver(() => box.current?.offsetWidth && fit.fit())
    // Its letters are measured once, when it is opened.
    void document.fonts.load(`16px ${getComputedStyle(document.documentElement).getPropertyValue('--tp-mono')}`).finally(() => {
      if (!here || !box.current) return
      screen.open(box.current)
      fit.fit()
      sized.observe(box.current)
      open.current = all
      setReady(true)
    })
    return () => {
      here = false
      stop()
      sized.disconnect()
      if (alive.current) push('term.close', { id: id.current })
      alive.current = false
      id.current = 0
      screen.dispose()
    }
  }, [])

  useEffect(() => {
    const screen = open.current?.screen
    if (!ready || !screen) return
    if (!connected) {
      // The board ends it with the connection.
      alive.current = false
      setEnded('Bağlantı kesildi. Bağlantı gelince yeni bir terminal açılır.')
      return
    }
    const now = Date.now()
    id.current = now
    if (turn || ended) screen.reset()
    setEnded('')
    ask('term.open', { id: now, cols: screen.cols, rows: screen.rows }, false).then(
      () => {
        // Another was asked for meanwhile, or the page is gone.
        if (id.current !== now) return push('term.close', { id: now })
        alive.current = true
        // It may have been made larger meanwhile.
        push('term.size', { id: now, cols: screen.cols, rows: screen.rows })
        if (waits.current) write(waits.current)
        waits.current = ''
      },
      (error: unknown) => id.current === now && setEnded(why(error)),
    )
  }, [ready, connected, turn])

  useEffect(() => {
    if (!typed.turn) return
    if (alive.current) write(typed.command)
    else waits.current = typed.command
  }, [typed])

  useEffect(() => {
    if (shown && ready) open.current?.screen.focus()
  }, [shown, ready, turn])

  const write = (command: string) => {
    // Away with what stands there half written.
    if (alive.current) push('term.write', { id: id.current, text: `\u0015${command}` })
    open.current?.screen.focus()
  }
  return (
    <div className="y-terminal">
      <Head
        title="Terminal"
        note="Tahtanın komut satırı, tam yetkiyle. Kopyalamak için seçip Ctrl+C, yapıştırmak için Ctrl+V."
        actions={
          <Button icon="sifirla" onClick={() => {
            if (alive.current) push('term.close', { id: id.current })
            setTurn((n) => n + 1)
          }}>Yeniden başlat</Button>
        }
      />
      <div className="y-terminal__ready">
        <span>Hazır komutlar:</span>
        {READY.map(([label, command]) => (
          <button key={label} type="button" className="y-ready" title={command} onClick={() => write(command)}>{label}</button>
        ))}
        <span>Enter ile çalışır.</span>
      </div>
      <div className="y-terminal__box" ref={box} />
      {ended && (
        <div className="y-warning" role="status">
          {ended}
          {connected && <Button onClick={() => setTurn((n) => n + 1)}>Yeni terminal aç</Button>}
        </div>
      )}
    </div>
  )
}
