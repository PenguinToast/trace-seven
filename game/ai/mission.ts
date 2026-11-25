import { goal } from '../story/setup.ts'
import type { Action, Face, Server } from '../types.ts'
import type { Context } from './context.ts'
import { classes, price, supports } from './encounters.ts'
import { plan, type Plan, remote, spec } from './shared.ts'

// A mission changes the payoff for reaching a server. The normal run planner
// still checks passage, funds, damage and ambush risk for each proposed route.
export function missionRun(x: Context, s: Server, via = ''): Plan | undefined {
  const { v, m, easy, hard } = x
  const mission = v.mission
  if (!mission) return
  const { id, progress, targets } = mission
  if (via === 'pinhole_threading' && id === 'envelopes') {
    const reachable = v.servers.some(
      (t) =>
        t !== s &&
        targets.includes(t.id) &&
        t.root.some((f) => f.id && spec(f)?.trash != null && v.runner.credits >= spec(f).trash!),
    )
    if (reachable) return plan(20, 'Use an open route to trash a root card in a different remote.')
  }
  if (['pinhole_threading', 'chastushka', 'stargate', 'maintenance_access', 'clean_getaway'].includes(via))
    return
  if (!targets.includes(s.id)) return
  switch (id) {
    case 'receipt':
      return plan(17, progress[0] ? 'Breach Archives to finish the mission.' : 'Breach HQ before Archives.')
    case 'terms':
      if (!progress[1]) return plan(14, 'Breach R&D this turn. Each turn counts only once.')
      return
    case 'license':
      if (!progress[1])
        return plan(
          progress[0] >= goal.license ? 18 : 6.8,
          'Breach HQ and end the turn untagged with enough agenda points.',
        )
      return
    case 'photo':
      if (progress[0] >= goal.photo) return plan(24, 'Breach Archives now while it holds enough cards.')
      return
    case 'renew':
      return plan(
        s.id === 'archives' && progress[3] < goal.renew ? 6 : 12,
        'Visit this central server before the deadline.',
      )
    case 'envelopes':
      if (
        s.root.some(
          (f) => !f.id || spec(f)?.type === 'agenda' || v.runner.credits >= (spec(f)?.trash ?? Infinity),
        )
      )
        return plan(13, 'Steal or trash a root card here to count another remote.')
      return
    case 'line':
    case 'ballots':
      if (s.root.some((f) => !f.id && !m.checked?.includes(f.uid)) && (id === 'ballots' || s.ice.length))
        return plan(easy ? 5 : 10, 'Check this remote before the Corp can score there.')
      return
    case 'vault':
    case 'clinic':
    case 'seal': {
      const runs = m.runs?.[s.id] ?? 0
      if ((easy && runs) || (!hard && runs >= 2)) return
      return plan(
        progress[1] === goal.breaches - 1 ? 24 : hard ? 12 : 8,
        'Each breach here counts against the Corp, even if there are no cards to access.',
      )
    }
  }
}

