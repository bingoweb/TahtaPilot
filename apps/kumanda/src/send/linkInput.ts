export function normalizeUrl(text: string): URL | null {
  const trimmed = text.trim()
  if (!trimmed) return null
  const hasScheme = /^[a-z][a-z0-9+.-]*:/i.test(trimmed)
  const value = hasScheme ? trimmed : 'https://' + trimmed
  if (value.length > 2048) return null
  try {
    const url = new URL(value)
    if ((url.protocol !== 'http:' && url.protocol !== 'https:') ||
      !url.hostname || url.href.length > 2048) return null
    return url
  } catch {
    return null
  }
}

export function firstHttpUrl(value: string): string | null {
  for (const match of value.matchAll(/https?:\/\/[^\s<>"']+/gi)) {
    const parsed = normalizeUrl(match[0])
    if (parsed) return parsed.href
  }
  return null
}
