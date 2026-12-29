// Theme pack = everything school-specific (AGENTS.md §6.4, docs/UX.md §5).
// Code must never hard-code a school name, teacher name, logo or brand colour.

export type ThemePack = {
  id: string
  schoolName: string
  shortMark: string // 1-3 letters shown when there is no logo, e.g. "SS"
  accent: string // the colour behind shortMark
  logo?: string
  logoUrl?: string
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
  if (typeof t.accent !== 'string' || !HEX.test(t.accent)) return { ok: false, error: 'accent invalid' }
  if (t.logo !== undefined && (typeof t.logo !== 'string' || !/^[a-z0-9-]+\.(?:png|webp)$/.test(t.logo))) {
    return { ok: false, error: 'logo invalid' }
  }
  return {
    ok: true,
    theme: {
      id: t.id as string,
      schoolName: t.schoolName as string,
      shortMark: t.shortMark as string,
      accent: t.accent,
      ...(t.logo !== undefined ? { logo: t.logo } : {}),
    },
  }
}

/**
 * The interface colours are fixed (docs/DESIGN.md §2). A theme only lends its accent to the
 * school mark's text fallback.
 */
export function applyTheme(el: HTMLElement, theme: ThemePack): void {
  el.style.setProperty('--tp-school-accent', theme.accent)
}
