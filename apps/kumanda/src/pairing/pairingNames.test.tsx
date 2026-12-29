import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { defaultTheme, strings } from '@tahtapilot/theme'
import { focusOnMount } from '../motion.ts'
import { deviceKey } from '../link/deviceKey.ts'
import { Pairing } from './Pairing.tsx'
import { redeem } from './pairingApi.ts'
import { hooks } from '../testing/hooks.ts'
import { elements, press, type Element } from '../testing/tree.ts'

const asked = vi.hoisted(() => ({ effects: [] as (() => void)[] }))

vi.mock('preact/hooks', async (importOriginal) => ({
  ...await importOriginal<typeof import('preact/hooks')>(),
  ...(await import('../testing/hooks.ts')).faked,
  useEffect: (effect: () => void) => { asked.effects.push(effect) },
}))

vi.mock('./pairingApi.ts', () => ({
  redeem: vi.fn(),
  pairingStatus: vi.fn(),
}))

vi.mock('../link/deviceKey.ts', () => ({
  deviceKey: vi.fn(async () => ({ key: 'test' })),
}))

function screen(): Element[] {
  hooks.index = 0
  asked.effects = []
  const tree = elements(Pairing({ theme: defaultTheme, onStart: () => {} }))
  for (const effect of asked.effects) effect()
  return tree
}

function chips(tree: Element[]): Element[] {
  return tree.filter((node) =>
    node.type === 'button' && node.props.className === 'k-suggest__chip tp-press')
}

function nameInput(tree: Element[]): Element {
  const input = tree.find((node) => node.type === 'input' && node.props.name === 'deviceName')
  if (!input) throw new Error('device name input missing')
  return input
}

function connectButton(): Element | undefined {
  return screen().find((node) => node.type === 'button' && node.props.children === strings.pairing.connect)
}

/** Types into a field, and tells what the field shows afterwards. */
function type(field: Element | undefined, value: string): string {
  const currentTarget = { value }
  ;(field?.props.onInput as (event: { currentTarget: { value: string } }) => void)({ currentTarget })
  return currentTarget.value
}

function submit() {
  const form = screen().find((node) => node.type === 'form')
  ;(form?.props.onSubmit as (event: { preventDefault: () => void }) => void)({ preventDefault: () => {} })
}

beforeEach(() => {
  hooks.values = []
  vi.stubGlobal('location', { pathname: '/e/AaBb0123_-AaBb0123_-Aa' })
  vi.clearAllMocks()
})

afterEach(() => vi.unstubAllGlobals())

describe('pairing name suggestions', () => {
  it('chip fills the name', () => {
    const suggestions = [strings.pairing.suggestTeacher, strings.pairing.suggestLesson]
    expect(chips(screen()).map((chip) => chip.props.children)).toEqual(suggestions)
    const focus = vi.fn()
    ;(connectButton()?.ref as { current: unknown }).current = { focus }
    for (const [index, text] of suggestions.entries()) {
      press(chips(screen())[index])
      expect(nameInput(screen()).props.value).toBe(text)
    }
    expect(focus).toHaveBeenCalledTimes(2)
  })

  it('chip does not submit', () => {
    const buttons = chips(screen())
    expect(buttons).toHaveLength(2)
    for (const button of buttons) {
      expect(button.props.type).toBe('button')
      press(button)
    }
    expect(redeem).not.toHaveBeenCalled()
    expect(connectButton()?.props.type).toBe('submit')
  })

  it('a name of spaces cannot be sent', () => {
    type(nameInput(screen()), '   ')
    expect(connectButton()?.props.disabled).toBe(true)
  })

  it('name is trimmed before it is sent', async () => {
    vi.mocked(redeem).mockReturnValue(new Promise(() => {}))
    type(nameInput(screen()), '   ')
    submit()
    expect(redeem).not.toHaveBeenCalled()
    type(nameInput(screen()), '  Ayşe ')
    submit()
    await vi.waitFor(() => expect(redeem).toHaveBeenCalled())
    expect(redeem).toHaveBeenCalledWith(expect.anything(), 'Ayşe', expect.anything())
  })

  it('a phone that cannot keep its key says so and may try again', async () => {
    vi.mocked(deviceKey).mockRejectedValueOnce(new Error('full'))
    type(nameInput(screen()), 'Ayşe')
    submit()
    await vi.waitFor(() => expect(hooks.values).toContain(strings.pairing.noKey))
    expect(redeem).not.toHaveBeenCalled()
    expect(screen().some((node) => node.type === 'form')).toBe(true)
  })

  it('the code field keeps four digits and nothing else', () => {
    screen()
    hooks.values[0] = 'code'
    const field = () => screen().find((node) => node.type === 'input' && node.props.name === 'code')
    expect(field()?.ref).toBe(focusOnMount)
    expect(type(field(), 'a')).toBe('')
    expect(type(field(), '12b3')).toBe('123')
    // A fifth digit leaves the state as it was: the field itself must drop it.
    expect(type(field(), '12345')).toBe('1234')
    expect(field()?.props.value).toBe('1234')
  })

  it('placeholder shown when empty', () => {
    const tree = screen()
    expect(nameInput(tree).props).toMatchObject({
      value: '',
      placeholder: 'Örnek: Ayşe Öğretmen',
      enterKeyHint: 'go',
      autoCapitalize: 'words',
      maxLength: 40,
    })
    expect(tree.find((node) => node.props.className === 'k-pair__count')?.props.children).toBe('0/40')
  })
})
