import type { Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { isAgenda, plan, type Plan, spec } from '../shared.ts'
import { corpTraits } from '../traits.ts'

// Reweight ordinary installs only. Keep scoring lines, mission defenses,
// damage opportunities and negative verdicts from the full policy intact.
export function introductoryInstall(x: Context, site: Server, f: Face, ordinary: Plan): Plan {
  if (ordinary.score < 0) return ordinary
  const card = spec(f)
  let priority: number
  if (card.type === 'upgrade' || (card.type === 'asset' && !corpTraits.income.has(card.id))) {
    priority = Math.min(ordinary.score, 3)
  } else if (card.type === 'ice' && !x.v.mission) {
    const base = site.id === 'rd' ? 2.7
      : site.id === 'hq' ? (x.v.corp.hand.some(isAgenda) ? 5.4 : 2.6)
      : 5.8
    priority = base - site.ice.length * 4 - (card.cost ?? 0) * 0.25
  } else return ordinary
  return plan((1 - x.intro) * ordinary.score + x.intro * priority,
    'Prioritize income and inexpensive protection for the scoring remote and agendas in HQ.')
}
