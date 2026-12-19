import { render } from 'preact'
import '@fontsource-variable/ibm-plex-sans/wght.css'
import '@fontsource/ibm-plex-mono/latin-400.css'
import '@fontsource/ibm-plex-mono/latin-600.css'
import '@fontsource/ibm-plex-mono/latin-ext-400.css'
import '@fontsource/ibm-plex-mono/latin-ext-600.css'
import '@tahtapilot/theme/tokens.css'
import './terminal.css'
import '@tahtapilot/assets/animations.css'
import './app.css'
import { App } from './App.tsx'
import { start } from './state.ts'

// In a browser there is no window around the page: a board that is made up.
if (import.meta.env.DEV && !('ipc' in globalThis)) (await import('./mock.ts')).install()

start()
const root = document.getElementById('root')
if (!root) throw new Error('no root')
render(<App />, root)
