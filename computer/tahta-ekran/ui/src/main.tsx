import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import '@fontsource-variable/ibm-plex-sans/wght.css'
import '@tahtapilot/theme/tokens.css'
import '@tahtapilot/assets/animations.css'
import './app.css'
import { App } from './App.tsx'
import { start } from './state.ts'

// In a browser there is no window around the page: a board that is made up.
if (import.meta.env.DEV && !('ipc' in globalThis)) (await import('./mock.ts')).install()

start()
const root = document.getElementById('root')
if (!root) throw new Error('no root')
createRoot(root).render(<StrictMode><App /></StrictMode>)
