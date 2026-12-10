import { cardHints } from '../../registry.ts'
import type { Face, Server } from '../../types.ts'
import { breakPool } from '../breakDiscounts.ts'
import type { Context } from '../context.ts'
import { activeBreakers, iceEffects, iceFee, iceStrength } from '../encounters.ts'
import { contestBank, publicRunCredits } from '../runEconomy.ts'
import { stealFee } from '../runner/targets.ts'
import { counters, isAgenda, left, plan, spec, stealValue } from '../shared.ts'
import { installDanger, runRebate, winningContest } from './contest.ts'
import { scoringDefense, serverDefense } from './defense.ts'
import { unsafeArcology } from './drawCount.ts'

// Price only stops that survive the breach. A Runner can click through
// bioroids, take damage, or trash an upgrade on the first trip.
function repeatedStops(x: Context, s: Server): Server {
  const ice = s.ice.flatMap(f => {
    if (f.suppressed || spec(f).subtypes.includes('bioroid') ||
        ['m_i_c', 'knowledge_seeker', 'sandstone'].includes(f.id!)) return []
    const effects = iceEffects(f, s)
    if (effects.some(e => e?.selfTrash)) return []
    const subs = effects.filter(e => (e?.end === 'run' && !e.trash) || f.id === 'n_pot')
      .map(subEffect => ({ subEffect, label: '', broken: false, fired: false }))
    return subs.length ? [{ ...f, rezzed: true, strength: iceStrength(x.v, f, s), subs }] : []
  })
  return { ...s, ice, root: [] }
}

// If the Runner steals this agenda, can the Corp install another next
// turn and pay for a score before the same attack becomes affordable?
export function followUp(
  x: Context, s: Server, f: Face, guard: ReturnType<typeof scoringDefense>, reserve: number, advances: number,
) {
  const { v, opponent } = x, { corp: c, runner: r } = v
  const prize = stealValue(f.id!)
  if (!opponent?.list || v.phase !== 'action' || !c.hand.includes(f) || !s.ice.length || guard.stop ||
      x.roots.some(isAgenda) || r.points + prize >= r.goal || c.deck < 2 ||
      (advances && !guard.tax) || guard.removal) return
  const rule = cardHints[f.id!]?.stealCost
  const fee = (rule?.credits ?? 0) + stealFee(x, advances)
  // Two runs leave six basic credits. Only a change of threat or
  // scarce tools can make the second trip harder at the same price.
  if (2 * guard.tax + fee + (rule?.clicks ?? 0) <= r.credits + 6 &&
      !s.ice.some(t => t.id === 'n_pot') && !v.rig.some(t => cardHints[t.id!]?.discount)) return
  const paid = Math.max(guard.paid, s.ice.reduce((n, t) => n + (t.rezzed ? 0 : iceFee(x, t, s)), 0))
  const cash = reserve - paid
  if (cash < left(f) - advances) return
  const need = c.goal - c.points
  const points = (t: Face) => Math.min(need, spec(t).points ?? 0)
  const spare = c.hand.filter(t => t !== f && isAgenda(t) && left(t) <= Math.min(5, cash) &&
    points(t) >= Math.min(need, prize) && !unsafeArcology(x, t, 2))
  if (!spare.length || v.rig.some(t => t.id === 'baker')) return

  const room = repeatedStops(x, s)
  if (!room.ice.length) return
  const pool = breakPool(x)
  const first = serverDefense(x, room, cash, undefined, pool)
  if (first.stop) return
  // Keep renewable tools, including hosted viruses. Spend only a
  // disposable tool or nonrenewable counters used at a required stop.
  const rig = v.rig.flatMap(t => {
    const used = pool.tools.find(p => p.uid === t.uid)
    if (!used) return [t]
    if (!used.rule.counter && !used.uses) return []
    if (t.id === 'poison_vial' && used.uses < counters(t, 'power'))
      return [{ ...t, counters: { ...t.counters, power: used.uses } }]
    return [t]
  })
  const toll = Math.min(guard.toll, first.toll)
  const outlay = Math.max(0, toll + fee - publicRunCredits(v, s))
  if (!outlay && rig.length === v.rig.length) return
  const clicks = 3 + v.rig.reduce((n, t) => n + (cardHints[t.id!]?.extraClicks?.clicks ?? Number(t.id === 'swift')), 0)
  const gain = Math.ceil(runRebate(x, opponent, s, toll, toll + fee))
  const credits = Math.max(0, contestBank(v, clicks - (rule?.clicks ?? 0)) + gain - outlay)
  const runner = { ...r, scored: r.scored.concat(f), points: r.points + prize, credits }
  // Keep the omitted defenses accounted for outside R&D.
  const retired = s.ice.filter(t => !room.ice.some(u => u.uid === t.uid))
  const expires = c.other.filter(t => t.id === 'napd_cordon' && t.otherZone === 'resolving')
  const corp = { ...c, hand: c.hand.filter(t => t !== f), credits: cash,
    other: c.other.filter(t => !expires.includes(t)), discard: c.discard.concat(s.root, retired, expires) }
  const servers = v.servers.map(t => t.id === s.id ? room : t)
  const next = { ...v, runner, corp, servers, rig }
  const after = { ...x, v: next, roots: servers.flatMap(t => t.root), breakers: activeBreakers(next) }
  const second = scoringDefense(after, room, cash)
  if (!second.stop && second.tax <= contestBank(next, clicks) + publicRunCredits(next, room)) return
  if (installDanger(x, s, f, reserve, advances) >= 0.2) return
  for (const t of spare.sort((a, b) => points(b) - points(a))) {
    if (winningContest(after, room, t, second, cash)) continue
    const now = Math.max(0, left(t) - 3)
    if (installDanger(after, room, t, cash - now, now) >= 0.2) continue
    return plan(7 + (points(t) - prize) * 0.3,
      'Use this remote twice. Contesting the first agenda can leave the Runner short on the second.')
  }
}
