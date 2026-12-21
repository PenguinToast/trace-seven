// One target per game effect, modifier or rule-bearing property. Timing
// predicates, presentation, AI hints, smart stops and restore metadata
// describe existing effects and are not counted as separate abilities.
import { registry } from '../../registry.ts'
import { board, add, install } from '../rulings/legacyBoardHelpers.ts'
import { cards, identityDeckRules } from '../../catalog.ts'
import { ruleIndex } from '../../engine/ruleIndex.ts'

const effects = new Set(
  (
    'play payExtra install uninstall rez beforeScore score beforeSteal steal access trash encounter empty ' +
    'spentVirus ambush trashHQ expend'
  ).split(' '),
)
const menus = new Set('abilities handAbilities discardAbilities accessAbilities grantHost'.split(' '))
const auxiliary = new Set(
  (
    'ai runnerPayoff when legacyStolenActive resumeStackSearch interrupted turnLimits runLimits firstTrigger choice ' +
    'orderText strengthReminder strengthLabel smartStop smartRez smartBluff rezBluff purgeBefore fundsRez onSmartPass ' +
    'carryFromDiscard carryFromStart responseInstall installCostResets demandsRunnerClicks approachTargets breachPreview ' +
    'extraOnMultiAccess boostsAdvancedIce chargeBefore threatensTurnStartDamage usesAdvancementsAtTurnStart ' +
    'changesTurnStartAdvancements readsStackAtTurnStart readsStackOnSuccess iceRemoval damageThreat emergencyGain ' +
    'installBefore needsEncounterCredits pumpTarget pumpBenefit accessBonus stealLabel rezMarkPrefix scoreEffect overadvanceBenefit ' +
    'previewSubs quickAbility couldReact declineRest identityAbility tagsBeforeAccess lockdown creditUpkeep hosts firstDamage remembersRuns remembersRunnerTurn ' +
    'remembersScore remembersClickBreak hostedCondition trashesForPayment'
  ).split(' '),
)

