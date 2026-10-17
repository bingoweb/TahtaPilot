import defaultThemeJson from '../themes/varsayilan.json'
import { parseTheme, type ThemePack } from './theme.ts'

export * from './strings.ts'
export * from './theme.ts'

const parsed = parseTheme(defaultThemeJson)
if (!parsed.ok) throw new Error(`default theme invalid: ${parsed.error}`)

/** Neutral theme used until the board receives its theme pack (Faz 1: via IPC welcome). */
export const defaultTheme: ThemePack = parsed.theme
