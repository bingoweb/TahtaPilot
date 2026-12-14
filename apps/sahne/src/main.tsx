import '@fontsource-variable/atkinson-hyperlegible-next'
import '@fontsource-variable/atkinson-hyperlegible-mono'
import '@fontsource-variable/playpen-sans'
import '@tahtapilot/theme/tokens.css'
import '@tahtapilot/assets/animations.css'
import '@tahtapilot/scenes/scenes.css'
import './app.css'

import { lazy, StrictMode, Suspense, useCallback, useState } from 'react'
import { createRoot } from 'react-dom/client'
import { applyTheme, themeById, strings } from '@tahtapilot/theme'
import { windowRole } from './bridge.ts'
import { HandleWindow } from './HandleWindow.tsx'
import { installLabBindings } from './lab.ts'
import { StageWindow } from './StageWindow.tsx'

const theme = themeById(import.meta.env.VITE_TP_THEME)
applyTheme(document.documentElement, theme)

const role = windowRole()
document.documentElement.dataset.role = role

// Browser verification entry. Normal builds remove this branch and the spike chunk.
const PdfSpike = __ETAP_SPIKE__ ? lazy(() => import('./dev/PdfSpike.tsx')) : null
const FieldCenter = __FIELD_TESTS__ ? lazy(() => import('./dev/FieldCenter.tsx')) : null
function BrowserSpike() {
  const [open, setOpen] = useState(false)
  const close = useCallback(() => setOpen(false), [])
  return open && PdfSpike ? (
    <Suspense fallback={<p>{strings.pdfSpike.working}</p>}><PdfSpike onClose={close} /></Suspense>
  ) : <button className="s-btn" onClick={() => setOpen(true)}>{strings.pdfSpike.menu}</button>
}

const root = document.getElementById('root')
if (!root) throw new Error('#root missing')
createRoot(root).render(
  <StrictMode>{FieldCenter && location.hash === '#field-tests'
    ? <Suspense fallback={<p>{strings.fieldTests.saving}</p>}><FieldCenter /></Suspense>
    : __ETAP_SPIKE__ && location.hash === '#pdf-spike'
    ? <BrowserSpike />
    : role === 'handle' ? <HandleWindow theme={theme} /> : <StageWindow theme={theme} />}</StrictMode>,
)
void installLabBindings(role)
