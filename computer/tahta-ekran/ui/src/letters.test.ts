import { expect, test } from 'vitest'
import { letters, nextCover } from './letters.ts'

const points = (...lights: number[]) => new Uint8ClampedArray(lights.flatMap((l) => [l, l, l, 255]))

test('the darkest place stays empty, the lightest is full', () => {
  expect(letters(points(0, 255, 128, 0), 2)).toEqual([' @', '+ '])
})

test('a pale picture still uses every letter there is', () => {
  expect(letters(points(200, 250, 226), 3)).toEqual([' @+'])
})

test('one plain colour is not torn into noise', () => {
  expect(letters(points(255, 254, 255, 254), 2)).toEqual(['@@', '@@'])
  expect(letters(points(0, 1, 0, 1), 2)).toEqual(['  ', '  '])
})

test('letters never stay over a live picture', () => {
  const cover = (live: boolean, drawn: boolean, still: boolean) => nextCover({ live, drawn, still })
  expect([cover(true, true, false), cover(false, true, false)]).toEqual(['going', 'old'])
  expect([cover(true, true, true), cover(false, true, true)]).toEqual(['none', 'old'])
  expect([cover(true, false, false), cover(false, false, false)]).toEqual(['none', 'none'])
})
