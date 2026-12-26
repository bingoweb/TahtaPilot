export function normalizeUrl(text: string): URL | null {
  const trimmed = text.trim()
  if (!trimmed) return null
  const hasScheme = /^[a-z][a-z0-9+.-]*:/i.test(trimmed)
  const value = hasScheme ? trimmed : 'https://' + trimmed
  if (value.length > 2048) return null
  try {
    const url = new URL(value)
    if ((url.protocol !== 'http:' && url.protocol !== 'https:') ||
      // Chrome turns a space in the host into %20 instead of refusing it.
      !url.hostname || url.hostname.includes('%') || url.href.length > 2048) return null
    return url
  } catch {
    return null
  }
}

/** The address without the end of the sentence around it. */
function withoutPunctuation(link: string): string {
  let end = link.length
  for (; end > 0; end -= 1) {
    const last = link.charAt(end - 1)
    const rest = link.slice(0, end)
    const unopened = last === ')' && rest.split(')').length > rest.split('(').length
    if (!unopened && !'.,;:!?…'.includes(last)) break
  }
  return link.slice(0, end)
}

export function firstHttpUrl(value: string): string | null {
  for (const [link] of value.matchAll(/https?:\/\/[^\s<>"'“”‘’«»]+/gi)) {
    const parsed = normalizeUrl(link === value.trim() ? link : withoutPunctuation(link))
    if (parsed) return parsed.href
  }
  return null
}
