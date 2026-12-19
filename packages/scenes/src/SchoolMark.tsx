import type { ThemePack } from '@tahtapilot/theme'

export function SchoolMark({ theme, size }: { theme: ThemePack; size: number }) {
  if (theme.logoUrl) {
    return <img className="tp-school-mark" src={theme.logoUrl} alt={theme.schoolName} style={{ height: `${size}px`, width: 'auto' }} />
  }
  return <span className="tp-school-mark tp-school-mark--text" aria-label={theme.schoolName} style={{ width: `${size}px`, height: `${size}px`, fontSize: `${size * 0.4}px` }}>{theme.shortMark}</span>
}
