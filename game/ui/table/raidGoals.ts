import { findRig } from '../../engine/visitRig.ts'
import type { Language } from '../i18n/translator.ts'
import { display } from '../i18n/slots.ts'
import { catalogKey, type Translate } from '../i18n/messages.ts'
import { theftTarget } from '../../heist/contacts.ts'
import type { HeistView } from '../../heist/rules.ts'
import { breachRoutes, deadline, raidGoal } from '../../heist/timing.ts'
import { warehouseGuards } from '../../heist/plans.ts'
import { central, centralIds, serverLabel } from '../../engine/state.ts'
import type { View } from '../../types.ts'

// Evidence counts visits at this site, even before the choice to push.
// An ice or plan report brought in from an earlier raid does not count.
export function bonusTargets(raid: HeistView) {
  if (raid.project) return raid.project === 'remote1' || raid.project === 'archives' ? [raid.project] : []
  return raid.job === 'evidence'
    ? (['hq', 'rd'] as const).filter(id => !raid.scouted?.includes(id))
    : [theftTarget(raid.contract)]
}

export function raidServer(id: string, t: Translate) {
  if (id === 'remote') return display(t('a remote'))
  if (id.startsWith('remote')) return display(t('Server {n}', { n: display(id.slice(6)) }))
  return display(central(id) ? t(catalogKey(serverLabel(id))) : id)
}

export function bonusGoal(view: View, t: Translate) {
  const names = bonusTargets(view.heist!).map(id => raidServer(id, t))
  if (view.heist!.project) return names.length ? t('Steal the Audit agenda from {server}', { server: names[0] }) : t('Find and steal the Audit agenda')
  return names.length ? t('Breach {servers}', { servers: display(names.join(' ' + t('and') + ' ')) }) : t('Both centrals breached')
}

export function warehouseHint(view: View, t: Translate) {
  const { job, edition, progress, pushing } = view.heist!
  if (job === 'warehouse' && (edition ?? 0) >= 15 && view.turn <= 1 && !pushing && progress < raidGoal(job))
    return t('HQ') + ' · ' + t(warehouseGuards(edition, view.corp.identity.id).hq)
}

export function liveGoal(view: View, jeitinho: boolean, { t, title, names }: Pick<Language, 't' | 'title' | 'names'>) {
  const { job, pushing, progress, targets } = view.heist!
  if (view.winner) return names(t(catalogKey(view.reason ?? 'Job over')))
  if (job === 'hq') {
    const { goal, points, scored, hand, clicks } = view.runner
    const left = goal - points
    const amount = t(points ? (left === 1 ? '1 more point' : '{n} more points') : left === 1 ? '1 agenda point' : '{n} agenda points', { n: left })
    const alternative = () => t('{points} or {card}', { points: display(amount), card: title({ id: 'jeitinho' }) })
    const runs = view.heist!.centralRuns
    if (runs) {
      const count = scored.filter(c => c.id === 'jeitinho').length
      const installed = findRig(view, c => c.id === 'jeitinho')
      if (runs.length === 3) {
        if (installed) return t(count === 2 ? '{card} · Win available at turn end' : '{card} ready at turn end', { card: title({ id: 'jeitinho' }) })
        if (count === 2 && view.actions.some(a => a.kind === 'play' && a.id === 'jeitinho'))
          return t('{card} · 2/3 scored · All centrals run', { card: title({ id: 'jeitinho' }) })
        if (view.actions.some(a => a.kind === 'play' && a.id === 'deep_dive')) return t('{card} ready', { card: title({ id: 'deep_dive' }) })
      }
      if (runs.length && runs.length < 3 && clicks && (installed || hand.some(c => c.id === 'deep_dive'))) {
        const need = view.servers.filter(s => centralIds.includes(s.id) && !runs.includes(s.id))
        return title({ id: installed ? 'jeitinho' : 'deep_dive' }) + ' · ' + t('Need {servers}', { servers: display(need.map(s => t(catalogKey(s.label))).join(' + ')) })
      }
      return alternative() + ' ' + count + '/3'
    }
    return jeitinho ? alternative() : t('Steal {points}', { points: display(amount) })
  }
  if (view.heist!.project === 'stolen' && progress === 2) return t('Choose a payout')
  if (pushing) return bonusGoal(view, t)
  if (view.heist!.project) {
    if (progress === 2) return t('Both centrals breached')
    const missing = ['hq', 'rd'].filter(id => targets.includes(id)).map(id => raidServer(id, t))
    return t('Breach {servers}', { servers: display(missing.join(' + ')) }) + (view.heist!.project === 'stolen' ? ' · ' + t('Agenda stolen') : view.heist!.project === 'scored' ? ' · ' + t('Loot + credits') : '')
  }
  if (progress === raidGoal(job)) return t('Objective met')
  if (job === 'exchange') return t('HQ or R&D · {n} accesses', { n: display(progress + '/' + raidGoal(job)) })
  if (job === 'switchyard') return t('Breach {servers}', { servers: display(targets.map(id => raidServer(id, t)).join(' + ')) })
  const route = breachRoutes[job]
  if (route) {
    const remaining = route.slice(progress).map(id => raidServer(id, t))
    const repeat = route.slice(0, progress).includes(route[progress])
    return t(repeat ? 'Breach {servers} again' : 'Breach {servers}', { servers: display(remaining.join(' → ')) })
  }
  if (job === 'vault') {
    if (!progress) return t('Breach 2 different remotes')
    const hit = view.servers.find(s => !central(s.id) && !targets.includes(s.id))
    return hit ? raidServer(hit.id, t) + ' ✓ · ' + t('One more remote') : t('Breach another remote')
  }
  if (job === 'evidence') return t('Steal or trash') + ' · ' + progress + '/2'
  if (job === 'relay') return progress
    ? t('Breach {server} this turn', { server: t(targets.includes('hq') ? 'HQ' : 'R&D') })
    : t('Breach HQ + R&D in one turn')
  if (!progress) return t('Breach R&D on 2 turns')
  const due = deadline(view.heist!)
  if (!targets.length && due !== undefined && view.turn >= due) return t('No more turns for R&D')
  return t(targets.includes('rd') ? 'Breach R&D again' : 'Breach R&D next turn')
}

export function timeLeft(view: View, due: number, t: Translate) {
  const clicks = view.runner.clicks
  const active = view.active === 'runner'
  const turns = due - Math.max(0, view.turn - Number(!active))
  const now = t(clicks === 1 ? '1 click left this turn' : '{n} clicks left this turn', { n: clicks })
  return [active && now, turns > 0 && t(turns === 1 ? '1 more turn' : '{n} more turns', { n: turns })]
    .filter(Boolean).join(' · ')
}

// Only use the scouted strategy and your own hand. No inspection of
// facedown assets or inference about a particular hidden card.
export function thinGrip(view: View, t: Translate) {
  if (view.winner || !view.heist || (view.heist.edition ?? 0) < 9 || view.active !== 'runner') return
  const n = view.runner.hand.length
  const retaliation = view.heist.plan === 'damage'
  if (n > (retaliation ? 2 : 1)) return
  if (!retaliation && !view.servers.some(server => server.ice.some(ice => !ice.id))) return
  return {
    label: t(n === 1 ? '1 card in grip' : '{n} cards in grip', { n }),
    tip: retaliation ? 'Retaliation agendas can deal net damage on either turn.'
      : 'Damage beyond the cards in your grip ends the heist.',
  }
}
