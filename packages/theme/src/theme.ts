// Theme pack = everything school-specific (AGENTS.md §6.4, docs/UX.md §5).
// Code must never hard-code a school name, teacher name, logo or brand colour.

export type ThemePack = {
  id: string
  schoolName: string
  shortMark: string // 1-3 letters shown when there is no logo, e.g. "SS"
  attentionMessage: string // default for attention.show
  colors: {
    accent: string
    accentInk: string
    surface: string
    ink: string
  }
  logo?: string
  logoUrl?: string
  // TODO(faz-3): bellSchedule: { start: "08:30", end: "09:10" }[]
}

export type ThemeResult = { ok: true; theme: ThemePack } | { ok: false; error: string }

const HEX = /^#[0-9a-fA-F]{6}$/

/** Validate an untrusted theme JSON. */
export function parseTheme(raw: unknown): ThemeResult {
  if (typeof raw !== 'object' || raw === null) return { ok: false, error: 'theme must be an object' }
  const t = raw as Record<string, unknown>
  const str = (k: string, max: number) => typeof t[k] === 'string' && (t[k] as string).length > 0 && (t[k] as string).length <= max
  if (!str('id', 40) || !/^[a-z0-9-]+$/.test(t.id as string)) return { ok: false, error: 'id invalid' }
  if (!str('schoolName', 80)) return { ok: false, error: 'schoolName invalid' }
  if (!str('shortMark', 3)) return { ok: false, error: 'shortMark invalid' }
  if (!str('attentionMessage', 120)) return { ok: false, error: 'attentionMessage invalid' }
  const c = t.colors as Record<string, unknown> | undefined
  for (const k of ['accent', 'accentInk', 'surface', 'ink'] as const) {
    if (typeof c?.[k] !== 'string' || !HEX.test(c[k] as string)) return { ok: false, error: `colors.${k} invalid` }
  }
  const colors = c as ThemePack['colors']
  if (t.logo !== undefined && (typeof t.logo !== 'string' || !/^[a-z0-9-]+\.png$/.test(t.logo))) {
    return { ok: false, error: 'logo invalid' }
  }
  return {
    ok: true,
    theme: {
      id: t.id as string,
      schoolName: t.schoolName as string,
      shortMark: t.shortMark as string,
      attentionMessage: t.attentionMessage as string,
      colors: {
        accent: colors.accent,
        accentInk: colors.accentInk,
        surface: colors.surface,
        ink: colors.ink,
      },
      ...(t.logo !== undefined ? { logo: t.logo } : {}),
    },
  }
}

/** Apply theme colours as CSS variables on an element (usually document.documentElement). */
export function applyTheme(el: HTMLElement, theme: ThemePack): void {
  el.style.setProperty('--tp-accent', theme.colors.accent)
  el.style.setProperty('--tp-accent-ink', theme.colors.accentInk)
  el.style.setProperty('--tp-surface', theme.colors.surface)
  el.style.setProperty('--tp-ink', theme.colors.ink)
}
