import defaultThemeJson from '../themes/varsayilan.json'
import { parseTheme, type ThemePack } from './theme.ts'

export * from './strings.ts'
export * from './theme.ts'

const parsed = parseTheme(defaultThemeJson)
if (!parsed.ok) throw new Error(`default theme invalid: ${parsed.error}`)

/** Neutral theme for development builds and unknown theme ids; production picks VITE_TP_THEME (Adım 1.15). */
export const defaultTheme: ThemePack = parsed.theme

const packs = import.meta.glob('../themes/*.json', { eager: true, import: 'default' }) as Record<string, unknown>
const logos = import.meta.glob('../themes/*.{png,webp}', { eager: true, query: '?url', import: 'default' }) as Record<string, string>

export function themeById(id: string | undefined): ThemePack {
  if (!id) return defaultTheme
  const result = parseTheme(packs['../themes/' + id + '.json'])
  if (!result.ok) return defaultTheme
  const theme = result.theme
  if (theme.logo) {
    const logoUrl = logos['../themes/' + theme.logo]
    if (logoUrl) return { ...theme, logoUrl }
  }
  return theme
}