export function instrument(visit, inspect) {
  const keys = new Set()
  const index = ruleIndex()
  const dynamicRows = new WeakMap()
  const dynamic = {
    winchester: ['trash-program', 'trash-hardware', 'end-run'],
    blockchain: ['credit', 'transaction', 'end-run'],
    news_hound: ['trace', 'end-run'],
    envelopment: ['end-run', 'trash-self'],
  }
  const example = board()
  install(example, 'ice_wall', 'rd')
  for (const [id, card] of Object.entries(cards)) {
    if (!card.formats.includes('unlimited')) continue
    const d = registry[id] ? (registry[id] = { ...registry[id] }) : {}
    const key = path => {
      const k = id + '/' + path
      keys.add(k)
      return k
    }
    const effect = (k, fn) => {
      inspect?.effects.add(k)
      return Object.assign(function* (...args) {
        if (visit(k)) return 0
        const flow = fn(...args)
        return yield* (inspect ? inspect.observe(k, flow, args[0]) : flow)
      }, fn)
    }
    const prop = (obj, name, path = name, replacement) => {
      const k = key(path),
        value = obj[name]
      Object.defineProperty(obj, name, {
        configurable: true,
        enumerable: true,
        get() {
          return visit(k) ? replacement : value
        },
      })
    }
    for (const name of Object.keys(identityDeckRules[id] ?? {})) prop(identityDeckRules[id], name, 'deck.' + name)
    if (card.type !== 'identity' && card.copies !== 3) prop(card, 'copies', 'deck.copies', 3)
    const subtypes = card.subtypes
    const changes = ['alliance', 'region', 'console', 'terminal', 'lockdown', 'current', 'double', 'triple']
      .filter(t => subtypes.includes(t))
      .map(t => [key(t === 'alliance' ? 'deck.alliance' : 'shared.' + t), subtypes.filter(s => s !== t)])
    if (changes.length)
      Object.defineProperty(card, 'subtypes', {
        enumerable: true,
        configurable: true,
        get() {
          for (const [k, others] of changes) if (visit(k)) return others
          return subtypes
        },
      })
    if (id === 'sunny_lebeau_security_specialist') prop(card, 'link', 'base.link', 0)
    if (id === 'vanity_project') {
      prop(card, 'points', 'base.points', 3)
      prop(card, 'advancement', 'base.advancement', 5)
    }
    for (const [name, value] of Object.entries(d)) {
      if (value === undefined || auxiliary.has(name) || name.startsWith('tracks')) continue
      // These descriptors do not add independent game effects. DHEGDHEER
      // uses the same host predicate for its discount. Disposable breakers
      // break only through their activated ability. On the Lam is a hosted
      // condition, and trashes itself the first time it prevents damage.
      if (name === 'programHost' && id === 'dhegdheer') continue
      if (name === 'breaker' && !value.pump && !value.breaks && ['crowbar', 'spike', 'shiv'].includes(id)) continue
      if (name === 'paidPrevention' && id === 'on_the_lam') continue
      if (effects.has(name)) d[name] = effect(key(name), value)
      else if (name === 'on' || name === 'mod') {
        d[name] = { ...value }
        for (const [k, fn] of Object.entries(value)) {
          if (name === 'mod') prop(d.mod, k, 'mod.' + k, () => 0)
          else d.on[k] = effect(key('on.' + k), fn)
        }
      } else if (name === 'modes') {
        const build = value.build
        const keys = Object.fromEntries(Object.keys(build(example, add(example, id))).map(m => [m, key('mode.' + m)]))
        for (const k of Object.values(keys)) inspect?.effects.add(k)
        value.build = (...args) =>
          Object.fromEntries(
            Object.entries(build(...args)).map(([m, choice]) => {
              if (!keys[m]) throw Error('Unknown printed mode ' + id + '/' + m)
              return [m, { ...choice, effect: effect(keys[m], choice.effect) }]
            }),
          )
      } else if (menus.has(name)) {
        const parts = Array.from({ length: value.abilityCount ?? 1 }, (_, i) =>
          key(value.abilityCount > 1 ? name + '.' + (i + 1) : name),
        )
        for (const k of parts) inspect?.effects.add(k)
        d[name] = Object.assign(
          (...args) =>
            value(...args).map(o => {
              const k = parts[o.abilityOrder ?? 0] ?? parts[0]
              for (const method of ['exec', 'breakSelected']) if (o[method]) o[method] = effect(k, o[method])
              return o
            }),
          value,
        )
      } else if (name === 'subs' && Array.isArray(value)) {
        for (const [i, fn] of value.entries()) {
          const path = 'sub.' + (i + 1)
          inspect?.effects.add(id + '/' + path)
          const e = Object.assign(function* () {
            return 0
          }, fn)
          // Endless Hunger and Ravana compare declarations by identity.
          // Keep their original functions, including copied rows, on every
          // baseline. A mutant changes the effect but keeps its position.
          prop(value, i, path, e)
          prop(index.subroutine([id, i + 1]), 'effect', path, e)
          prop(index.subroutine([id, 'copy-' + (i + 1)]), 'effect', path, e)
        }
      } else if (name === 'subs') {
        const parts = dynamic[id]
        for (const part of parts ?? ['']) {
          const k = key('dynamicSub' + (part && '.' + part))
          inspect?.effects.add(k)
        }
        d.subs = (...args) => {
          const rows = value(...args)
          const supplied = inspect && new Map()
          if (supplied && args[1]) inspect.dynamicRows.set(args[1], supplied)
          for (const row of rows) {
            const part = parts && index.subroutines.get(row).ref[1]
            if (part && !parts.includes(part)) throw Error('Unknown dynamic row ' + id + '/' + part)
            const k = id + '/dynamicSub' + (part ? '.' + part : '')
            supplied?.set(row, k)
            const fn = dynamicRows.get(row) ?? row.effect
            dynamicRows.set(row, fn)
            row.effect = visit(k)
              ? Object.assign(function* (g, p, ...rest) {
                  if (p.id === id) return 0
                  return yield* fn(g, p, ...rest)
                }, fn)
              : fn
          }
          return rows
        }
      } else if (name === 'settleBreach') {
        const k = key(name)
        index.breachEffects[index.breachEffects.indexOf(value)] = d[name] = (...args) => {
          if (!visit(k)) return value(...args)
        }
      } else if (name === 'breaker') {
        d.breaker = { ...value }
        if (value.onBreak) d.breaker.onBreak = effect(key('breaker.onBreak'), value.onBreak)
        if (value.pump) prop(d.breaker, 'pump', 'breaker.pump', 0)
        prop(d, 'breaker')
      } else if (name === 'traces') {
        for (const [i, trace] of Object.entries(value)) {
          for (const branch of ['success', 'failure'])
            if (trace[branch] && !/\{\s*\}$/.test(trace[branch].toString()))
              trace[branch] = effect(key('trace.' + i + '.' + branch), trace[branch])
        }
      } else if (name === 'psi') value.resolve = effect(key('psi'), value.resolve)
      else if (name === 'replacementSub' || name === 'paidIdentity') value.effect = effect(key(name), value.effect)
      else if (name === 'variableCost') prop(d, name, name, (...args) => ({ ...value(...args), max: 0 }))
      else if (name === 'iceBreakCount' && value === 1) prop(d, name, name, 2)
      else prop(d, name)
    }
  }
  return keys
}
