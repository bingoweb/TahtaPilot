import type { BoardFacts, NewBoard } from './types.ts'

export const boardsToAsk = (found: NewBoard[], known: string[], asked: ReadonlySet<string>): NewBoard[] =>
  found.filter((board) => board.online && !known.includes(board.id) && !asked.has(board.id))

export const orderNewBoards = (boards: NewBoard[]): NewBoard[] =>
  boards.toSorted((a, b) => Number(b.online) - Number(a.online) || (b.seen ?? 0) - (a.seen ?? 0))

const LONG_AWAY = 30 * 86_400
/** Without those that are offline and were last seen more than 30 days ago, or never; `now` in seconds. */
export const recent = (boards: NewBoard[], now: number): NewBoard[] =>
  boards.filter((board) => board.online || (board.seen !== null && now - board.seen <= LONG_AWAY))

/** The ids with this one a place further up. */
export function raised(ids: string[], id: string): string[] {
  const at = ids.indexOf(id)
  return at < 1 ? ids : [...ids.slice(0, at - 1), id, ...ids.slice(at - 1).filter((one) => one !== id)]
}

export const boardFacts = (facts: BoardFacts): string[] =>
  [facts.model, facts.serial && `Seri no: ${facts.serial}`, facts.address && `Adres: ${facts.address}`].filter((part): part is string => Boolean(part))
