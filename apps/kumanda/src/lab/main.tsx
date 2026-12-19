import '@fontsource-variable/ibm-plex-sans'
import '@tahtapilot/theme/tokens.css'

import { render } from 'preact'
import { LabApp } from './LabApp.tsx'
import './lab.css'

const root = document.getElementById('root')
if (!root) throw new Error('#root missing')
render(<LabApp />, root)
