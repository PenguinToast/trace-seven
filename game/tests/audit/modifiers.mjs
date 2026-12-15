// Unlike triggered effects, passive abilities are read by the engine during
// legality, pricing and value calculations. Record each non-default result
// and test whether removing just that property changes an asserted outcome.
const permissions = ['canSteal', 'location']
const values = [
  'strength', 'requirement', 'cost', 'discountPerProgram', 'hostDiscount', 'runClicks',
  'runCost', 'runRestriction', 'playRestriction', 'rezRestriction', 'scoreRestriction', 'stealFee', 'rezDiscount', 'creditFor', 'rezAsNonIce', 'blocksSubSpending', 'playWarning',
]
const limits = ['maxPrintedBreak']
const properties = [
  'breaker', 'persistent', 'recurring', 'iceBreakCost', 'iceBreakRestriction', 'stolenActive', 'revealFromRD',
  'advanceable', 'hostIce', 'faceup', 'blanksIdentities', 'suppressHost', 'removeOnUninstall',
  'oncePerTrash', 'nonTrashAccess', 'printedSubs', 'discardTriggers', 'paidPrevention',
]

export function modifiers(registry, hooks, hit, omitted) {
  for (const [id, def] of Object.entries(registry)) {
    function track(object, name, active, prefix = '') {
      if (!Object.hasOwn(object, name)) return
      const key = id + '/' + prefix + name
      const original = object[name]
      hooks.add(key)
      if (key === omitted) delete object[name]
      else if (active) {
        object[name] = (...args) => {
          const value = original(...args)
          if (active(value)) hit(key)
          return value
        }
      } else {
        Object.defineProperty(object, name, {
          configurable: true, enumerable: true, get() { hit(key); return original },
        })
      }
    }
    if (def.mod) {
      def.mod = { ...def.mod }
      for (const name of Object.keys(def.mod)) track(def.mod, name, Boolean, 'mod.')
    }
    for (const name of permissions) track(def, name, value => !value)
    for (const name of values) track(def, name, Boolean)
    for (const name of limits) track(def, name, Number.isFinite)
    for (const name of properties) track(def, name)
    track(def, 'addedToScore', () => true)
  }
}
