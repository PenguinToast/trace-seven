// Test-only instrumentation. Count entry to a generator, not enumeration of
// a menu, construction of a generator or lookup of a card in the registry.
import { registry } from '../../registry.ts'
import { ruleIndex } from '../../engine/ruleIndex.ts'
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
const wrap = (name, effect) => {
  if (typeof name === 'string') hooks.add(name)
  // Keep trigger ordering and run-target metadata attached to the effect.
  return Object.assign(function* (...args) {
    const key = typeof name === 'string' ? name : name(...args)
    if (key === omitted) return 0
    hit(key)
    return yield* effect(...args)
  }, effect)
}
const dynamicRows = new WeakSet()
function instrument(id, original) {
  const def = registry[id] = { ...original }
  for (const k of [
    'play', 'payExtra', 'install', 'rez', 'additionalRezCost', 'payRez',
    'beforeScore', 'score', 'beforeSteal', 'steal', 'access', 'trash', 'encounter', 'empty',
  ]) {
    if (!def[k]) continue
    const key = id + '/' + k
    // A rez quote must emit a payment. Remove the optional quote so an
    // omission uses the normal price and can reach the outcome assertions.
    if (key === omitted && (k === 'additionalRezCost' || k === 'payRez')) delete def[k]
    else def[k] = wrap(key, def[k])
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
  // Saved positions refer to the indexed declaration by object identity.
  // Wrap its effect without replacing the row or the printed array.
  if (def.replacementSub)
    def.replacementSub.effect = wrap(id + '/replacementSub', def.replacementSub.effect)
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
    for (const [i, effect] of def.subs.entries()) {
      const row = ruleIndex().subroutine([id, i + 1])
      row.effect = def.subs[i] = wrap(id + '/sub.' + (i + 1), effect)
    }
  } else if (def.subs) {
    hooks.add(id + '/dynamicSub')
    def.subs = (...args) => {
      const rows = original.subs(...args)
      // Multiple ice can grant the same variable end-the-run declaration.
      for (const row of rows) if (!dynamicRows.has(row)) {
        dynamicRows.add(row)
        row.effect = wrap((_g, ice) => ice.id + '/dynamicSub', row.effect)
      }
      return rows
    }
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
