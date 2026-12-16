import '@fontsource-variable/ibm-plex-sans'
import '@tahtapilot/theme/tokens.css'
import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { LabApp } from './LabApp.tsx'
import './lab.css'

const root = document.getElementById('root')
if (!root) throw new Error('#root missing')
createRoot(root).render(
  <StrictMode>
    <LabApp />
  </StrictMode>,
)
