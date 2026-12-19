// The offline omission runner imports suites through this collector. Test
// bodies, fixtures and assertions are unchanged. The production build and
// normal tests always use node:test.
export const cases = []
export const cleanup = []
export const after = fn => cleanup.push(fn)
export const test = (name, ...args) => {
  const fn = args.at(-1)
  if (typeof fn !== 'function' || args[0]?.skip || args[0]?.todo) throw Error('Unsupported audit case: ' + name)
  cases.push({ name, fn })
}
export default test
