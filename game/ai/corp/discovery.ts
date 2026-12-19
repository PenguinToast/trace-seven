import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Context } from '../context.ts'
import { dig } from '../dig.ts'
import { counters, isAgenda, type Pick } from '../shared.ts'
import { damageDiscovery } from './damageDiscovery.ts'
import { scoreDiscovery } from './scoreDiscovery.ts'

const probe: Pick = { action: { kind: '', key: '', label: '' }, score: 0, reason: '' }

function offense(id: string) {
  const h = cardHints[id]
  return !!(h?.tagDamage || h?.directDamage || h?.giveTags || h?.avoidSuccessTag ||
    h?.scoreDamage || h?.forfeitReplayScore)
}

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
      h?.localScoreDiscount && x.roots.includes(f) && !f.suppressed
  })
  const attacks = !!runner.tags || held.some(f => offense(f.id!))
  return dig(x, best, {
    candidate(id, joint) {
      const h = cardHints[id]
      if (cards[id].type === 'agenda') return joint || accelerates || attacks && offense(id)
      if (cards[id].type !== 'operation' || !h) return false
      return !!((joint || agenda) && h.placeCounters || (joint || attacks || agenda) && h.gainClicks ||
        (joint || attacks) && offense(id) || (joint || attacks || agenda && accelerates) && (h.refill?.credits || h.incomeFromGrip))
    },
    feasible(needs, clicks) {
      // Each probe has one scoring target. An operation-only attack
      // needs enough clicks before the Runner can clear the tag.
      const targets = needs.filter(id => cards[id].type === 'agenda').length
      if (targets > 1) return false
      const gained = needs.some(id => cardHints[id]?.gainClicks)
      if ((agenda || targets) && (accelerates || gained || needs.some(id => cardHints[id]?.placeCounters))) return true
      return needs.some(offense) && (clicks >= needs.length || gained || accelerates)
    },
    evaluate(after, drawn) {
      const attack = (attacks || drawn.some(f => offense(f.id!))) && after.v.corp.clicks
        ? damageDiscovery(after, probe, 64) : probe
      const result = attack.sequence ? attack : scoreDiscovery(after, probe, true)
      if (!result.sequence || !result.sources) return
      return { value: result.score, path: result.sequence, sources: result.sources, nextTurn: result.nextTurn }
    },
  })
}
