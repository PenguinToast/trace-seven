import { serverName, theftTarget } from '../../heist/contacts.ts'
import type { HeistView } from '../../heist/rules.ts'
import { breachRoutes, deadline, raidGoal } from '../../heist/timing.ts'
import { warehouseGuards } from '../../heist/plans.ts'
import { central, centralIds } from '../../engine/state.ts'
import type { View } from '../../types.ts'

// Evidence counts visits at this site, even before the choice to push.
// An ice or plan report brought in from an earlier raid does not count.
export function bonusTargets(raid: HeistView) {
  if (raid.project) return raid.project === 'remote1' || raid.project === 'archives' ? [raid.project] : []
  return raid.job === 'evidence'
    ? (['hq', 'rd'] as const).filter(id => !raid.scouted?.includes(id))
    : [theftTarget(raid.contract)]
}

export function bonusGoal(view: View) {
  const names = bonusTargets(view.heist!).map(id => view.servers.find(s => s.id === id)?.label ?? 'Server 1')
  if (view.heist!.project) return names.length ? 'Steal the project from ' + names[0] : 'Find and steal the project'
  return names.length ? 'Breach ' + names.join(' and ') : 'Both centrals breached'
}

export function warehouseHint(view: View) {
  const { job, edition, progress, pushing } = view.heist!
  if (job === 'warehouse' && (edition ?? 0) >= 15 && view.turn <= 1 && !pushing && progress < raidGoal(job))
    return 'HQ · ' + warehouseGuards(edition, view.corp.identity.id).hq
}

export function liveGoal(view: View, jeitinho: boolean) {
  const { job, pushing, progress, targets } = view.heist!
  if (view.winner) return view.reason ?? 'Job over'
  if (job === 'hq') {
    const { goal, points, scored, hand, clicks } = view.runner
    const left = goal - points
    const amount = left + (points ? ' more' : ' agenda') + (left === 1 ? ' point' : ' points')
    const runs = view.heist!.centralRuns
    if (runs) {
      const count = scored.filter(c => c.id === 'jeitinho').length
      const installed = view.rig.some(c => c.id === 'jeitinho')
      if (runs.length === 3) {
        if (installed) return count === 2 ? 'End turn to win with Jeitinho' : 'Score Jeitinho at turn end'
        if (count === 2 && view.actions.some(a => a.kind === 'play' && a.id === 'jeitinho'))
          return 'Install Jeitinho to win at turn end'
        if (view.actions.some(a => a.kind === 'play' && a.id === 'deep_dive')) return 'Deep Dive ready'
      }
      if (runs.length && runs.length < 3 && clicks && (installed || hand.some(c => c.id === 'deep_dive'))) {
        const need = view.servers.filter(s => centralIds.includes(s.id) && !runs.includes(s.id))
        return (installed ? 'Jeitinho' : 'Deep Dive') + ' · Need ' + need.map(s => s.label).join(' + ')
      }
      return amount + ' or Jeitinho ' + count + '/3'
    }
    return jeitinho ? amount + ' or Jeitinho' : 'Steal ' + amount
  }
  if (view.heist!.project === 'stolen' && progress === 2) return 'Choose a payout'
  if (pushing) return bonusGoal(view)
  if (view.heist!.project) {
    if (progress === 2) return 'Both centrals breached'
    const missing = ['hq', 'rd'].filter(id => targets.includes(id)).map(id => id === 'hq' ? 'HQ' : 'R&D')
    return 'Breach ' + missing.join(' + ') + (view.heist!.project === 'stolen' ? ' · Project stolen' : view.heist!.project === 'scored' ? ' · Loot + credits' : '')
  }
  if (progress === raidGoal(job)) return 'Objective met'
  if (job === 'exchange') return 'HQ or R&D · ' + progress + '/' + raidGoal(job) + ' accesses'
  if (job === 'switchyard') return 'Breach ' + targets.map(server => server === 'archives' ? 'Archives' : server === 'rd' ? 'R&D' : 'HQ').join(' + ')
  const route = breachRoutes[job]
  if (route) {
    const remaining = route.slice(progress).map(id => id === 'remote' ? 'a remote' : serverName(id))
    const repeat = route.slice(0, progress).includes(route[progress])
    return ['Breach ' + remaining.join(' → ') + (repeat ? ' again' : ''), warehouseHint(view)].filter(Boolean).join(' · ')
  }
  if (job === 'vault') {
    if (!progress) return 'Breach 2 different remotes'
    const hit = view.servers.find(s => !central(s.id) && !targets.includes(s.id))
    return hit ? hit.label + ' ✓ · One more remote' : 'Breach another remote'
  }
  if (job === 'evidence') return 'Steal or trash · ' + progress + '/2'
  if (job === 'relay') return progress
    ? 'Breach ' + (targets.includes('hq') ? 'HQ' : 'R&D') + ' this turn'
    : 'Breach HQ + R&D in one turn'
  if (!progress) return 'Breach R&D on 2 turns'
  const due = deadline(view.heist!)
  if (!targets.length && due !== undefined && view.turn >= due) return 'No more turns for R&D'
  return targets.includes('rd') ? 'Breach R&D again' : 'Breach R&D next turn'
}

export function timeLeft(view: View, due: number) {
  const clicks = view.runner.clicks
  const active = view.active === 'runner'
  const turns = due - Math.max(0, view.turn - Number(!active))
  const now = clicks + (clicks === 1 ? ' click' : ' clicks') + ' left this turn'
  return [active && now, turns > 0 && turns + (turns === 1 ? ' more turn' : ' more turns')]
    .filter(Boolean).join(' · ')
}

// Only use the scouted strategy and your own hand. No inspection of
// facedown assets or inference about a particular hidden card.
export function thinGrip(view: View) {
  if (view.winner || !view.heist || (view.heist.edition ?? 0) < 9 || view.active !== 'runner') return
  const n = view.runner.hand.length
  const retaliation = view.heist.plan === 'damage'
  if (n > (retaliation ? 2 : 1)) return
  if (!retaliation && !view.servers.some(server => server.ice.some(ice => !ice.id))) return
  return {
    label: n + (n === 1 ? ' card' : ' cards') + ' in grip',
    tip: retaliation ? 'Retaliation agendas can deal net damage on either turn.'
      : 'Damage beyond the cards in your grip ends the heist.',
  }
}
