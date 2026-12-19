import { cardAlias, joinMessages, msg, serverName as serverMessage } from '../../engine/messages.ts'
import { deadline, pushBy } from '../../heist/timing.ts'
import { serverName, theftTarget } from '../../heist/contacts.ts'
import { relayGuards, warehouseGuards, type IceClass } from '../../heist/plans.ts'
import type { Action, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { classes, price } from '../encounters.ts'
import { counters, has, plan, skip, spec } from '../shared.ts'
import { clicksToClear } from './targets.ts'

// One report or rezzed starting guard reveals the rotation. When blind,
// probe HQ unless holding a decoder. An R&D breach reveals both classes.
function relayLanes(x: Context) {
  if (x.v.heist!.ice) return relayGuards(x.v.heist!.ice)
  for (const site of ['hq', 'rd', 'archives'] as const) {
    if (site === 'archives' && x.v.heist!.contract !== 'dockworker') continue
    const guard = spec(x.server(site)?.ice[0])
    if (!guard) continue
    for (const type of ['barrier', 'code gate', 'sentry'] as const) {
      const lanes = relayGuards(type)
      if (guard.subtypes.includes(lanes[site === 'archives' ? 'hq' : site])) return lanes
    }
  }
}

function equipped(x: Context, type: IceClass) {
  return x.breakers.some(f => classes[f.id!] === type)
}

// A faceup guard is usable information even if the player has not bought
// the R&D report. The report still requires an actual central breach.
function projectGuard(x: Context) {
  const h = x.v.heist!
  if (h.project !== 'remote1') return
  const guard = x.server('remote1')?.ice[0]
  const type = (['barrier', 'code gate', 'sentry'] as const).find(t => spec(guard)?.subtypes.includes(t)) ?? h.ice
  return { type, stops: !!guard?.subs?.some(s => s.subEffect?.end) }
}

// After the Corp's first turn the regular planner accounts for new ice.
function openingBreaker(x: Context) {
  const { v } = x
  const h = v.heist!
  if (h.contract && h.pushing && !h.project) {
    const target = theftTarget(h.contract)
    const type = h.job === 'relay' ? relayLanes(x)?.hq ?? 'barrier' :
      target === 'hq' ? 'barrier' : target === 'rd' ? 'code gate' : 'sentry'
    if (!equipped(x, type)) return type
    return
  }
  if (h.project) {
    const guard = projectGuard(x)
    const project = guard?.type
    if (project && !equipped(x, project) && h.targets.includes('remote1') &&
        (guard.stops || h.pushing || x.m.success || v.runner.hand.some(c => classes[c.id!] === project))) return project
    return
  }
  if (h.pushing) return
  if ((h.edition ?? 0) >= 14 && h.job === 'warehouse') {
    // Outside Jinteki, an unknown sentry on Archives is often passable.
    // Save the tutor for HQ after success so it can install in one click.
    if (!h.progress && !spec(x.server('archives')?.ice[0]) &&
        spec(v.corp.identity)?.faction !== 'jinteki') return
    if (h.progress) {
      const need = warehouseGuards(h.edition, v.corp.identity.id).hq
      return !equipped(x, need) && x.server('hq')?.ice.length ? need : undefined
    }
  }
  if ((h.edition ?? 0) >= 14 && h.job === 'relay') {
    const lanes = relayLanes(x)
    for (const id of ['hq', 'rd'] as const) {
      const s = x.server(id)
      if (!s || !lanes || !h.targets.includes(id)) continue
      if (s.ice.some(i => i.id && i.subs?.some(a => a.subEffect?.end) && !Number.isFinite(price(x, i, s))) &&
          !equipped(x, lanes[id])) return lanes[id]
    }
  }
  if (v.turn !== 1) return
  if (h.job === 'skyhook') {
    const type = h.targets.includes('rd') ? 'code gate' : 'barrier'
    return equipped(x, type) ? undefined : type
  }
  if (h.job === 'switchyard' || h.job === 'sluice' || h.job === 'evidence' || h.job === 'vault' || h.job === 'exchange') return
  if (h.job === 'relay') {
    const lanes = relayLanes(x)
    if (!lanes) return
    const needed = (['hq', 'rd'] as const).filter(id => h.targets.includes(id)).map(id => lanes[id])
    if (h.contract === 'dockworker' && h.systemTarget?.status === 'stolen' && x.m.success)
      return needed.find(type => !equipped(x, type))
    if (needed.some(type => equipped(x, type))) return
    return needed.find(type => v.runner.hand.some(f => classes[f.id!] === type)) ?? needed[0]
  }
  // Orca can consume almost the whole opening budget. Against a Corp
  // without Jinteki's net damage, testing Archives can fund the HQ line.
  if (h.job === 'warehouse' && !h.progress && has(v.runner.hand, 'orca') &&
      !spec(x.server('archives')?.ice[0]) && spec(v.corp.identity)?.faction !== 'jinteki') return
  const type = h.job === 'lab' ? 'code gate' : h.progress ? 'barrier' : 'sentry'
  if (!equipped(x, type)) return type
}

const routes = {
  'code gate': 'Use a decoder to breach R&D on two different turns.',
  barrier: 'After Archives, use a fracter to get through the barrier on HQ.',
  sentry: 'Use a killer on the sentry guarding Archives before going to HQ.',
}

function routeReason(x: Context, type: keyof typeof routes) {
  if (x.v.heist!.contract && x.v.heist!.pushing && !x.v.heist!.project)
    return msg('Install a breaker for the {0} guarding {1}.', msg(type), serverMessage(serverName(theftTarget(x.v.heist!.contract))))
  if (x.v.heist!.project) {
    const breaker = ({ barrier: 'fracter', 'code gate': 'decoder', sentry: 'killer' } as const)[type]
    const tip = msg('Get a {0} for the {1} on Server 1.', msg(breaker), msg(type))
    return (x.v.heist!.projectAdvancement ?? 0) >= 2 ? joinMessages([tip, msg('The Corp may score next turn.')], ' ') : tip
  }
  if (x.v.heist!.job === 'skyhook') return type === 'code gate'
    ? 'A decoder covers both R&D breaches.' : 'Prepare for the HQ breach between visits to R&D.'
  if (x.v.heist!.job === 'warehouse' && type === 'code gate')
    return 'Bring a decoder for the code gate on HQ after Archives.'
  return x.v.heist!.job === 'relay'
    ? msg('Get a breaker for the {0} on {1}. Both breaches must happen this turn.', msg(type), msg(relayLanes(x)?.hq === type ? 'HQ' : 'R&D'))
    : routes[type]
}

// A board prize has to be taken before the last required breach. Treat it
// as a route of its own, leaving the job targets and completion rules intact.
export function prizeRun(x: Context, s: Server, via: string) {
  const { v, m } = x, h = v.heist!, t = h.systemTarget
  if (!t || !x.hard || ['pinhole_threading', 'chastushka', 'clean_getaway'].includes(via)) return
  const dropped = t.status === 'archives'
  if (dropped ? s.id !== 'archives' : t.status !== 'installed' || s.id !== t.lane) return
  if (h.job === 'relay' && (h.progress || v.turn === deadline(h) && v.runner.clicks <= 2)) return
  if ((h.edition ?? 0) >= 14 && h.job === 'relay' && !h.contract &&
      v.turn >= 2 && openingBreaker(x)) return
  if (m.reached?.[s.id] || v.runner.tags && v.runner.hand.length < 3) return
  const contract = !!h.contract
  // The Dockworker's Archives and HQ start with the same guard. An
  // Archives probe can pay for both breakers via Mutual Favor, but a
  // second detour late on turn two costs one of the two required runs.
  if (h.contract === 'dockworker') {
    const lanes = relayLanes(x)
    if (v.turn > 1 || v.runner.credits < 7 || lanes && !equipped(x, lanes.hq)) return
    return plan(30, 'Probe Archives first. HQ starts with a copy of the same ice. Breach HQ and R&D next turn.')
  }
  if (h.contract === 'technician' && !equipped(x, 'barrier') && s.ice.some(f => !f.id)) return
  if (h.contract === 'courier' && !equipped(x, warehouseGuards(h.edition, v.corp.identity.id).rd) &&
      s.ice.some(f => !f.id)) return
  const when = h.job === 'lab' && h.progress && !h.targets.length
  const urgency = counters(s.root.find(f => f.id === t.id)) >= 2
  return plan(when || urgency || dropped ? 26 : 21, contract
    ? 'Trash the upgrade here before the last breach to earn its hardware.'
    : 'Steal the agenda before the last breach to keep its hardware.')
}

export function prepRun(x: Context, s: Server, via: string) {
  const { v, m } = x, h = v.heist!
  if (h.job === 'exchange') {
    if (via === 'pinhole_threading' || via === 'chastushka' ||
        !s.root.length && !(s.id === 'hq' ? v.corp.hand.length : v.corp.deck)) return
    const multi = via === 'jailbreak' || via === 'conduit' ||
      s.id === 'hq' && !m.reached?.hq && has(v.rig, 'docklands_pass')
    return plan(multi ? 19 : 17, msg('Each card accessed on {0} counts toward the Exchange.', serverMessage(s.label)))
  }
  if (h.job === 'sluice' && !h.progress) {
    if (via === 'pinhole_threading') return
    return prizeRun(x, s, via) ?? plan(17, 'Open the gates with a remote breach before visiting Archives.')
  }
  if (h.job === 'switchyard' && s.id === 'rd')
    return plan(19, 'Breach R&D to open a line and scout the finale ice.')
  if (h.job === 'vault') {
    if (via === 'pinhole_threading') return
    return prizeRun(x, s, via) ?? plan(17, 'Breach a different remote for the Vault.')
  }
  if (h.job === 'relay' && !h.pushing) {
    if (h.progress) return plan(24, msg('Breach {0} before the relay resets at the end of this turn.', serverMessage(s.label)))
    const lanes = relayLanes(x)
    if (!lanes) {
      const probe = equipped(x, 'code gate') ? 'rd' : 'hq'
      return plan(s.id === probe ? 24 : 16, 'Probe this server to learn which ice protects HQ and R&D.')
    }
    if (equipped(x, s.id === 'hq' ? lanes.hq : lanes.rd))
      return plan(24, has(v.runner.hand, 'mutual_favor')
        ? msg('Your rig covers {0}. A success lets {1} fetch and install another breaker in one click.', serverMessage(s.label), cardAlias('Mutual Favor'))
        : msg('Start at {0} with your matching breaker.', serverMessage(s.label)))
    return plan(16, 'Leave time to breach the other central this turn.')
  }
  if (h.job === 'evidence') {
    if (h.project) {
      if (s.id === 'archives') return plan(25, 'The Audit agenda is in Archives. Run Archives to steal it.')
      if (s.id === 'remote1') {
        const guard = projectGuard(x)
        const ready = via === 's_dobrado' || !!guard?.type && equipped(x, guard.type)
        const urgent = !!h.projectAdvancement
        const probe = !guard?.type && (has(v.runner.hand, 'tread_lightly') || has(v.runner.hand, 's_dobrado'))
        if (!ready && guard?.stops && openingBreaker(x) && has(v.runner.hand, 'mutual_favor'))
          return plan(14, 'Fetch the matching breaker before running Server 1.')
        return plan(h.pushing || ready || urgent || probe ? 25 : guard?.type ? 14 : 19,
          'Steal the Audit agenda before the Corp scores it. Breach HQ and R&D to finish the job.')
      }
      const need = s.id === 'hq' ? 'barrier' : 'code gate'
      const ready = !s.ice.length || via === 's_dobrado' || equipped(x, need)
      if (s.id === 'rd' && h.project === 'remote1' && !projectGuard(x)?.type)
        return plan(ready ? 24 : 20, 'Breach R&D to identify the type of ice protecting the Audit agenda.')
      return plan(ready || h.project === 'stolen' ? 23 : 16, msg('Breach {0} to secure the Audit exit.', serverMessage(s.label)))
    }
    if (h.pushing) return plan(22, msg('Breach {0} to finish the pair of central breaches.', serverMessage(s.label)))
    if (s.id === 'hq' || s.id === 'rd') {
      const first = !h.scouted?.includes(s.id)
      const need = s.id === 'hq' ? 'barrier' : 'code gate'
      const ready = !s.ice.length || via === 's_dobrado' || x.breakers.some(f => classes[f.id!] === need)
      // Scout before the second pickup completes the job.
      if (first)
        return plan(ready || (v.turn === 1 && h.progress) ? 22 : 13,
          msg(h.boardCards ? 'Look for evidence on {0}. This breach also earns intel.'
            : 'Look for evidence on {0}. This breach also counts toward the bonus.', serverMessage(s.label)))
      if (s.id === 'rd' && m.reached?.rd && !via) return
      return plan(10, 'Find another card to steal or trash.')
    }
    if (s.id === 'archives')
      return v.corp.discard.some(f => spec(f)?.type === 'agenda')
        ? plan(18, 'Steal the agenda in Archives as evidence.') : undefined
    if (!s.root.length) return
    if (v.turn === 1 && s.id === 'remote1')
      return plan(20, 'Server 1 starts with an agenda. Steal it as evidence before the Corp can score it.')
    return plan(16, 'Steal or trash a card here to gather evidence.')
  }
  if (h.pushing) return plan(20, msg('Breach {0} before lockdown to claim the bonus.', serverMessage(s.label)))
  return plan(17, msg('Breach {0} to complete the next step of the job.', serverMessage(s.label)))
}

export function prepAction(x: Context, a: Action, id: string) {
  const { v } = x, h = v.heist!, r = v.runner, prepTurns = deadline(h) ?? Infinity
  // A prep flatline ends the whole heist. Before the first report, NBN
  // could be running Blackout. A spare click spent on gear or starting a
  // fresh Relay pair cannot finish the job or protect a three-card grip.
  const danger = h.plan === 'blackout' || (!h.plan && spec(v.corp.identity)?.faction === 'nbn')
  const drago = x.roots.some(f => f.id === 'drago_ivanov' && f.rezzed)
  if (x.hard && danger && (r.tags || drago) && r.hand.length <= 4 && r.clicks === 1 && v.turn < prepTurns) {
    const finish = h.progress && h.targets.length === 1 && x.server(h.targets[0])
    const canFinish = finish && finish.ice.reduce((sum, ice) =>
      sum + (ice.rezzed ? price(x, ice, finish) : Infinity), 0) <= r.credits
    if (!canFinish) {
      if (a.kind === 'remove-tag' && r.tags === 1 && !drago)
        return plan(36, 'Clear the last tag before NBN can play End of the Line.')
      if (a.kind === 'draw' && r.deck && r.hand.length === 3 && r.handSize >= 4)
        return plan(35, 'Keep four cards to survive End of the Line before attempting the next breach.')
      if (a.kind === 'play' && r.hand.length === 4 && !['lie_low', 'vrcation', 'steelskin_scarring'].includes(id))
        return plan(-1, 'Keep the fourth card in your grip while you are tagged.')
    }
  }
  if (h.systemTarget?.status === 'installed' && !r.tags && v.turn <= 3) {
    const contract = h.contract
    const type = contract === 'courier' ? warehouseGuards(h.edition, v.corp.identity.id).rd :
      contract === 'technician' ? 'barrier' : undefined
    if (type && !equipped(x, type) && (contract === 'courier' || h.progress)) {
      const tool = r.hand.find(c => classes[c.id!] === type)
      if (tool && a.kind === 'play' && tool.id === id)
        return plan(26, 'Install the breaker for the contract before the last required breach.')
      if (tool && a.kind === 'credit' && r.credits < (spec(tool)?.cost ?? 0) && v.corp.points < 2)
        return plan(21, 'Fund the breaker for the contract while the Corp is short of scoring out.')
    }
    if (h.progress && contract === 'technician' && equipped(x, 'barrier') &&
        v.corp.points < 2 && a.kind === 'credit' && r.credits < 5)
      return plan(21, 'Reserve credits for the ice and the upgrade’s trash cost.')
  }
  // Lab has a free window after its first R&D breach. If the other
  // lane needs a breaker already in grip, install it before the next turn.
  if (h.job === 'lab' && h.progress && !h.targets.length && h.systemTarget?.status === 'installed' && a.kind === 'play') {
    const lane = h.systemTarget.lane
    const type = lane === 'archives' ? 'sentry' : 'barrier'
    if (!equipped(x, type) && classes[id] === type)
      return plan(24, msg('Install the breaker for {0} while R&D cannot count again this turn.', serverMessage(serverName(lane))))
  }
  if (h.systems && h.job === 'lab' && h.progress === 1 && !h.targets.length && v.turn < prepTurns && !r.tags) {
    const fund = h.systemTarget?.status === 'installed'
      ? msg('R&D can count again next turn. Save credits for that breach and {0}.', serverMessage(serverName(theftTarget(h.contract))))
      : 'R&D can count again next turn. Save credits for the second breach.'
    const draw = 'You’ve breached R&D this turn. Draw before you try again next turn.'
    if (a.kind === 'play' && (id === 'creative_commission' || id === 'sure_gamble')) return plan(18, fund)
    if (a.kind === 'credit' && r.credits < 7 && r.hand.length >= 2) return plan(13, fund)
    if (a.kind === 'draw' && r.deck && r.hand.length < r.handSize) return plan(r.hand.length < 3 ? 14 : 11, draw)
    if (a.kind === 'play' && r.hand.length < 4 && ['steelskin_scarring', 'vrcation', 'lie_low'].includes(id))
      return plan(15, draw)
  }
  const missing = (h.edition ?? 0) >= 14 && (h.job === 'warehouse' && h.progress || h.job === 'relay') && openingBreaker(x)
  if (missing) {
    const breaker = r.hand.find(c => classes[c.id!] === missing)
    if (breaker && r.credits < (spec(breaker)?.cost ?? 0) && a.kind === 'credit')
      return plan(12, 'Fund the breaker before buying more setup cards.')
    if (!breaker && !has(r.hand, 'mutual_favor') && r.deck) {
      if (r.credits >= 5 && a.kind === 'play' && id === 'sure_gamble') return plan(15, 'Fund the breaker before spending down.')
      if (a.kind === 'play' && id === 'vrcation') return plan(12, 'Draw four to find a breaker or Mutual Favor.')
      if (a.kind === 'draw') return plan(9, 'Look for a breaker or Mutual Favor for this job.')
    }
  }
  if (a.kind === 'play') {
    if (v.turn === 1 && id === 'sure_gamble')
      return plan(31, 'Play Sure Gamble before ice or an install takes you below five credits.')
    if (h.job === 'exchange' && !h.progress && (id === 'docklands_pass' || id === 'conduit') &&
        !has(v.rig, id) && r.credits >= 4)
      return plan(20, 'Install before the first central breach to get more accesses.')
    const need = openingBreaker(x)
    if (need) {
      if (classes[id] === need) return plan(28, routeReason(x, need))
      if (id === 'mutual_favor' && !r.hand.some(f => classes[f.id!] === need))
        return plan(25, h.job === 'warehouse' && h.progress && (need === 'barrier' || need === 'code gate')
          ? msg('Fetch your {0} for HQ. After a successful run this turn, install it immediately.', msg(need === 'barrier' ? 'fracter' : 'decoder'))
          : routeReason(x, need))
    }
    if ((Number.isFinite(prepTurns) && ['docklands_pass', 'conduit', 'tailgate', 'wake_implant_v2a_jrj', 'jeitinho'].includes(id)) ||
        (id === 'daily_casts' && v.turn >= prepTurns - 1))
      return plan(0, 'Save credits for getting through the ice before lockdown.')
  }
  if (a.kind === 'credit' && r.credits < 7 && r.hand.length >= 2 && (v.turn < prepTurns || r.clicks > 1))
    return plan(6.1, 'Fund the next breach before spending on other tools.')
  if (a.kind === 'draw' && h.plan === 'blackout' && r.tags && v.turn < prepTurns &&
      r.deck && r.hand.length < 4 && clicksToClear(r.tags, r.credits) > r.clicks)
    return plan(11, 'If you end the turn tagged, keep four cards to survive End of the Line.')
  if (a.kind === 'draw' && h.pushing && h.job !== 'evidence' && theftTarget(h.contract) === 'remote1' &&
      spec(v.corp.identity)?.faction === 'jinteki' &&
      r.deck && r.hand.length < 3 && (v.turn < prepTurns || r.clicks > 1))
    return plan(24, 'Keep enough cards to absorb net damage on the way into Server 1.')
}

function cacheAdvice(x: Context) {
  const { v } = x, r = v.runner
  const h = v.heist!
  const remote = x.server(h.project === 'archives' ? 'archives' : theftTarget(h.contract))
  const time = (pushBy(h, v.turn) - v.turn) * 4 + r.clicks
  if (h.project || (h.contract && theftTarget(h.contract) !== 'remote1')) {
    if (!remote || h.project === 'unknown' || r.tags || r.hand.length < 2 || time < 1)
      return { push: false, reason: 'Take the safe exit. Your route to the bonus is uncertain.' }
    const type = h.job === 'relay' ? relayLanes(x)?.hq :
      remote.id === 'hq' ? 'barrier' : remote.id === 'rd' ? 'code gate' :
      remote.id === 'archives' ? 'sentry' : h.ice
    const inHand = type && !equipped(x, type) ? r.hand.find(c => classes[c.id!] === type) : undefined
    const costToInstall = inHand ? spec(inHand)?.cost ?? 0 : 0
    const clock = time - 1 - Number(!!inHand)
    const risk = remote.ice.some(f => !f.id) && (!type || (!equipped(x, type) && !inHand))
    const after = inHand ? { ...x, breakers: [...x.breakers, inHand] } : x
    const cost = remote.ice.reduce((n, f) => n + (f.id ? price(after, f, remote) : 4), 0)
    if ((risk && !has(r.hand, 's_dobrado')) || clock < 0 || cost + costToInstall > r.credits + clock)
      return { push: false, reason: msg('Take the safe exit. You may struggle to get through {0}.', serverMessage(remote.label)) }
    return { push: true, reason: msg(inHand ? 'Consider the bonus. Install your breaker, then run {0} before lockdown.'
      : 'Consider the bonus. Your rig can reach {0} before lockdown.', serverMessage(remote.label)) }
  }
  if (h.job === 'evidence') {
    const remaining = (['hq', 'rd'] as const).filter(id => !h.scouted?.includes(id))
    const s = x.server(remaining[0])
    if (remaining.length === 1 && s && !r.tags && r.hand.length >= 2) {
      const type = s.id === 'hq' ? 'barrier' : 'code gate'
      const cost = s.ice[0]?.id ? price(x, s.ice[0], s) : 4
      const covered = x.breakers.some(f => classes[f.id!] === type) && cost <= r.credits + time - 1
      const tutor = has(r.hand, 'mutual_favor') && time >= 5 && r.credits + time >= 10
      if (!s.ice.length || (s.ice.length === 1 && time >= 2 && (covered || tutor)))
        return { push: true, reason: msg('Consider the bonus. Only {0} remains and {1}', serverMessage(s.label),
          s.ice.length && !covered ? msg('{0} can fetch its breaker.', cardAlias('Mutual Favor')) : msg('you have a route to it.')) }
      if (time >= 6)
        return { push: true, reason: msg('Only {0} remains. You have time to draw for its breaker and try again if stopped.', serverMessage(s.label)) }
    }
    return { push: false, reason: msg('Keep the evidence. You still need to breach {0} at this site for the bonus.',
      remaining.length === 2 ? msg('HQ and R&D') : serverMessage(s?.label ?? '')) }
  }
  if (!remote || time < (h.systems ? 3 : 5))
    return { push: false, reason: 'Take the safe exit. There’s little time to recover from a stopped run.' }
  if (r.tags || r.hand.length < 2)
    return { push: false, reason: r.tags
      ? 'Take the safe exit before the Corp can use your tags.'
      : 'Take the safe exit. Your grip is small and a flatline would end the whole heist.' }
  if (remote.root.some(f => !f.id && counters(f)))
    return { push: false, reason: 'Take the safe exit. The advanced card in Server 1 could be an ambush.' }
  const type = v.heist!.ice
  const hidden = remote.ice.some(i => !i.id)
  if (hidden && h.systems) {
    const layers = remote.ice.length
    const budget = r.credits + time + (has(r.hand, 'overclock') ? 4 : 0)
    if (h.job === 'warehouse' && time >= 8 && budget >= 5 + 4 * layers)
      return { push: true, reason: 'With two turns of clicks left, you can probe Server 1, then draw or save for a second attempt.' }
    if (h.job === 'relay' && (r.credits + time >= layers * 3 || v.corp.credits <= 2))
      return { push: true, reason: 'Server 1 starts behind the same ice class as Relay HQ. Try the route that got you through HQ.' }
  }
  if (hidden && remote.ice.length > 1)
    return { push: false, reason: 'Take the safe exit. Additional ice may need a different breaker.' }
  if (hidden && (!type || !x.breakers.some(f => classes[f.id!] === type)))
    return { push: false, reason: type
      ? 'Take the safe exit. You lack an installed breaker for the reported ice class.'
      : 'Take the safe exit. You haven’t scouted the ice class guarding Server 1.' }
  const cost = remote.ice.reduce((cost, i) => cost + (i.id ? price(x, i, remote) : 4), 0)
  if (cost > r.credits + time - 3)
    return { push: false, reason: 'Take the safe exit. Getting through every layer of ice could cost the reward.' }
  return { push: true, reason: hidden
    ? 'Consider the bonus. Your rig covers the reported ice class and you have time to fund the run.'
    : 'Consider the bonus. You have time to get enough credits to pass the visible ice.' }
}

export function prepChoice(x: Context, a: Action, id: string) {
  if (a.mode === 'sell' || a.mode === 'publish') {
    const h = x.v.heist!
    const rush = h.plan === 'rush' || h.plan === 'paywall' || h.plan === 'fortress'
    return (a.mode === 'sell') === rush ? plan(10, rush
      ? 'Sell for credits to pressure a fast-scoring Corp immediately.'
      : 'Publish to fund repeated runs at Headquarters.') : skip
  }
  if (a.mode === 'theft') return plan(12, 'Both breaches are complete. Steal the system for future jobs or take the credits instead.')
  if (a.mode === 'extract' && x.v.actions.some(action => action.mode === 'theft')) return skip
  if (a.mode === 'extract' || a.mode === 'push') {
    const { push, reason } = cacheAdvice(x)
    return (a.mode === 'push') === push ? plan(8, reason) : skip
  }
  const h = x.v.heist!
  if (a.access === 'trash' && h.systemTarget?.status === 'installed' && h.systemTarget.id === x.v.focus?.id)
    return plan(a.accessSource === 'gourmand' ? 22 : 20, 'Trash the upgrade to earn its hardware when you finish this raid.')
  if (!h.pushing && a.access === 'trash') {
    if (h.job === 'evidence' && !h.project)
      return plan(a.accessSource === 'gourmand' ? 22 : 20, 'Trashing this card counts toward the evidence objective.')
    if (h.job === 'relay' && a.creditCost)
      return plan(-1, 'Save your credits to reach both centrals in one turn.')
  }
  if (x.v.focus?.id === 'mutual_favor') {
    const need = openingBreaker(x)
    // Beat the generic Mutual Favor preference for any seen ice. A visible
    // guard on the optional server must not override the required route.
    if (need && classes[id] === need) return plan(28, routeReason(x, need))
  }
}
