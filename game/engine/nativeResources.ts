// The live Match retains disclosure, card identities and the random stream.
// Rust sees current counters and ordered slots only. Read all modifiers
// before borrowing scratch. Consume results before running another effect.
import type { DamageType, Side } from '../types.ts'
import type { Piece } from './api.ts'
import type { Match } from './match.ts'
import { nativeResources } from './native.ts'
import { def } from './pieces.ts'

const commands = { announce: 1, eligible: 2, priority: 3, settle: 4, inspection: 5, loss: 6,
  sample: 7, history: 8, tags: 9, takeTags: 10, removeTags: 11, publicity: 12 }
const damageKinds = { net: 1, meat: 2, core: 3 }
const scratch = nativeResources && new Float64Array(64)
function buffer(length: number) {
  return scratch && length <= scratch.length ? scratch : new Float64Array(length)
}
function run(op: keyof typeof commands, words: Float64Array, length: number) {
  if (nativeResources!(commands[op], words, length)) throw Error('Invalid resource command ' + op)
}

export function announce(g: Match, n: number, type: DamageType, cost: boolean, preventable: boolean, corp: boolean) {
  const f = g.flags, attempt = 'attempt:' + type
  const meatBonus = !cost && !preventable && corp && type === 'meat' && n > 0 ? g.mod('corpMeatBonus') : 0
  const trackNet = !!(n > 0 && type === 'net' && !cost && corp && g.run && !g.run.flags.firstCorpNet &&
    (g.deckIncludes('corp', d => !!d.firstNetThisRun) || g.servers.some(s => s.root.some(p => def(p).firstNetThisRun))))
  const trackAttempt = n > 0 && (g.rig.some(p => def(p).firstDamage === type) ||
    g.deckIncludes('runner', d => d.firstDamage === type))
  const coreBonus = type === 'core' && n > 0 ? g.mod('firstCoreBonus') : 0
  const trackCore = type === 'core' && n > 0 && (!!coreBonus || g.deckIncludes('corp', d => !!d.mod?.firstCoreBonus))
  if (!nativeResources) {
    const corpMeat = !cost && type === 'meat' && n > 0 && corp
    n += meatBonus
    f.damageBatch = (f.damageBatch || 0) + 1
    if (trackNet) g.run!.flags.firstCorpNet = f.damageBatch
    if (trackAttempt) f[attempt] = (f[attempt] || 0) + 1
    if (trackCore) {
      if (!cost && !f.attemptedCore) n += coreBonus
      f.attemptedCore = 1
    }
    return { n, corpMeat, interrupt: !cost && preventable }
  }
  const words = buffer(13)
  words[0] = damageKinds[type]
  words[1] = n
  words[2] = +cost
  words[3] = +preventable
  words[4] = +corp
  words[5] = meatBonus
  words[6] = f.damageBatch || 0
  words[7] = +trackNet
  words[8] = f[attempt] || 0
  words[9] = +trackAttempt
  words[10] = f.attemptedCore || 0
  words[11] = +trackCore
  words[12] = coreBonus
  run('announce', words, 13)
  f.damageBatch = words[1]
  if (words[3]) g.run!.flags.firstCorpNet = words[1]
  if (words[4]) f[attempt] = words[4]
  if (words[5]) f.attemptedCore = 1
  return { n: words[0], corpMeat: !!words[2], interrupt: !!words[6] }
}

type Prevention = {
  side: Side; passes: number; asked: Set<Piece>; pending: Map<Piece, Piece['marks']>
}

// The marks object identifies an installation. Do not reconsider a spent
// conditional interrupt on a reinstalled copy. Paid abilities are checked
// against current funding after this filter on every pass.
export function candidates(active: Piece[], corpMeat: boolean, state?: Prevention) {
  if (!nativeResources) return active.filter(p => {
    const d = def(p)
    if (!d.on?.beforeDamage) return false
    if (!state) return corpMeat || !d.mod?.corpMeatBonus
    return !state.asked.has(p) && (d.paidPrevention || state.pending.get(p) === p.marks)
  })
  const cards: Piece[] = [], words = buffer(2 + active.length)
  words[0] = state ? 0 : 1
  words[1] = +corpMeat
  for (const p of active) {
    const d = def(p)
    if (!d.on?.beforeDamage) continue
    words[2 + cards.length] = (d.paidPrevention ? 1 : 0) | (state?.pending.get(p) === p.marks ? 2 : 0) |
      (state?.asked.has(p) ? 4 : 0) | (d.mod?.corpMeatBonus ? 8 : 0)
    cards.push(p)
  }
  if (!cards.length) return cards
  run('eligible', words, 2 + cards.length)
  return cards.filter((_, i) => words[2 + i])
}

