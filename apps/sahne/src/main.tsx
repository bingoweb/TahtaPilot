import '@fontsource-variable/inter'
import '@tahtapilot/theme/tokens.css'
import '@tahtapilot/assets/animations.css'
import '@tahtapilot/scenes/scenes.css'
import './app.css'

import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { applyTheme, defaultTheme } from '@tahtapilot/theme'
import { windowRole } from './bridge.ts'
import { HandleWindow } from './HandleWindow.tsx'
import { StageWindow } from './StageWindow.tsx'

// TODO(faz-1): theme comes from the daemon's IPC "welcome" frame.
const theme = defaultTheme
applyTheme(document.documentElement, theme)

const role = windowRole()
document.documentElement.dataset.role = role

const root = document.getElementById('root')
if (!root) throw new Error('#root missing')
createRoot(root).render(
  <StrictMode>{role === 'handle' ? <HandleWindow theme={theme} /> : <StageWindow theme={theme} />}</StrictMode>,
)
