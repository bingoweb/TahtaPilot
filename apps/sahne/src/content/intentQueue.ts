export function createIntentQueue(): (task: () => Promise<void> | void) => Promise<void> {
  let chain: Promise<void> = Promise.resolve()
  return (task) => {
    chain = chain.then(task).catch(() => {})
    return chain
  }
}
