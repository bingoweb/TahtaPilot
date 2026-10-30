import { PAIRING_ID_PATTERN } from '@tahtapilot/protocol'

export function entryRoute(paired: boolean, path: string): 'app' | 'redeem' | 'scan' {
  if (paired) return 'app'
  const match = /^\/e\/([^/]+)$/.exec(path)
  return match?.[1] && PAIRING_ID_PATTERN.test(match[1]) ? 'redeem' : 'scan'
}
