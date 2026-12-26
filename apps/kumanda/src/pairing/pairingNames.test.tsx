import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { isValidElement, type VNode, type ComponentChildren } from 'preact'
import { defaultTheme, strings } from '@tahtapilot/theme'
import { focusOnMount } from '../motion.ts'
import { deviceKey } from '../link/deviceKey.ts'
import { Pairing } from './Pairing.tsx'
import { redeem } from './pairingApi.ts'

const hooks = vi.hoisted(() => ({
  index: 0,
  states: [] as unknown[],
  refIndex: 0,
  refs: [] as Array<{ current: unknown }>,
  effects: [] as Array<() => void>,
}))

vi.mock('preact/hooks', async (importOriginal) => {
  const actual = await importOriginal<typeof import('preact/hooks')>()
  return {
    ...actual,
    useState: (initial: unknown) => {
      const slot = hooks.index++
      if (!(slot in hooks.states)) {
        hooks.states[slot] = typeof initial === 'function' ? (initial as () => unknown)() : initial
      }
      return [hooks.states[slot], (next: unknown) => {
        hooks.states[slot] = typeof next === 'function'
          ? (next as (value: unknown) => unknown)(hooks.states[slot]) : next
      }]
    },
    useRef: (initial: unknown) => {
      const slot = hooks.refIndex++
      if (!(slot in hooks.refs)) hooks.refs[slot] = { current: initial }
      return hooks.refs[slot]
    },
    useEffect: (effect: () => void) => { hooks.effects.push(effect) },
  }
})

vi.mock('./pairingApi.ts', () => ({
  redeem: vi.fn(),
  pairingStatus: vi.fn(),
}))

vi.mock('../link/deviceKey.ts', () => ({
  deviceKey: vi.fn(async () => ({ key: 'test' })),
}))

type Element =VNode<{ children?: ComponentChildren; [key: string]: unknown }>

function elements(node: ComponentChildren): Element[] {
  if (Array.isArray(node)) return node.flatMap(elements)
  if (!isValidElement(node)) return []
  const element = node as Element
  return [element, ...elements(element.props.children)]
}

function screen(): Element[] {
  hooks.index = 0
  hooks.refIndex = 0
  hooks.effects = []
  const tree = elements(Pairing({ theme: defaultTheme, onStart: () => {} }))
  for (const effect of hooks.effects) effect()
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

beforeEach(() => {
  hooks.index = 0
  hooks.states = []
  hooks.refIndex = 0
  hooks.refs = []
  hooks.effects = []
  vi.stubGlobal('location', { pathname: '/e/AaBb0123_-AaBb0123_-Aa' })
  vi.clearAllMocks()
})

afterEach(() => vi.unstubAllGlobals())

describe('pairing name suggestions', () => {
  it('chip fills the name', () => {
    const suggestions = [strings.pairing.suggestTeacher, strings.pairing.suggestLesson]
    expect(chips(screen()).map((chip) => chip.props.children)).toEqual(suggestions)
    const focus = vi.fn()
    const connectRef = hooks.refs[0]
    if (!connectRef) throw new Error('connect button ref missing')
    connectRef.current = { focus }
    for (const [index, text] of suggestions.entries()) {
      const chip = chips(screen())[index]
      if (!chip) throw new Error('suggestion chip missing')
      ;(chip.props.onClick as () => void)()
      const tree = screen()
      expect(nameInput(tree).props.value).toBe(text)
    }
    expect(focus).toHaveBeenCalledTimes(2)
  })

  it('chip does not submit', () => {
    const buttons = chips(screen())
    expect(buttons).toHaveLength(2)
    for (const button of buttons) {
      expect(button.props.type).toBe('button')
      ;(button.props.onClick as () => void)()
    }
    expect(redeem).not.toHaveBeenCalled()
    const connect = screen().find((node) =>
      node.type === 'button' && node.props.children === strings.pairing.connect)
    expect(connect?.props.type).toBe('submit')
  })

  it('a name of spaces cannot be sent', () => {
    const onInput = nameInput(screen()).props.onInput as (event: { currentTarget: { value: string } }) => void
    onInput({ currentTarget: { value: '   ' } })
    const connect = screen().find((node) =>
      node.type === 'button' && node.props.children === strings.pairing.connect)
    expect(connect?.props.disabled).toBe(true)
  })

  it('name is trimmed before it is sent', async () => {
    vi.mocked(redeem).mockReturnValue(new Promise(() => {}))
    const onInput = nameInput(screen()).props.onInput as (event: { currentTarget: { value: string } }) => void
    onInput({ currentTarget: { value: '   ' } })
    const blank = screen().find((node) => node.type === 'form')
    ;(blank?.props.onSubmit as (event: { preventDefault: () => void }) => void)({ preventDefault: () => {} })
    expect(redeem).not.toHaveBeenCalled()
    onInput({ currentTarget: { value: '  Ayşe ' } })
    const form = screen().find((node) => node.type === 'form')
    ;(form?.props.onSubmit as (event: { preventDefault: () => void }) => void)({ preventDefault: () => {} })
    await vi.waitFor(() => expect(redeem).toHaveBeenCalled())
    expect(redeem).toHaveBeenCalledWith(expect.anything(), 'Ayşe', expect.anything())
  })

  it('a phone that cannot keep its key says so and may try again', async () => {
    vi.mocked(redeem).mockClear()
    vi.mocked(deviceKey).mockRejectedValueOnce(new Error('full'))
    const onInput = nameInput(screen()).props.onInput as (event: { currentTarget: { value: string } }) => void
    onInput({ currentTarget: { value: 'Ayşe' } })
    const form = screen().find((node) => node.type === 'form')
    ;(form?.props.onSubmit as (event: { preventDefault: () => void }) => void)({ preventDefault: () => {} })
    await vi.waitFor(() => expect(hooks.states).toContain(strings.pairing.noKey))
    expect(redeem).not.toHaveBeenCalled()
    expect(screen().some((node) => node.type === 'form')).toBe(true)
  })

  it('the code field keeps four digits and nothing else', () => {
    screen()
    hooks.states[0] = 'code'
    const field = () => screen().find((node) => node.type === 'input' && node.props.name === 'code')
    const type = (value: string) => {
      const currentTarget = { value }
      ;(field()?.props.onInput as (event: { currentTarget: { value: string } }) => void)({ currentTarget })
      return currentTarget.value
    }
    expect(field()?.ref).toBe(focusOnMount)
    expect(type('a')).toBe('')
    expect(type('12b3')).toBe('123')
    // A fifth digit leaves the state as it was: the field itself must drop it.
    expect(type('12345')).toBe('1234')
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
