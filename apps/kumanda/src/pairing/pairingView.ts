import { strings } from '@tahtapilot/theme'
import type { PairingResult } from './pairingApi.ts'

export type ErrorKind = 'gone' | 'expired' | 'rejected' | 'rate' | 'network'
export type ErrorView = { banner: string; heading: string; body: string; note: string | null }

/** 1.8f: what screen E shows for each failure. */
export function errorView(kind: ErrorKind): ErrorView {
  const p = strings.pairing
  switch (kind) {
    case 'gone': return { banner: p.bannerGone, heading: p.errorTitle, body: p.inviteGone, note: p.noteExpired }
    case 'expired': return { banner: p.bannerExpired, heading: p.errorTitle, body: p.expired, note: p.noteExpired }
    case 'rejected': return { banner: p.bannerRejected, heading: p.errorTitle, body: p.rejected, note: p.noteRejected }
    case 'rate': return { banner: p.bannerRate, heading: p.rateTitle, body: p.rateLimited, note: null }
    case 'network': return { banner: p.bannerNetwork, heading: p.networkTitle, body: strings.connection.offline, note: null }
  }
}

/** Maps an API answer that ends pairing to its error kind (the 1.8d mapping, one screen). */
export function errorKind(result: PairingResult): ErrorKind {
  if (result.kind === 'rate') return 'rate'
  if (result.kind === 'network') return 'network'
  if (result.kind === 'ok' && result.status === 'rejected') return 'rejected'
  if (result.kind === 'ok' && result.status === 'expired') return 'expired'
  return 'gone'
}

/** The stamp's date: dd.MM of the phone's local date. */
export function stampDate(now: Date): string {
  return `${String(now.getDate()).padStart(2, '0')}.${String(now.getMonth() + 1).padStart(2, '0')}`
}
