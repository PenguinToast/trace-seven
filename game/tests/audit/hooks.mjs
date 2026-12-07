// Test-only instrumentation. Count entry to a generator, not enumeration of
// a menu, construction of a generator or lookup of a card in the registry.
import { registry } from '../../registry.ts'
import { writeFileSync } from 'node:fs'
import { join, relative, sep } from 'node:path'

export const hooks = new Set()
const entered = new Set()
const omitted = process.env.NR_AUDIT_OMIT
// The outcome suites run serial cases inside an isolated process per file.
// Keep their names so a reviewer can go from a handler to its assertions.
let testName
const suite = relative(process.cwd(), process.argv[1] ?? '').split(sep).join('/')
const cases = new Set()
if (process.env.NR_OUTCOMES && process.env.NODE_TEST_CONTEXT) {
  const { beforeEach, afterEach } = await import('node:test')
  beforeEach(t => { testName = t.name })
  afterEach(() => { testName = undefined })
}
function hit(key) {
  entered.add(key)
  if (testName) cases.add(JSON.stringify([key, suite, testName]))
}
const wrap = (key, effect) => {
  hooks.add(key)
  // Keep trigger ordering and run-target metadata attached to the effect.
  return Object.assign(function* (...args) {
    if (key === omitted) return 0
    hit(key)
    return yield* effect(...args)
  }, effect)
}
function instrument(id, original) {
  const def = registry[id] = { ...original }
  for (const k of [
    'play', 'payExtra', 'install', 'rez', 'additionalRezCost', 'payRez',
    'beforeScore', 'score', 'beforeSteal', 'steal', 'access', 'trash', 'encounter', 'empty',
  ]) {
    if (def[k]) def[k] = wrap(id + '/' + k, def[k])
  }
  if (def.variableCost) {
    const key = id + '/variableCost'
    hooks.add(key)
    def.variableCost = (...args) => {
      const cost = original.variableCost(...args)
      if (key === omitted) return { ...cost, max: 0 }
      hit(key)
      return cost
    }
  }
  if (def.on) {
    def.on = Object.fromEntries(Object.entries(def.on).map(([k, f]) => [k, wrap(id + '/on.' + k, f)]))
  }
  if (def.replacementSub) {
    def.replacementSub = { ...def.replacementSub, effect: wrap(id + '/replacementSub', def.replacementSub.effect) }
  }
  if (def.breaker?.onBreak) {
    def.breaker = { ...def.breaker, onBreak: wrap(id + '/breaker.onBreak', def.breaker.onBreak) }
  }
  for (const k of ['abilities', 'handAbilities', 'discardAbilities', 'accessAbilities']) {
    if (!def[k]) continue
    const key = id + '/' + k
    hooks.add(key)
    def[k] = (...args) => original[k](...args).map(option => {
      for (const method of ['exec', 'breakSelected'])
        if (option[method]) option[method] = wrap(key, option[method])
      return option
    })
  }
  if (Array.isArray(def.subs)) {
    def.subs = def.subs.map((f, i) => wrap(id + '/sub.' + (i + 1), f))
  } else if (def.subs) {
    const key = id + '/dynamicSub'
    hooks.add(key)
    def.subs = (...args) => original.subs(...args).map(s => ({ ...s, effect: wrap(key, s.effect) }))
  }
}

if (process.env.NR_MODIFIER_AUDIT) {
  const { modifiers } = await import('./modifiers.mjs')
  modifiers(registry, hooks, hit, omitted)
} else {
  for (const [id, original] of Object.entries(registry)) instrument(id, original)
}

if (process.env.NR_HOOK_DIR) process.on('exit', () => {
  const results = process.env.NR_OUTCOMES ? cases : entered
  writeFileSync(join(process.env.NR_HOOK_DIR, String(process.pid)), JSON.stringify([...results]))
})
