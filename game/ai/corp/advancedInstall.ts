import type { CardHints } from '../../engine/cardHints.ts'
import { cardHints } from '../../registry.ts'
import type { Action, Face, Server } from '../../types.ts'
import { classes, encounterInstallCost } from '../encounters.ts'
import { corpTraits } from '../traits.ts'
import type { Context } from '../context.ts'
import { isAgenda, left, plan, type Plan, remote, skip, spec } from '../shared.ts'
import { agendaRisk, centralAccesses } from './agendaRisk.ts'
import { scoringDefense } from './defense.ts'
import { corpInstall } from './install.ts'
import { defaultServer, deferredScore, findScoringLine } from './scoring.ts'

type Route = NonNullable<CardHints['advancedInstall']>

// Keep enough to rez the first ice and finish next turn. Spare clicks
// next turn may buy credits. Do not count a future draw or a second install.
function cover(x: Context, target: Face, ice: Face, s: Server): Plan {
  const { corp: c, runner: r } = x.v
  const need = Math.max(0, left(target))
  if (need > 3 || c.deck < 1) return skip
  const budget = c.credits - Math.max(0, need - (3 - need))
  if (budget < (spec(ice).cost ?? 0)) return skip
  // One exposed layer is the whole defense. Price a matching program the
  // Runner could install and use, without assuming it is already in grip.
  const opponent = x.opponent
  if (r.hand.length && opponent?.list && Object.keys(opponent.list).some(id =>
    classes[id] && opponent.possible(id) && encounterInstallCost(x, id, ice, s) <= r.credits + 2)) return skip
  const guard = scoringDefense(x, { ...s, root: [target], ice: [ice] }, budget)
  if (!guard.stop && guard.tax < r.credits + 4) return skip
  return plan(22 + Math.min(12, guard.tax) / 10, 'Cover the new agenda before the Runner gets a turn.')
}

export function coverDeferredScore(x: Context, s: Server, f: Face) {
  if (!x.strategy.planFromDeck || s.ice.length || spec(f).type !== 'ice') return
  const target = s.root.find(isAgenda)
  if (!target || !deferredScore(x, target)) return
  const guard = cover(x, target, f, s)
  if (guard !== skip || !x.opponent?.list || (spec(f).cost ?? 0) > x.v.corp.credits) return guard
  // A draw during resolution can unlock a breaker. Once committed, still
  // charge for the run if no complete stop remains.
  const { tax } = scoringDefense(x, { ...s, ice: [f] }, x.v.corp.credits)
  return tax > 0 ? plan(17 + Math.min(10, tax) / 10, 'Make the Runner pay to reach the unprotected agenda.') : skip
}

// Short agendas can score on the same schedule by installing normally.
// The second remote can still earn the extra click when it hides an ambush.
function delayedTarget(hand: Face[], f: Face) {
  return isAgenda(f) && (left(f) > 3 || hand.some(t => cardHints[t.id!]?.accessDamage?.perAdvancement))
}

export function strandedInstall(x: Context, f: Face) {
  const route = cardHints[f.id!]?.advancedInstall
  if (route?.from !== 'hq' || !route.delayed) return false
  const { hand } = x.v.corp
  return !hand.some(t => spec(t).type === 'ice') || !hand.some(t => delayedTarget(hand, t))
}

function destination(x: Context, route: Route, f: Face, s: Server): Plan {
  if (!isAgenda(f) || !remote(s)) return skip
  const target = { ...f, counters: { advancement: route.counters } }
  const { corp: c } = x.v
  if (route.from === 'hq') {
    if (!delayedTarget(c.hand, f)) return skip
    if (s.id !== 'new' || c.clicks < 1) return skip
    let ice: Face | undefined, best = 0
    for (const t of c.hand) {
      if (spec(t).type !== 'ice') continue
      const guard = cover(x, target, t, s)
      if (guard.score > best) {
        best = guard.score
        ice = t
      }
    }
    if (!ice) return skip
    return {
      ...plan(12 + (spec(f).points ?? 0), 'Install with counters and save a click to protect the agenda.'),
      install: { agenda: f, cover: ice },
    }
  }
  // A short agenda may score even after the last click. Otherwise require
  // a real scoring window in an existing remote.
  if (!findScoringLine(x, s, target, true)) {
    const reward = cardHints[f.id!]?.outsideHQBonus
    const need = Math.max(0, left(target) - (reward?.counters ?? 0))
    if (!s.ice.length || !c.deck || need > 3) return skip
    const budget = c.credits + (reward?.credits ?? 0)
    const guard = scoringDefense(x, s, budget)
    if (budget - guard.paid + c.clicks + (3 - need) < need) return skip
  }
  const room = corpInstall(x, s, target)
  if (room === skip) return skip
  const rescue = c.discard.includes(f) ? 2 : cardHints[f.id!]?.outsideHQBonus ? 1 : 0
  return {
    ...plan(room.score + rescue, 'Recover an agenda with counters and finish it in the scoring window.'),
    install: { agenda: f },
  }
}

function value(x: Context, route: Route, f: Face) {
  // Forecast the actual source. Even a card selected from HQ will arrive
  // from Archives, which can change its install bonus and available tools.
  const { corp } = x.v
  if (route.from === 'archives') {
    const hand = corp.hand.filter(t => t !== f)
    const discard = corp.discard.map(t => t === f || t.facedown ? t : { ...t, facedown: true })
    x = { ...x, v: { ...x.v, corp: { ...corp, hand, discard } } }
  }
  let best = destination(x, route, f, defaultServer)
  if (route.from === 'archives') for (const s of x.v.servers) {
    const option = destination(x, route, f, s)
    if (option.score > best.score) best = option
  }
  return best
}

