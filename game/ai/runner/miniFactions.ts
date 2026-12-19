import type { Context } from '../context.ts'
import type { Face, Action } from '../../types.ts'
import { counters, has, plan, type Plan, runServer, skip, spec, strength } from '../shared.ts'
import { hungerFood } from '../specialBreakers.ts'
import { breakCost, remaining, subDanger, supports } from '../encounters.ts'
import { run, worthApocalypse } from './runs.ts'

const setup = 'Prefer useful tools and breakers for the ice already on the table.'
const keep = 'Keep the cards already installed.'
const income = 'Fund the next install or run with fewer clicks.'
const defend = 'Stop the dangerous subroutines using the available counters or credits.'
const sweep = 'Use the three successful central runs this turn.'
const active = (t: Face) => !t.facedown && !t.suppressed
const fodder = (t: Face) => t.facedown || !t.id || t.id === 'harbinger'
const spent = (t: Face) => t.id === 'overmind' && !counters(t, 'power')

// Apex's optional install, Faust's payment and an end-of-turn discard
// all draw from the same grip. Never spend the last sweep or breaker
// when another copy or a low-impact card can pay instead.
function expendable(x: Context, f: Face) {
  const { v } = x, id = f.id!
  if (v.runner.hand.some(t => t.uid !== f.uid && t.id === id)) return 12
  if (v.rig.some(t => t.id === id && active(t)) && id !== 'harbinger') return 11
  if (['reboot', 'sports_hopper', 'wasteland', 'prey', 'data_folding'].includes(id)) return 8
  if (id === 'apocalypse') return -35
  return spec(f)?.type === 'program' || id === 'sure_gamble' ? -10 : -3
}

function apex(x: Context, a: Action, f?: Face): Plan | undefined {
  const { v } = x, r = v.runner, id = f?.id, source = v.focus?.id
  const food = hungerFood(v)
  if (source === 'apex_invasive_predator' && f && a.kind === 'select') {
    if (r.hand.length <= 2 || food >= 3 && r.hand.length < r.handSize) return skip
    return plan(expendable(x, f), setup)
  }
  if (f && r.hand.includes(f) && (a.kind === 'discard' || source === 'faust' && a.kind === 'select'))
    return plan(expendable(x, f), setup)
  if (a.kind === 'ability' && id === 'hunting_grounds' && !v.run && r.deck >= 3)
    return food < 2 && v.rig.some(t => active(t) && ['endless_hunger', 'heartbeat'].includes(t.id!)) ?
      plan(11, setup) : skip
  if (a.kind !== 'play' || a.replaces?.length) return
  if (id === 'harbinger') return food <= 1 ? plan(8, setup) : skip
  if (id === 'endless_hunger') return !x.breakers.length ? plan(9, setup) : skip
  if (id === 'faust' && !has(x.breakers, 'faust')) return plan(10, setup)
  if ((id === 'heartbeat' || id === 'hunting_grounds') && !v.rig.some(t => active(t) && t.id === id))
    return plan(7, setup)
}

// Blanking or sacrificing a directive is a different choice from
// selecting which one to omit before the opening hand.
function adam(x: Context, a: Action, f?: Face): Plan | undefined {
  const { v } = x, r = v.runner, source = v.focus?.id, id = f?.id
  if (source === 'adam_compulsive_hacker' && a.cardPick)
    return plan(id === 'safety_first' ? 16 : 0, 'Keep enough cards to survive damage from ice and agendas.')
  if (source === 'dr_lovegood' && a.kind === 'select')
    return plan(id === 'safety_first' ? 9 : id === 'dr_lovegood' ? 5 : 0, setup)
  if (source === 'find_the_truth' && a.answer) return plan(9, setup)
  const shed = (t: Face) => t.id === 'safety_first' || t.id === 'dr_lovegood' ||
    t.id === 'always_be_running' && x.breakers.some(b => !spent(b)) || spent(t)
  if (source === 'scavenge' && id === 'overmind' && f && a.kind === 'select')
    return !v.rig.includes(f) || spent(f) ? plan(28, setup) : skip
  if (source === 'independent_thinking' && f && a.kind === 'select')
    return shed(f) ? plan(12, setup) : skip
  if (a.kind === 'ability' && id === 'always_be_running') {
    const ice = x.face(v.run?.ice)
    const dangerous = ice && remaining(ice)?.some(t => subDanger(t.subEffect) >= 9)
    return dangerous ? plan(5, defend) : skip
  }
  if (a.kind !== 'play' || a.replaces?.length) return
  if (id === 'brain_chip' && r.points > 0) return plan(10, setup)
  if (id === 'independent_thinking') return r.deck && v.rig.filter(shed).length >= 2 && r.hand.length <= r.handSize ?
    plan(10, setup) : skip
  if (id === 'overmind' && !x.breakers.some(t => t.id === id && !spent(t))) return plan(9, setup)
  if (id === 'scavenge' && x.breakers.some(spent)) return plan(10, setup)
}

