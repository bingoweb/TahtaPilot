import { PAIRING_ID_PATTERN } from '@tahtapilot/protocol'

/**
 * A scanned code is always redeemed, also on a phone that already has a board:
 * a new board shows its digits, and a known one is picked as the last scanned
 * (D68).
 */
export function entryRoute(paired: boolean, path: string): 'app' | 'redeem' | 'scan' {
  const match = /^\/e\/([^/]+)$/.exec(path)
  if (match?.[1] && PAIRING_ID_PATTERN.test(match[1])) return 'redeem'
  return paired ? 'app' : 'scan'
}