function bestTarget(x: Context, route: Route) {
  const c = x.v.corp
  const pool = route.from === 'archives' ? [...c.discard, ...c.hand] : c.hand
  let best: { target: Face; play: Plan } | undefined
  for (const f of pool) {
    if (!isAgenda(f)) continue
    // A triple that installs and advances twice costs as many clicks as
    // doing it by hand. Save the recovery unless changing the source pays.
    if (route.from === 'archives' && c.hand.includes(f) && !cardHints[f.id!]?.outsideHQBonus) continue
    const play = value(x, route, f)
    if (play !== skip && (!best || play.score > best.play.score)) best = { target: f, play }
  }
  return best
}

export function advancedInstallPlay(x: Context, a: Action, f: Face) {
  const route = cardHints[f.id!]?.advancedInstall
  if (!route || !x.strategy.planFromDeck) return
  if (x.roots.some(isAgenda)) return skip
  const c = x.v.corp
  // A normal install behind an existing stop can finish on the same
  // turn and leaves the next piece of ice available for the centrals.
  if (route.from === 'hq' && x.v.servers.some(s => {
    if (!remote(s) || !s.ice.length || s.root.some(t => spec(t).type !== 'upgrade')) return false
    return c.hand.some(t => {
      if (!isAgenda(t) || left(t) > c.clicks - 1 + 3 || corpInstall(x, s, t) === skip) return false
      const budget = c.credits - Math.max(0, left(t) - 3)
      const guard = scoringDefense(x, s, budget)
      return guard.stop || guard.tax >= x.v.runner.credits + 4
    })
  })) return skip
  const corp = {
    ...c, hand: c.hand.filter(t => t !== f), clicks: c.clicks - (a.clickCost ?? 1),
    credits: a.poolAfter ?? c.credits - (a.creditCost ?? spec(f).cost ?? 0),
  }
  // Installing from the operation's choice costs no further click.
  const after: Context = { ...x, v: { ...x.v, corp, phase: 'choice' } }
  const best = bestTarget(after, route)
  // A single delayed install can also hide an advanced ambush. If
  // there is no protected agenda, leave that choice to its valuation.
  if (!best && route.from === 'hq' && route.newRemotes === 1) return
  return best?.play ?? skip
}

// The agenda has left HQ, but the ice for its remote is still in hand.
// Any one ice removes the same blank from the next HQ access.
function exposesHQ(x: Context, asset: Face) {
  const { v } = x
  const hq = x.server('hq')
  if (!x.opponent?.list || !hq) return false
  const ice = v.corp.hand.find(t => spec(t).type === 'ice')
  const hand = v.corp.hand.filter(t => t !== asset && t !== ice)
  const after = { ...v, corp: { ...v.corp, hand } }
  const risk = agendaRisk(after, hq, centralAccesses(v, hq))
  if (!risk || risk.win < 0.5 || risk.win <= (x.strategy.breach(hq, ice)?.win ?? 0)) return false
  const guard = scoringDefense({ ...x, v: after }, hq, v.corp.credits)
  return !guard.stop && guard.tax <= v.runner.credits + 3
}

export function advancedInstallChoice(x: Context, a: Action, f?: Face) {
  if (!x.strategy.planFromDeck || (a.pickPurpose !== 'install' && a.pickPurpose !== 'trash')) return
  const { v } = x
  const operation = v.corp.other.findLast(t => t.otherZone === 'resolving')
  const route = cardHints[operation?.id ?? '']?.advancedInstall
  if (!route) return
  if (a.pickPurpose === 'trash') {
    if (v.focus?.uid !== operation?.uid || route.from !== 'archives' || !route.trashFromHQ || !f) return
    if (v.pickProgress?.picked.length || !isAgenda(f)) return skip
    const best = bestTarget(x, route)
    return best?.target === f ? best.play : skip
  }
  // A nested free install on a different remote could consume the only
  // ice we budgeted or take the decoy without giving it counters.
  if (route.from === 'hq' && v.focus && f && a.fixedServer && x.roots.some(isAgenda) &&
      (a.fixedServer === 'new' || spec(f).type === 'ice')) return skip
  // Card handles change when Archives turns facedown. Re-evaluate the
  // actual offers instead of carrying a selection across the zone change.
  if (route.from === 'archives' && a.server && v.focus && v.corp.discard.some(t => t.uid === v.focus?.uid))
    return destination(x, route, v.focus, x.server(a.server) ?? defaultServer)
  if (v.focus || !f || (route.from === 'hq' ? a.fixedServer !== 'new' : !v.corp.discard.includes(f))) return
  if (route.from === 'hq' && route.newRemotes === 1 && !isAgenda(f)) return
  if (!x.roots.some(isAgenda)) return value(x, route, f)
  // A second new remote can conceal an ambush. Preserve the ice for the
  // agenda and never expose a second agenda as the decoy.
  const damage = cardHints[f.id!]?.accessDamage
  if (route.from === 'hq' && spec(f).type === 'asset') {
    if (exposesHQ(x, f)) return skip
    if (damage?.perAdvancement && damage.cost <= v.corp.credits)
      return plan(8, 'Pair the agenda with an advanced ambush.')
    if (corpTraits.sustainedAssets.has(f.id!) && !spec(f).unique)
      return plan(4, 'Set up income in the second remote.')
  }
  return skip
}