// Jak runs before the first click and cannot use programs. Hardware,
// including Nexus, still works. Reprice targets with an empty toolbox.
function sunny(x: Context, a: Action, f?: Face): Plan | undefined {
  const { v } = x, r = v.runner, id = f?.id, source = v.focus?.id
  if (source === 'jak_sinclair' && !v.run) {
    const bare = { ...x, breakers: [], v: { ...v, rig: v.rig.filter(t => spec(t)?.type !== 'program') } }
    const site = x.server(runServer(a))
    if (site) return run(bare, site)
    if (a.answer) return v.servers.some(s => run(bare, s).score > 1) ? plan(10, setup) : skip
  }
  if (source === 'rabbit_hole' && a.answer) return plan(11, setup)
  const ice = x.face(v.run?.ice)
  if (ice && a.kind === 'ability' && id === 'security_chip') {
    const helps = x.breakers.some(t => supports(t.id!, ice) && strength(ice) > strength(t) &&
      Number.isFinite(breakCost(x, t, ice, x.server(v.run?.server))))
    return helps && remaining(ice)?.length ? plan(25, setup) : skip
  }
  if (source === 'security_chip' && a.kind === 'select' && id)
    return plan(9 + Number(ice && supports(id, ice) || false), setup)
  if (a.kind !== 'play' || a.replaces?.length) return
  if (id === 'underworld_contact') return plan(11, income)
  if (id === 'security_nexus') return plan(r.credits >= 10 || has(v.rig, 'rabbit_hole') ? 10 : 6, setup)
  if (id === 'rabbit_hole') return plan(has(v.rig, 'security_nexus') ? 9 : 4, setup)
  if (id === 'power_tap' && has(v.rig, 'security_nexus')) return plan(8, income)
  if (id === 'jak_sinclair' && !has(v.rig, id)) return plan(10, setup)
}

export function miniFactions(x: Context, a: Action, f?: Face): Plan | undefined {
  const { v } = x, source = v.focus?.id
  if (v.side !== 'runner') return
  if (a.kind === 'play' && f?.id === 'apocalypse') return worthApocalypse(v) ? plan(23, sweep) : skip
  if (source === 'prey' && a.answer) {
    const ice = x.face(v.run?.ice)
    // Prey pays simultaneously. A Harbinger counts only once here.
    return ice && strength(ice) <= v.rig.filter(fodder).length ? plan(14, setup) : skip
  }
  if (a.kind === 'ability' && f?.id === 'endless_hunger')
    return hungerFood(v) ? plan(16, defend) : skip
  if (a.kind === 'select' && f && v.rig.includes(f) &&
      (source === 'endless_hunger' || source === 'prey' || source === 'heartbeat'))
    return plan(fodder(f) ? 20 : f.id === source ? -50 : -(spec(f)?.cost ?? 0), keep)
  switch (v.runner.identity.id) {
    case 'apex_invasive_predator': return apex(x, a, f)
    case 'adam_compulsive_hacker': return adam(x, a, f)
    case 'sunny_lebeau_security_specialist': return sunny(x, a, f)
  }
}
