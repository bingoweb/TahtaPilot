import type { BoardFacts, NewBoard } from './types.ts'

export const orderNewBoards = (boards: NewBoard[]): NewBoard[] =>
  boards.toSorted((a, b) => Number(b.online) - Number(a.online) || (b.seen ?? 0) - (a.seen ?? 0))

export const boardFacts = (facts: BoardFacts): string[] =>
  [facts.model, facts.serial && `Seri no: ${facts.serial}`, facts.address && `Adres: ${facts.address}`].filter((part): part is string => Boolean(part))