// Once a required route is blocked, dig for the missing breaker or
// reserve the credits to install one already in the grip.
export function missionPreparation(x: Context, a: Action, id: string): Plan | undefined {
  const { v } = x,
    r = v.runner,
    mission = v.mission!
  if (mission.id === 'license') {
    if (a.kind === 'remove-tag') return plan(36, 'Clear the tag before the Corp has a turn to use it.')
    if (a.kind === 'play' && id === 'marjanah' && !x.breakers.some((b) => b.id === id))
      return plan(9.1, 'Install a free fracter to get through barriers into HQ.')
    if (
      a.kind === 'draw' &&
      r.deck &&
      r.hand.length < 4 &&
      x.m.success &&
      !r.tags &&
      !(mission.progress[1] && r.points >= goal.license) &&
      v.corp.credits >= 5
    )
      return plan(
        12,
        'After a successful run, Public Trail and a damage operation can threaten even an untagged Runner.',
      )
    if (r.tags && r.credits < 2) {
      if (a.kind === 'ability' && id === 'telework_contract') return plan(32, 'Fund tag removal.')
      if (a.kind === 'credit' && r.clicks > 2 - r.credits) return plan(30, 'Fund tag removal.')
      if (a.kind === 'draw' && r.hand.length < 4)
        return plan(29, 'Keep enough cards to survive a damage operation.')
    }
  }
  if (x.easy || !['photo', 'renew', 'license', 'terms'].includes(mission.id)) return
  if (mission.id === 'photo' && mission.progress[0] < goal.photo) return
  const walls = v.servers
    .filter((s) => mission.targets.includes(s.id))
    .flatMap((s) =>
      s.ice.filter((t) => t.id && !Number.isFinite(price(x, t, s)) && /end the run/i.test(spec(t).text)),
    )
  if (!walls.length) return
  const tool = (f: Face) =>
    classes[f.id!] && !x.breakers.some((b) => b.id === f.id) && walls.some((t) => supports(f.id!, t))
  if (a.kind === 'play' && r.hand.some((f) => f.id === id && tool(f)))
    return plan(9.5, 'Install a breaker for ice on a required server.')
  if (r.hand.some(tool)) {
    if (a.kind === 'credit' && r.credits < 6)
      return plan(7.3, 'Keep credits for the matching breaker in your grip.')
  } else {
    if (a.kind === 'play' && id === 'mutual_favor')
      return plan(10.5, 'Search for a breaker to open the required server.')
    if (a.kind === 'draw' && r.deck > 0 && r.hand.length <= r.handSize + 1)
      return plan(mission.id === 'photo' ? 8.9 : 5.7, 'Look for a breaker to get past the known ice.')
  }
}

export function missionChoice(x: Context, a: Action, f?: Face): Plan | undefined {
  const { v } = x
  const { id, progress, targets } = v.mission!
  const label = a.label.toLowerCase()
  if (
    v.focus?.id === 'mutual_favor' &&
    f?.id &&
    classes[f.id] &&
    !v.rig.concat(v.runner.hand).some((t) => t.id === f.id) &&
    v.servers.some(
      (s) =>
        targets.includes(s.id) &&
        s.ice.some((t) => t.id && supports(f.id!, t) && !Number.isFinite(price(x, t, s))),
    )
  )
    return plan(classes[f.id] === 'ai' ? 15 : 20, 'Get a breaker specifically for the required server.')
  if (id === 'fraud' && progress[0] < goal.fraud && !x.easy) {
    if (label.startsWith('pay') && v.actions.some((t) => /take.*tag/i.test(t.label)))
      return plan(14, 'Prevent the tag. Removing it later would still count toward the Corp’s objective.')
    if (progress[0] >= goal.fraud - 1 && v.focus?.id === 'funhouse' && label === 'end the run')
      return plan(15, 'Leave before giving the Corp the last tag.')
  }
  if (
    id === 'envelopes' &&
    f &&
    v.prompt?.startsWith('Access a card in the root of another server') &&
    v.servers.some((t) => targets.includes(t.id) && t.root.some((p) => p.uid === f.uid))
  ) {
    if (!f.id) return plan(5, 'Try a remote that hasn’t counted toward the objective yet.')
    if (spec(f)?.trash != null && v.runner.credits >= spec(f).trash!)
      return plan(20 - spec(f).trash!, 'Choose a root card you can afford to trash.')
  }
  if (v.phase === 'access' && label.startsWith('trash')) {
    if (id === 'photo' && progress[0] < goal.photo) return plan(9, 'Add another card to Archives.')
    if (
      id === 'envelopes' &&
      v.servers.some((s) => targets.includes(s.id) && s.root.some((p) => p.uid === v.focus?.uid))
    )
      return plan(18, 'Trash this root card to count the remote toward the objective.')
  }
}

export function defendedCentral(x: Context, s: Server): boolean {
  const mission = x.v.mission
  if (!mission || remote(s)) return false
  // HQ and R&D need defenses even if the Runner already visited this turn.
  if (mission.id === 'terms') return s.id === 'rd'
  if (mission.id === 'license') return s.id === 'hq'
  if (mission.id === 'photo' || mission.id === 'seal') return s.id === 'archives'
  if (mission.id === 'receipt') return s.id === 'archives' || (!mission.progress[0] && s.id === 'hq')
  return ['vault', 'clinic', 'renew'].includes(mission.id) && mission.targets.includes(s.id)
}
