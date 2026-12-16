import { msg, serverName } from '../../engine/messages.ts'
import { goal } from '../../story/setup.ts'
import type { Action, Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { isAgenda, plan, type Plan, remote, skip, spec } from '../shared.ts'
import { serverDefense, iceThreat, rezPrice } from './defense.ts'

export function missionAction(x: Context, a: Action, f?: Face): Plan | undefined {
  const { v, roots } = x
  if (!v.mission) return
  const c = v.corp
  const money = c.credits
  const id = f?.id ?? ''
  const { id: mission, progress } = v.mission
  const attacked = v.run && x.server(v.run.server)
  if (attacked && defendedCentral(x, attacked) && a.kind === 'rez' && spec(f)?.type === 'ice' && f) {
    // A taxing outer layer can leave the only hard stop unaffordable.
    const inner = { ...attacked, ice: attacked.ice.slice(0, attacked.ice.indexOf(f)) }
    const fee = rezPrice(a, f)
    const keep = serverDefense(x, inner, money)
    const behind = serverDefense(x, inner, money - fee)
    const threat = iceThreat(x, f, attacked)
    if (threat + behind.tax < keep.tax || (keep.stop && !behind.stop && threat < 7)) return skip
    return plan(25, 'Stop this breach even if the server holds no agendas.')
  }
  if (mission === 'seal') {
    if (a.kind === 'play' && id === 'hedge_fund' && money <= 6)
      return plan(22, 'Fund both Archives and the scoring remote before spending below five.')
    if (a.kind === 'play' && spec(f)?.type === 'ice' && money < 6 && roots.some(isAgenda)) return skip
    if (
      a.kind === 'draw' &&
      !c.hand.some((t) => (spec(t)?.points ?? 0) >= Math.min(goal.seal - c.points, 2)) &&
      !roots.some(isAgenda) &&
      c.deck > 4 &&
      c.hand.length <= c.handSize
    )
      return plan(7.1, 'Look for enough agenda points to finish by the deadline.')
  }
  if (mission === 'fraud' && progress[0] < goal.fraud) {
    if (a.kind === 'play' && ['public_trail', 'oppo_research'].includes(id))
      return plan(id === 'oppo_research' ? 21 : 15, 'Tags count toward this objective even after removal.')
    if (a.kind === 'rez' && ['ping', 'funhouse', 'virtual_service_agent'].includes(id))
      return plan(20, 'Give the Runner a tag while defending this server.')
  }
  if (mission === 'vault' || mission === 'clinic') {
    if (a.kind !== 'credit' && a.kind !== 'draw' && a.kind !== 'rez') return
    const site = x.server(v.mission.targets[0])
    if (site) {
      const need = serverDefense(x, site, Infinity).paid
      if (a.kind === 'credit' && money < need)
        return plan(7.9, msg('Build a reserve to rez the ice protecting {0}.', serverName(site.label)))
      if (
        a.kind === 'draw' &&
        c.deck > 4 &&
        !c.hand.some((t) => spec(t).type === 'ice') &&
        site.ice.length < 3 &&
        money >= need
      )
        return plan(7.8, 'Find another layer for your protected server.')
      if (a.kind === 'rez' && attacked && attacked !== site && money - (spec(f)?.cost ?? 0) < need)
        return skip
    }
  }
}

// Keep a physical barrier on the mission server. A second type of ice
// matters more than another copy of an ice the rig can already cheaply pass.
export function protectMission(x: Context, s: Server, f: Face, coverage: number): Plan | undefined {
  const { v, hard, easy } = x
  const mission = v.mission!
  const central = defendedCentral(x, s)
  if (mission.id === 'seal' && (s.id === 'rd' || s.id === 'hq')) return skip
  const signing = mission.id === 'envelopes' && mission.targets.includes(s.id)
  const ballot =
    mission.id === 'ballots' && mission.targets.includes(s.id) && !s.root.some((t) => spec(t)?.type === 'asset')
  if (!central && !signing && !ballot) return
  const hold = mission.id === 'vault' || mission.id === 'clinic'
  const depth = hold ? 5 : easy || signing ? 1 : ballot || hard ? 3 : 2
  if (s.ice.length >= depth || coverage < 1.3) return
  const guard = serverDefense(x, s, Infinity)
  const cost = s.ice.length + (spec(f).cost ?? 0)
  const short = Math.max(0, cost + guard.paid - v.corp.credits - v.corp.clicks)
  let base = 7.4
  if (hold) base = 13
  else if (central) base = easy ? 6 : 10
  else if (signing) base = mission.progress[0] === goal.envelopes - 1 ? 17 : 13
  const covered = guard.stop && !hold ? (mission.id === 'seal' && s.ice.length === 1 ? 2 : 4) : 0
  const same = s.ice.some((t) => t.id === f.id)
  return plan(
    base + coverage * 0.37 - short * 0.6 - covered - Number(same) * 2 - s.ice.length * 1.1,
    ballot
      ? 'Protect a second remote to score in.'
      : msg('Protect {0} before the Runner can reach this objective.', serverName(s.label)),
  )
}

function defendedCentral(x: Context, s: Server): boolean {
  const mission = x.v.mission
  if (!mission || remote(s)) return false
  // HQ and R&D need defenses even if the Runner already visited this turn.
  if (mission.id === 'terms') return s.id === 'rd'
  if (mission.id === 'license') return s.id === 'hq'
  if (mission.id === 'photo' || mission.id === 'seal') return s.id === 'archives'
  if (mission.id === 'receipt') return s.id === 'archives' || (!mission.progress[0] && s.id === 'hq')
  return ['vault', 'clinic', 'renew'].includes(mission.id) && mission.targets.includes(s.id)
}
