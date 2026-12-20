import { expect, test } from 'vitest'
import { pathOf } from './pages.ts'

test('the top line says where one is', () => {
  expect(pathOf('overview')).toBe('tahta:~#')
  expect(pathOf('files')).toBe('tahta:~/dosyalar#')
  expect(pathOf('settings')).toBe('tahta:~/ayarlar/ses-ve-ekran#')
})
