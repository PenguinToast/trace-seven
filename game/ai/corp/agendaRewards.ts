import { advanceable, cardHints } from '../../registry.ts'
import type { Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { iceEffects, iceTypes } from '../encounters.ts'
import { meatBonus, meatShield } from '../historicalDamage.ts'
import { counters, isAgenda, spec } from '../shared.ts'

// Count only visible recipients. A large printed limit has no value
// without useful cards or counters to receive the effect.
export function resourceTargets(x: Context, f: Face) {
  const rule = cardHints[f.id!]?.removeResources
  if (!rule) return 0
  return Math.min(rule.count === 'all' ? Infinity : rule.count, x.v.rig.filter(t => spec(t)?.type === 'resource' &&
    (!rule.subtype || spec(t).subtypes.includes(rule.subtype))).length)
}

export function agendaTargets(x: Context, f: Face) {
  const { corp: c, runner: r, rig, servers } = x.v
  const h = cardHints[f.id!]
  if (!h) return 0
  if (h.scoredClicks) return h.scoredClicks * Math.min(5, c.deck)
  if (h.advanceCash) return h.advanceCash * Math.max(0, (spec(f).advancement ?? 0) - counters(f))
  if (h.accessCash) return -h.accessCash / 2
  if (h.scoreCash) return h.scoreCash.credits - h.scoreCash.badPub * 2
  if (h.accessTags && x.m.corpStyle?.punish) return -h.accessTags
  if (h.accessPlacement && x.roots.some(isAgenda)) return -h.accessPlacement
  if (h.removeResources) return 2 * resourceTargets(x, f)
  if (h.scoreMeatOrTags) {
    const hit = Math.max(0, h.scoreMeatOrTags.meat + meatBonus(x.v) - meatShield(x.v))
    return Math.min(hit, h.scoreMeatOrTags.tags * (x.m.corpStyle?.punish ? 2 : 1))
  }
  if (h.useAndMill?.type === 'ice' && c.deck > h.useAndMill.count)
    return x.rd?.[0] && spec({ id: x.rd[0], uid: '' })?.type === 'ice' ? 3 : 0
  if (h.jackDamage) return h.jackDamage * (r.hand.length < h.jackDamage ? 2 : 1)
  if (h.netOnCore)
    return servers.some(s => s.ice.some(t => iceEffects(t, s).some(e => e?.core))) ? h.netOnCore : 0
  if (h.scoreExcess) {
    const { effect, above, batch } = h.scoreExcess
    const total = Math.max(counters(f), f.advancement ?? spec(f).advancement ?? 0)
    const count = Math.max(0, Math.floor((total - above) / batch))
    if (effect === 'trashRig') return Math.max(0, 2 * Math.min(rig.length, count) - 1)
    return count * servers.filter(s => s.ice.some(t => !t.rezzed)).length
  }
  const rule = h.scoreTargets
  if (!rule) return 0
  const limit = rule.count === 'all' ? Infinity : rule.count
  const ice = servers.flatMap(s => s.ice)
  const savings = (list: Face[]) => list.map(t => spec(t)?.cost ?? 0)
    .sort((a, b) => b - a).slice(0, limit).reduce((n, cost) => n + cost, 0)
  switch (rule.kind) {
    case 'freeIce': return savings(ice.filter(t => !t.rezzed))
    case 'freeRoots': return savings([...c.hand, ...c.discard].filter(t => ['asset', 'upgrade'].includes(spec(t)?.type ?? '')))
    case 'badPub': return 2 * Math.min(limit, c.badPub ?? 0)
    case 'agendaCounters': return 2 * Math.min(limit, c.scored.filter(t => cardHints[t.id!]?.agendaAbility).length)
    case 'power': return [...ice, ...x.roots, ...c.scored].some(t => counters(t, 'power')) ? limit : 0
    case 'archives': return 2 * Math.min(limit, c.discard.filter(isAgenda).length)
    case 'advanceIce': return ice.some(t => advanceable.has(t.id!)) ? limit / 2 : 0
    case 'addStop': return ice.some(t => !rule.subtype || iceTypes(t).includes(rule.subtype)) ? limit / 2 : 0
    case 'preventJack': return servers.some(s => s.ice.some(t => iceEffects(t, s).some(e => e?.damage || e?.trash)))
      ? limit / 2 : 0
    case 'tutor': return 2 * Math.min(limit, Math.max(0, c.deck - 1))
    case 'heap': return Math.min(4, r.discard.length / 2)
    case 'millStack': return Math.min(3, r.deck) / (r.deck <= 6 ? 1 : 3)
    case 'strengthenIce': return ice.filter(t => !rule.subtype || iceTypes(t).includes(rule.subtype)).length
    case 'iceInstall': return ice.length && c.hand.some(t => spec(t)?.type === 'ice') ? 2 : 0
    case 'installRemote': return Math.min(limit, [...c.hand, ...c.discard].filter(t =>
      t !== f && spec(t) && spec(t).type !== 'operation').length)
    case 'advanceOther': return [...ice, ...x.roots].some(t => t !== f && (isAgenda(t) || advanceable.has(t.id!))) ? 3 : 0
    case 'copyScore': return c.scored.some(t => t.id !== f.id && cardHints[t.id!]?.scoreTargets) ? 2 : 0
    case 'scoreCopies': return x.roots.some(t => t !== f && t.id === f.id) ? 5 : 0
    case 'discountCopies': return 2 * [...x.roots, ...c.hand].filter(t => t !== f && t.id === f.id).length
    case 'addAssetSubtype': return c.hand.some(t => cardHints[t.id!]?.installCards?.subtype === rule.subtype) ? 2 : 0
  }
}
