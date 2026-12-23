import '@fontsource-variable/ibm-plex-sans'
import '@tahtapilot/theme/fonts.css'
import '@tahtapilot/theme/tokens.css'
import '@tahtapilot/assets/animations.css'
import '@tahtapilot/scenes/scenes.css'
import './app.css'

import { useEffect, useState } from 'preact/hooks'
import { render } from 'preact'
import { applyTheme, themeById } from '@tahtapilot/theme'
import { App } from './App.tsx'
import type { BoardLink } from './link/BoardLink.ts'
import { CloudLink } from './link/CloudLink.ts'
import { Pairing } from './pairing/Pairing.tsx'
import { entryRoute } from './pairing/entry.ts'
import { keptPairing } from './pairing/pairingMemory.ts'

const theme = themeById(import.meta.env.VITE_TP_THEME)
const shareParam = new URLSearchParams(location.search).get('paylas')
const shareLaunch = shareParam !== null
const shareAt = shareParam !== null && /^[0-9]{13}$/.test(shareParam) ? Number(shareParam) : undefined

async function createLink(): Promise<BoardLink> {
  if (import.meta.env.DEV && new URLSearchParams(location.search).has('demo')) {
    const { DemoLink } = await import('./link/DemoLink.ts')
    return new DemoLink()
  }
  return new CloudLink(`${location.origin.replace(/^http/, 'ws')}/v1/controller/ws`)
}

applyTheme(document.documentElement, theme)
const paired = localStorage.getItem('tp.paired') === '1'
// A pairing that still waits for its digits comes before the app.
const initialLink = entryRoute(paired, location.pathname) === 'app' && !keptPairing() ? await createLink() : null

function Root() {
  const [link, setLink] = useState<BoardLink | null>(initialLink)
  const [forgotten, setForgotten] = useState(false)

  useEffect(() => {
    link?.onForgotten?.(() => {
      localStorage.removeItem('tp.paired')
      history.replaceState(null, '', '/')
      setForgotten(true)
      setLink(null)
    })
  }, [link])

  return link
    ? <App link={link} theme={theme} shareLaunch={shareLaunch} shareAt={shareAt} />
    : <Pairing theme={theme} forgotten={forgotten} onStart={() => { void createLink().then(setLink) }} />
}

const root = document.getElementById('root')
if (!root) throw new Error('#root missing')
render(<Root />, root)
// iPhone Safari shows a button as pressed (:active) only where the page listens for touches.
root.addEventListener('touchstart', () => {}, { passive: true })

if ('serviceWorker' in navigator) {
  void navigator.serviceWorker.register('/sw.js').catch(() => {})
}
