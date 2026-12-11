import { cards } from '../../catalog.ts'
import type { Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { iceFee, planBreak } from '../encounters.ts'
import { has, remote, spec } from '../shared.ts'
import { runFunding } from './targets.ts'

// Emptying an iced remote denies a repeat of Fully Operational and
// an advancement from Flood, even if the asset would never be rezzed.
// Steals already have their own premium. A second root keeps the server
// occupied if we access just one card (including via Pinhole).
export function remoteDenial(x: Context, s: Server, f: Face) {
  const o = x.opponent
  if (!o?.list || !remote(s) || !s.ice.length || s.root.length !== 1 ||
      f.uid !== s.root[0].uid || spec(f)?.type === 'agenda') return 0
  const income = o.possible('fully_operational') > 0
  const scoring = o.possible('flood_the_market') > 0
  if (!income && !scoring) return 0
  // An unchecked card can also be a staged agenda. Prefer checking it
  // to paying another toll for an expensive known asset.
  return (income && scoring ? 3 : 1.5) * (!f.id || f.id === 'humanoid_resources' ? 1 : 0.5)
}

// Drafter can recoup the entire loss before the breach. Check the
// visible discard, the Corp's rez budget and the Runner's actual rig.
export function risksDrafter(x: Context, s: Server, via: string) {
  const { corp, runner } = x.v
  if (!has(corp.discard, 'fully_operational') && !has(corp.discard, 'humanoid_resources')) return false
  const cash = runner.credits + runFunding(x.v, s, via) -
    (x.v.phase === 'action' && cards[via]?.type === 'event' ? cards[via].cost ?? 0 : 0)
  return s.ice.some(f => {
    if (f.id ? f.id !== 'drafter' : !x.opponent?.possible('drafter')) return false
    const ice = { ...f, id: 'drafter' }
    return (f.rezzed || iceFee(x, ice, s) <= corp.credits - (via === 'tread_lightly' ? 3 : 0)) &&
      planBreak(x, ice, s, via).cost > cash
  })
}
