import { describe, expect, it } from 'vitest'
import { boardFacts, orderNewBoards } from './boards.ts'

describe('new boards', () => {
  it('orders online boards first and most recently seen first', () => {
    const boards = [
      { id: 'offline', online: false, version: '', seen: 30 },
      { id: 'older', online: true, version: '', seen: 10 },
      { id: 'newer', online: true, version: '', seen: 20 },
    ]
    expect(orderNewBoards(boards).map((board) => board.id)).toEqual(['newer', 'older', 'offline'])
  })

  it('shows only available facts', () => {
    expect(boardFacts({ model: 'ETAP', serial: '123', address: '192.0.2.1' })).toEqual(['ETAP', 'Seri no: 123', 'Adres: 192.0.2.1'])
    expect(boardFacts({ model: null, serial: null, address: null })).toEqual([])
  })
})
