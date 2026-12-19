import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Context } from '../context.ts'
import { dig } from '../dig.ts'
import { counters, isAgenda, type Pick } from '../shared.ts'
import { damageDiscovery } from './damageDiscovery.ts'
import { scoreDiscovery } from './scoreDiscovery.ts'

const probe: Pick = { action: { kind: '', key: '', label: '' }, score: 0, reason: '' }

export function corpDiscovery(x: Context, preferred: Pick): Pick {
  const best = scoreDiscovery(x, damageDiscovery(x, preferred))
  const { corp: c, runner } = x.v
  // Keep concrete attacks and urgent responses ahead of speculative draws.
  if (best.score >= 16 || best.sequence || best.action.kind === 'score' || !c.clicks || c.deck < 2) return best

  const held = [...c.hand, ...x.roots, ...c.scored]
  const agenda = c.hand.some(isAgenda) || x.roots.some(isAgenda)
  const accelerates = held.some(f => {
    const h = cardHints[f.id!]
    return h?.gainClicks || h?.placeCounters || h?.agendaAction && counters(f, 'agenda') ||
      h?.localScoreDiscount && f.rezzed
  })
  const attacks = !!runner.tags || held.some(f => {
    const h = cardHints[f.id!]
    return h?.tagDamage || h?.directDamage || h?.giveTags || h?.avoidSuccessTag || h?.scoreDamage
  })
  if (!agenda && !accelerates && !attacks) return best
  return dig(x, best, id => {
    const h = cardHints[id]
    if (cards[id].type === 'agenda')
      return accelerates || attacks && !!(h?.scoreDamage || h?.giveTags || h?.tagDamage)
    if (cards[id].type !== 'operation' || !h) return false
    return !!(agenda && h.placeCounters || (attacks || agenda) && h.gainClicks ||
      attacks && (h.tagDamage?.type || h.directDamage || h.giveTags) ||
      (attacks || agenda && accelerates) && (h.refill?.credits || h.incomeFromGrip))
  }, (after, draw) => {
    // The same continuation evaluator is used for every eligible print.
    // The draw has already consumed its card, cash and clicks.
    const attack = attacks && after.v.corp.clicks ? damageDiscovery(after, probe, 64) : probe
    const result = attack.sequence ? attack : scoreDiscovery(after, probe, true)
    if (!result.sequence || !result.sequence.some(step => step === draw.id || step === 'install ' + draw.id)) return
    return { value: result.score, path: result.sequence }
  })
}