const preventionSteps = ['done', 'apply', 'order', 'pass'] as const
export function priority(state: Prevention, remaining: number, available: number) {
  if (!nativeResources) {
    if (remaining <= 0 || state.passes >= 2) return 'done'
    if (available) return available === 1 ? 'apply' : 'order'
    state.passes++
    state.side = state.side === 'corp' ? 'runner' : 'corp'
    state.asked.clear()
    return 'pass'
  }
  const words = buffer(4)
  words[0] = remaining
  words[1] = state.passes
  words[2] = +(state.side === 'corp')
  words[3] = available
  run('priority', words, 4)
  const next = preventionSteps[words[0]]
  if (next === 'pass') {
    state.passes = words[1]
    state.side = words[2] ? 'corp' : 'runner'
    state.asked.clear()
  }
  return next
}

export function settle(state: Prevention, before: number, remaining: number, incoming?: { amount: number }) {
  if (!nativeResources) {
    if (remaining > before && incoming) incoming.amount += remaining - before
    if (before !== remaining) state.passes = 0
    return { changed: before !== remaining, prevented: Math.max(0, before - remaining) }
  }
  const words = buffer(4)
  words[0] = before
  words[1] = remaining
  words[2] = incoming?.amount ?? 0
  words[3] = state.passes
  run('settle', words, 4)
  if (incoming) incoming.amount = words[2]
  state.passes = words[3]
  return { changed: !!words[0], prevented: words[1] }
}

export function inspectNet(g: Match, type: DamageType, n: number) {
  const printed = n > 0 && type === 'net' && !!def(g.corp.identity).mod?.chooseFirstNet
  if (!nativeResources) {
    if (!printed || g.flags.sufferedNet) return false
    g.flags.sufferedNet = 1
    return n <= g.runner.hand.length
  }
  const words = buffer(5)
  words[0] = n
  words[1] = damageKinds[type]
  words[2] = +printed
  words[3] = g.flags.sufferedNet || 0
  words[4] = g.runner.hand.length
  run('inspection', words, 5)
  if (words[0]) g.flags.sufferedNet = 1
  return !!words[1]
}

export function loss(g: Match, type: DamageType, chosen?: Piece, selected?: Piece[]) {
  const amount = g.flags['damage:' + type], grip = g.runner.hand.length
  const protectedGrip = amount > grip && !!g.mod('cannotFlatline')
  const select = !selected && amount > (chosen ? 1 : 0) && amount < grip && !!g.mod('selectDamage')
  if (!nativeResources) {
    const n = protectedGrip ? grip : amount
    return { n, lethal: n > grip, choose: select, core: g.runner.core + (type === 'core' ? n : 0) }
  }
  const words = buffer(8)
  words[0] = amount
  words[1] = grip
  words[2] = +protectedGrip
  words[3] = selected ? 1 : 0
  words[4] = chosen ? 1 : 0
  words[5] = +select
  words[6] = g.runner.core
  words[7] = damageKinds[type]
  run('loss', words, 8)
  return { n: words[0], lethal: !!words[1], choose: !!words[2], core: words[3] }
}

// The random stream advances once per unchosen card, with a shrinking
// domain. Sample before any card moves, preserving original hand order.
export function sample(g: Match, count: number, chosen?: Piece) {
  const hand = g.runner.hand
  if (!nativeResources) {
    const pool = hand.slice(), lost: Piece[] = []
    if (chosen) lost.push(pool.splice(pool.indexOf(chosen), 1)[0])
    while (lost.length < count) lost.push(pool.splice(g.random(pool.length), 1)[0])
    return lost
  }
  const length = 1 + count + hand.length, words = buffer(length)
  words[0] = count
  if (chosen) words[1] = hand.indexOf(chosen)
  for (let i = chosen ? 1 : 0; i < count; i++) words[1 + i] = g.random(hand.length - i)
  run('sample', words, length)
  const lost: Piece[] = []
  for (let i = 0; i < count; i++) lost.push(hand[words[1 + i]])
  return lost
}

