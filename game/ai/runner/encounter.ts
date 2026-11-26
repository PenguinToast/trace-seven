import type { Action, Face, View } from '../../types.ts'
import type { Context } from '../context.ts'
import { breakCost, classes, price, quote, remaining, supports } from '../encounters.ts'
import { ambushBuffer, runFunding } from './targets.ts'
import { counters, has, plan, type Plan, skip, strength } from '../shared.ts'

function fullyBreak(a: Action) {
  return a.dynamic === 'auto-pump-and-break' || /fully break/i.test(a.label)
}

function partialBreak(a: Action, breaker: Face, ice: Face) {
  return /^Break/.test(a.label) || (strength(breaker) < strength(ice) && a.label.includes('strength'))
}

function endsRun(s: NonNullable<Face['subs']>[number]) {
  return !s.broken && !s.fired && /end the run/i.test(s.label)
}

export function duringRun(x: Context, a: Action, f?: Face): Plan {
  const { v, hard } = x
  const r = v.runner, hand = r.hand.length, id = f?.id ?? ''
  if (!v.run) return skip
  if (hard && a.kind === 'jack-out' && hand < ambushBuffer(x, x.server(v.run.server)))
    return plan(15, 'After passing the ice, you have too few cards to survive a possible ambush.')
  const blocker = x.faces.get(v.run.ice ?? '')
  if (!blocker || !f) return skip
  if (hard && blocker.id === 'envelopment' && supports(id, blocker) && classes[id]) {
    // Leave the final self-trash subroutine intact.
    if (!blocker.subs?.some(endsRun)) return skip
    if (fullyBreak(a)) return skip
    if (partialBreak(a, f, blocker) && r.credits + (v.run.credits ?? 0) >= breakCost(x, f, blocker))
      return plan(12, 'Break only the subroutines that end the run. Let this ice trash itself.')
  }
  if (fullyBreak(a)) {
    const cost = quote(a)
    return plan(
      14 - 0.3 * (Number.isFinite(cost) ? cost : 4) - (id === 'mayfly' ? 2 : 0),
      'Break the remaining subroutines before they fire.',
    )
  }
  if (
    blocker.id === 'afshar' &&
    supports(id, blocker) &&
    a.kind === 'ability' &&
    blocker.subs?.some(endsRun)
  ) {
    if (partialBreak(a, f, blocker))
      return plan(5, 'Afshar allows a single break at HQ. Use it on the last subroutine.')
  }
  if (a.kind === 'runner-ability' && id === 'bran_1_0') {
    const need = blocker.subs?.filter(endsRun).length ?? 0
    return need && r.clicks >= need
      ? plan(
          hard && price(x, blocker) > 5 ? 14 : 6,
          'Spend a click to break an end-the-run subroutine on this bioroid.',
        )
      : skip
  }
  if (
    id === 'leech' &&
    x.breakers.some((b) => supports(b.id!, blocker) && strength(b) < strength(blocker))
  ) {
    return plan(21, 'Lower the ice’s strength first to save credits on the break.')
  }
  return encounterValue(x, a, f, blocker) ?? skip
}

function optionsBudget(v: View) {
  const s = v.servers.find((s) => s.id === v.run?.server)
  return (
    v.runner.credits +
    (v.run?.credits || 0) +
    (s ? runFunding(v, s, '') - (v.corp.badPub || 0) : 0) +
    v.runner.other.reduce((n, t) => n + counters(t, 'credit'), 0)
  )
}

function encounterValue(x: Context, a: Action, b: Face, ice: Face): Plan | undefined {
  const { v } = x
  if (v.phase !== 'encounter-ice') return
  const unbroken = remaining(ice)
  if (!unbroken?.length) return
  const id = b.id || '',
    s = x.server(v.run?.server),
    l = a.label.toLowerCase()
  const protection = 'Stop the dangerous subroutines using the available counters or credits.'
  const lower = 'Lower the ice’s strength to remove it or activate a breaker.'
  if (id === 'arruaceiras_crew' && /trash the ice/.test(l)) return plan(24, lower)
  if (
    id === 'arruaceiras_crew' &&
    (strength(ice) <=
      2 +
        counters(
          v.rig.find((t) => t.id === 'leech'),
          'virus',
        ) ||
      x.style.tags)
  )
    return plan(19, lower)
  if (id === 'leech' && has(v.rig, 'arruaceiras_crew') && strength(ice) > 0) return plan(20, lower)
  if (id === 'banner') return plan(8, protection)
  if (id === 'self_modifying_code' && !Number.isFinite(price(x, ice, s)))
    return plan(5, 'Fetch the missing breaker during the encounter.')
  if (/\bbreak\b/.test(l) && !a.dynamic) {
    if (a.kind === 'runner-ability') return plan(5, protection)
    const count = Number(l.match(/break (?:up to )?(\d+)/)?.[1] || 1)
    const costly = /trash revolver/.test(l)
    const free = /0 cr\b|spend a virus/.test(l)
    return plan((free ? 17 : costly ? 1 : 8) + Math.min(count, 5) * 0.21 - 0.08 * quote(a), protection)
  }
  if (
    classes[id] &&
    supports(id, ice) &&
    strength(b) < strength(ice) &&
    (/strength|power counter/.test(l) || a.dynamic === 'pump')
  ) {
    const all = breakCost(x, b, ice, s)
    const limited = Number.isFinite(all) ? all : breakCost(x, b, { ...ice, subs: [unbroken[0]] }, s)
    if (limited <= optionsBudget(v))
      return plan(
        id === 'pressure_spike' && l.includes('+9') ? 16 : 6 - 0.08 * limited,
        'Reach the strength required to use this breaker.',
      )
  }
}
