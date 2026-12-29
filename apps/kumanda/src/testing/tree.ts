import { isValidElement, type ComponentChildren, type VNode } from 'preact'

export type Element = VNode<{ children?: ComponentChildren; [key: string]: unknown }>

/** Every element of a tree, parents before their children; a component in it is not called. */
export function elements(node: ComponentChildren): Element[] {
  if (Array.isArray(node)) return node.flatMap(elements)
  if (!isValidElement(node)) return []
  const element = node as Element
  return [element, ...elements(element.props.children)]
}

/** Presses a button; one that is not there fails the test. */
export function press(button: Element | undefined): void {
  (button?.props.onClick as () => void)()
}
