// Test-only instrumentation. Count entry to a generator, not enumeration of
// a menu, construction of a generator or lookup of a card in the registry.
import { registry } from '../../registry.ts'
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'

export const hooks = new Set()
const entered = new Set()
const wrap = (key, effect) => {
  hooks.add(key)
  return function* (...args) {
    entered.add(key)
    return yield* effect(...args)
  }
}
for (const [id, original] of Object.entries(registry)) {
  const def = registry[id] = { ...original }
  for (const k of [
    'play', 'payExtra', 'variableCost', 'install', 'rez', 'additionalRezCost', 'payRez',
    'beforeScore', 'score', 'beforeSteal', 'steal', 'access', 'trash', 'encounter', 'empty',
  ]) {
    if (def[k]) def[k] = wrap(id + '/' + k, def[k])
  }
  if (def.on) {
    def.on = Object.fromEntries(Object.entries(def.on).map(([k, f]) => [k, wrap(id + '/on.' + k, f)]))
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

if (process.env.NR_HOOK_DIR) process.on('exit', () => {
  writeFileSync(join(process.env.NR_HOOK_DIR, String(process.pid)), JSON.stringify([...entered]))
})