export function history(g: Match, n: number, type: DamageType, cost: boolean, actor: Side, depth: number): Side {
  const f = g.flags
  const trackCount = g.rig.some(p => def(p).tracksDamageCount) || g.deckIncludes('runner', d => !!d.tracksDamageCount)
  const trackPoints = g.rig.some(p => def(p).tracksDamagePoints) || g.deckIncludes('runner', d => !!d.tracksDamagePoints)
  const trackMeat = type === 'meat' && (g.rig.some(p => def(p).tracksMeatDamage) || g.deckIncludes('runner', d => !!d.tracksMeatDamage))
  if (!nativeResources) {
    if (trackCount) f.damageTaken = (f.damageTaken || 0) + 1
    if (trackPoints) {
      f.damagePoints = (f.damagePoints || 0) + n
      f.damageWindow = depth + 1
    }
    if (trackMeat) f.sufferedMeat = 1
    f.netDamage = +(type === 'net')
    f.coreDamage = +(type === 'core')
    f.damageByCorp = +(!cost && actor === 'corp')
  } else {
    const words = buffer(10)
    words[0] = n
    words[1] = damageKinds[type]
    words[2] = +cost
    words[3] = +(actor === 'corp')
    words[4] = f.damageTaken || 0
    words[5] = +trackCount
    words[6] = f.damagePoints || 0
    words[7] = +trackPoints
    words[8] = depth
    words[9] = +trackMeat
    run('history', words, 10)
    if (words[0]) f.damageTaken = words[0]
    if (words[2]) {
      f.damagePoints = words[1]
      f.damageWindow = words[2]
    }
    if (words[3]) f.sufferedMeat = 1
    f.netDamage = words[4]
    f.coreDamage = words[5]
    f.damageByCorp = words[6]
  }
  return f.damageByCorp ? 'corp' : 'runner'
}

export function tags(g: Match, n: number, cost: boolean) {
  const f = g.flags, marks = g.runner.identity.marks
  const shield = marks.preventNextTag
  if (!nativeResources) {
    if (n) f.attemptTags = (f.attemptTags || 0) + 1
    f.tagsOffered = n
    f.incomingTags = n
    if (!cost && n && shield !== undefined && g.serial <= shield + 1) {
      f.incomingTags = Math.max(0, n - marks.shields)
      delete marks.preventNextTag
      delete marks.shields
    }
    return !cost
  }
  const words = buffer(6)
  words[0] = n
  words[1] = +cost
  words[2] = f.attemptTags || 0
  words[3] = g.serial
  words[4] = shield ?? -Infinity
  words[5] = marks.shields || 0
  run('tags', words, 6)
  if (words[0]) f.attemptTags = words[0]
  f.tagsOffered = n
  f.incomingTags = words[1]
  if (words[2]) {
    delete marks.preventNextTag
    delete marks.shields
  }
  return !!words[3]
}

export function takeTags(g: Match) {
  const f = g.flags, n = f.incomingTags
  const observes = n < f.tagsOffered && g.observes('avoidedTag')
  const additional = n > 0 ? g.mod('additionalTags') : 0
  const before = g.runner.tags, tagged = f.tagged || 0
  if (!nativeResources) return { emit: observes && n <= 0, note: observes && n > 0,
    before: before + additional, after: before + Math.max(0, n), tagged: tagged + +(n > 0) }
  const words = buffer(6)
  words[0] = n
  words[1] = f.tagsOffered
  words[2] = +observes
  words[3] = before
  words[4] = additional
  words[5] = tagged
  run('takeTags', words, 6)
  return { emit: !!words[0], note: !!words[1], before: words[2], after: words[3], tagged: words[4] }
}

export function removeTags(g: Match, n: number) {
  const before = g.runner.tags, removed = g.flags.removedTags || 0
  if (!nativeResources) {
    const amount = Math.max(0, Math.min(n, before))
    return { amount, after: before - amount, removed: removed + +(amount > 0) }
  }
  const words = buffer(3)
  words[0] = n
  words[1] = before
  words[2] = removed
  run('removeTags', words, 3)
  return { amount: words[0], after: words[1], removed: words[2] }
}

const modes = { direct: 0, gain: 1, resume: 2, remove: 3 }
export function publicity(g: Match, n: number, mode: keyof typeof modes,
  initial = false, legacy = false, hosted = 0) {
  const before = g.corp.badPub, prevented = !!g.flags.preventBadPub
  const observes = mode === 'gain' && n > 0 && (!initial || legacy) && g.observes('beforeBadPub')
  if (!nativeResources) {
    const active = mode === 'gain' && (!initial || legacy)
    const stopped = mode === 'resume' && prevented
    const amount = Math.max(-before, stopped || observes ? 0 : mode === 'remove' ? -Math.max(0, n) : n)
    return { amount, balance: before + amount, open: observes, emit: amount > 0 && (active || mode === 'resume'),
      hosted: hosted + Math.max(0, -amount) }
  }
  const words = buffer(8)
  words[0] = modes[mode]
  words[1] = n
  words[2] = before
  words[3] = +initial
  words[4] = +legacy
  words[5] = +observes
  words[6] = +prevented
  words[7] = hosted
  run('publicity', words, 8)
  return { amount: words[0], balance: words[1], open: !!words[2], emit: !!words[3], hosted: words[4] }
}
