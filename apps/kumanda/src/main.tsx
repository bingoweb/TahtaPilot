import '@fontsource-variable/atkinson-hyperlegible-next'
import '@fontsource-variable/atkinson-hyperlegible-mono'
import '@fontsource-variable/playpen-sans'
import '@tahtapilot/theme/tokens.css'
import '@tahtapilot/assets/animations.css'
import '@tahtapilot/scenes/scenes.css'
import './app.css'

import { StrictMode, useEffect, useState } from 'react'
import { createRoot } from 'react-dom/client'
import { applyTheme, themeById } from '@tahtapilot/theme'
import { App } from './App.tsx'
import type { BoardLink } from './link/BoardLink.ts'
import { CloudLink } from './link/CloudLink.ts'
import { Pairing } from './pairing/Pairing.tsx'
import { entryRoute } from './pairing/entry.ts'

const theme = themeById(import.meta.env.VITE_TP_THEME)
const shareParam = new URLSearchParams(location.search).get('paylas')
const shareLaunch = shareParam !== null
const shareAt = shareParam !== null && /^[0-9]{13}$/.test(shareParam) ? Number(shareParam) : undefined

async function createLink(): Promise<BoardLink> {
  if (import.meta.env.DEV && new URLSearchParams(location.search).has('demo')) {
    const { DemoLink } = await import('./link/DemoLink.ts')
    return new DemoLink(theme.attentionMessage)
  }
  return new CloudLink(`${location.origin.replace(/^http/, 'ws')}/v1/controller/ws`)
}

applyTheme(document.documentElement, theme)
const paired = localStorage.getItem('tp.paired') === '1'
const route = entryRoute(paired, location.pathname)
if (route === 'app' && entryRoute(false, location.pathname) === 'redeem') {
  history.replaceState(null, '', '/')
}
const initialLink = route === 'app' ? await createLink() : null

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
createRoot(root).render(
  <StrictMode>
    <Root />
  </StrictMode>,
)

if ('serviceWorker' in navigator) {
  void navigator.serviceWorker.register('/sw.js').catch(() => {})
}
