import type { DamageType, Side } from '../types.ts'
import type { Piece } from './api.ts'
import type { Match } from './match.ts'
import { def } from './pieces.ts'

export function announce(g: Match, n: number, type: DamageType, cost: boolean, preventable: boolean, corp: boolean) {
  const f = g.flags, attempt = 'attempt:' + type
  const meatBonus = !cost && !preventable && corp && type === 'meat' && n > 0 ? g.mod('corpMeatBonus') : 0
  const trackNet = !!(n > 0 && type === 'net' && !cost && corp && g.run && !g.run.flags.firstCorpNet &&
    (g.deckIncludes('corp', d => !!d.firstNetThisRun) || g.servers.some(s => s.root.some(p => def(p).firstNetThisRun))))
  const trackAttempt = n > 0 && (g.rig.some(p => def(p).firstDamage === type) ||
    g.deckIncludes('runner', d => d.firstDamage === type))
  const coreBonus = type === 'core' && n > 0 ? g.mod('firstCoreBonus') : 0
  const trackCore = type === 'core' && n > 0 && (!!coreBonus || g.deckIncludes('corp', d => !!d.mod?.firstCoreBonus))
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

type Prevention = {
  side: Side; passes: number; asked: Set<Piece>; pending: Map<Piece, Piece['marks']>
}

// The marks object identifies an installation. Do not reconsider a spent
// conditional interrupt on a reinstalled copy. Paid abilities are checked
// against current funding after this filter on every pass.
export function candidates(active: Piece[], corpMeat: boolean, state?: Prevention) {
  return active.filter(p => {
    const d = def(p)
    if (!d.on?.beforeDamage) return false
    if (!state) return corpMeat || !d.mod?.corpMeatBonus
    return !state.asked.has(p) && (d.paidPrevention || state.pending.get(p) === p.marks)
  })
}

export function priority(state: Prevention, remaining: number, available: number) {
  if (remaining <= 0 || state.passes >= 2) return 'done'
  if (available) return available === 1 ? 'apply' : 'order'
  state.passes++
  state.side = state.side === 'corp' ? 'runner' : 'corp'
  state.asked.clear()
  return 'pass'
}

export function settle(state: Prevention, before: number, remaining: number, incoming?: { amount: number }) {
  if (remaining > before && incoming) incoming.amount += remaining - before
  if (before !== remaining) state.passes = 0
  return { changed: before !== remaining, prevented: Math.max(0, before - remaining) }
}

export function inspectNet(g: Match, type: DamageType, n: number) {
  const printed = n > 0 && type === 'net' && !!def(g.corp.identity).mod?.chooseFirstNet
  if (!printed || g.flags.sufferedNet) return false
  g.flags.sufferedNet = 1
  return n <= g.runner.hand.length
}

export function loss(g: Match, type: DamageType, chosen?: Piece, selected?: Piece[]) {
  const amount = g.flags['damage:' + type], grip = g.runner.hand.length
  const protectedGrip = amount > grip && !!g.mod('cannotFlatline')
  const select = !selected && amount > (chosen ? 1 : 0) && amount < grip && !!g.mod('selectDamage')
  const n = protectedGrip ? grip : amount
  return { n, lethal: n > grip, choose: select, core: g.runner.core + (type === 'core' ? n : 0) }
}

// The random stream advances once per unchosen card, with a shrinking
// domain. Sample before any card moves, preserving original hand order.
export function sample(g: Match, count: number, chosen?: Piece) {
  const hand = g.runner.hand
  const pool = hand.slice(), lost: Piece[] = []
  if (chosen) lost.push(pool.splice(pool.indexOf(chosen), 1)[0])
  while (lost.length < count) lost.push(pool.splice(g.random(pool.length), 1)[0])
  return lost
}

export function history(g: Match, n: number, type: DamageType, cost: boolean, actor: Side, depth: number): Side {
  const f = g.flags
  const trackCount = g.rig.some(p => def(p).tracksDamageCount) || g.deckIncludes('runner', d => !!d.tracksDamageCount)
  const trackPoints = g.rig.some(p => def(p).tracksDamagePoints) || g.deckIncludes('runner', d => !!d.tracksDamagePoints)
  const trackMeat = type === 'meat' && (g.rig.some(p => def(p).tracksMeatDamage) || g.deckIncludes('runner', d => !!d.tracksMeatDamage))
  if (trackCount) f.damageTaken = (f.damageTaken || 0) + 1
  if (trackPoints) {
    f.damagePoints = (f.damagePoints || 0) + n
    f.damageWindow = depth + 1
  }
  if (trackMeat) f.sufferedMeat = 1
  f.netDamage = +(type === 'net')
  f.coreDamage = +(type === 'core')
  f.damageByCorp = +(!cost && actor === 'corp')
  return f.damageByCorp ? 'corp' : 'runner'
}

export function tags(g: Match, n: number, cost: boolean) {
  const f = g.flags, marks = g.runner.identity.marks
  const shield = marks.preventNextTag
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

export function takeTags(g: Match) {
  const f = g.flags, n = f.incomingTags
  const observes = n < f.tagsOffered && g.observes('avoidedTag')
  const additional = n > 0 ? g.mod('additionalTags') : 0
  const before = g.runner.tags, tagged = f.tagged || 0
  return { emit: observes && n <= 0, note: observes && n > 0,
    before: before + additional, after: before + Math.max(0, n), tagged: tagged + +(n > 0) }
}

export function removeTags(g: Match, n: number) {
  const before = g.runner.tags, removed = g.flags.removedTags || 0
  const amount = Math.max(0, Math.min(n, before))
  return { amount, after: before - amount, removed: removed + +(amount > 0) }
}

export function publicity(g: Match, n: number, mode: 'direct' | 'gain' | 'resume' | 'remove',
  initial = false, legacy = false, hosted = 0) {
  const before = g.corp.badPub, prevented = !!g.flags.preventBadPub
  const observes = mode === 'gain' && n > 0 && (!initial || legacy) && g.observes('beforeBadPub')
  const active = mode === 'gain' && (!initial || legacy)
  const stopped = mode === 'resume' && prevented
  const amount = Math.max(-before, stopped || observes ? 0 : mode === 'remove' ? -Math.max(0, n) : n)
  return { amount, balance: before + amount, open: observes, emit: amount > 0 && (active || mode === 'resume'),
    hosted: hosted + Math.max(0, -amount) }
}
