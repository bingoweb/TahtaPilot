import '@fontsource-variable/inter'
import '@tahtapilot/theme/tokens.css'
import '@tahtapilot/assets/animations.css'
import '@tahtapilot/scenes/scenes.css'
import './app.css'

import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { applyTheme, themeById } from '@tahtapilot/theme'
import { App } from './App.tsx'
import type { BoardLink } from './link/BoardLink.ts'
import { CloudLink } from './link/CloudLink.ts'

const theme = themeById(import.meta.env.VITE_TP_THEME)

async function createLink(): Promise<BoardLink> {
  if (import.meta.env.DEV && new URLSearchParams(location.search).has('demo')) {
    const { DemoLink } = await import('./link/DemoLink.ts')
    return new DemoLink(theme.attentionMessage)
  }
  return new CloudLink(`${location.origin.replace(/^http/, 'ws')}/v1/controller/ws`)
}

applyTheme(document.documentElement, theme)
const link = await createLink()

const root = document.getElementById('root')
if (!root) throw new Error('#root missing')
createRoot(root).render(
  <StrictMode>
    <App link={link} theme={theme} />
  </StrictMode>,
)
