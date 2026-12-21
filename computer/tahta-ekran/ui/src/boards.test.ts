import { describe, expect, it } from 'vitest'
import { boardFacts, boardsToAsk, orderNewBoards } from './boards.ts'

describe('new boards', () => {
  it('asks a failed board on the next list, but never an answered, known or offline board', () => {
    const found = ['failed', 'answered', 'known', 'offline'].map((id) => ({ id, online: id !== 'offline', version: '', seen: null }))
    const asked = new Set(['failed', 'answered'])
    expect(boardsToAsk(found, ['known'], asked)).toEqual([])
    asked.delete('failed')
    expect(boardsToAsk(found, ['known'], asked).map((board) => board.id)).toEqual(['failed'])
    expect([...asked]).toEqual(['answered'])
  })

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
