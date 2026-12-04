import { cards } from '../catalog.ts'
import type { Side } from '../types.ts'
import type { Decision, Game, Option, Piece, Value } from './api.ts'
import type { Policy, Stop } from './timing.ts'
import { sourcePiece } from './api.ts'
import { semanticId, semanticIds } from './choices.ts'
import { def } from './pieces.ts'
import { accessRoots, approachServers, breachServers, mayAccess, maySteal } from './approach.ts'
import { central } from './state.ts'
import { beforeVirusCashOut, beforeVirusTrigger, hasPurgeEffect } from './purge.ts'
import { canSpendOutsidePool } from './payments.ts'
import { gainsForDamage } from './cards/shared/runnerTiming.ts'

const facedown = (p: Piece) => !p.rezzed && !p.faceup
export const hiddenRoot = (g: Game) => g.servers.some(s => s.root.some(facedown))
const hiddenRemote = (g: Game) => g.servers.some(s => !central(s.id) && s.root.some(facedown))

// The Syndicate is exclusive to the two teaching lists. For constructed
// identities, only the announced room format can narrow the bluff pool.
function possibleDefense(g: Game, id: string) {
  return g.corp.identity.id !== 'the_syndicate_profit_over_principle' &&
    (!g.publicFormat || cards[id].formats.includes(g.publicFormat))
}

// A public discount or a restricted credit source may cover the shortfall.
// Never ask which card could actually be rezzed in a facedown slot.
function couldFundRez(g: Game, id: string) {
  return possibleDefense(g, id) &&
    (g.corp.credits >= (cards[id].cost ?? 0) || g.activeCards('corp').some(p =>
      def(p).mod?.rezCost || (p.counters.credit > 0 && def(p).creditFor)))
}

// A facedown ice could be Rime. Ask only if one more strength can
// change what a public breaker has to pay for this ice.
function strengthMatters(g: Game, ice: Piece) {
  if (!g.servers.some(s => s.id === ice.server && s.ice.some(facedown)) ||
      g.mod('preventBreak', ice) || !g.subs(ice).length) return false
  return g.rig.some(p => {
    if (!p.faceup) return false
    const b = def(p).breaker
    if (!b || (b.type !== 'all' && !g.subtype(ice, b.type))) return false
    const gap = g.strength(ice) - g.strength(p)
    if (gap < 0) return false
    const value = (v: number | Value) => typeof v === 'number' ? v : v(g, p, ice)
    const step = value(b.pump)
    if (gap && (step <= 0 || gap % step)) return false
    const pumps = gap ? gap / step : 0
    return value(b.breaks) > 0 && !g.run?.flags['noBreak' + p.uid] &&
      g.money('runner', 'ability', p) >= pumps * Math.max(0, value(b.pumpCost)) + Math.max(0, value(b.breakCost))
  })
}

// A pre-approach pass also covers the same paid abilities and bluffs at
// the rezzed ice. An intervening play or approach trigger clears the offer.
export type IceOffer = { ice?: Piece; declined?: Set<string> }

export function nextIce(g: Game) {
  const r = g.run
  return r && g.servers.find(s => s.id === r.server)?.ice[r.position - 1]
}

function publicSteal(g: Game) {
  if (!maySteal(g)) return false
  return accessRoots(g).some(s => s.root.some(p => p.faceup && p.card.type === 'agenda')) ||
    breachServers(g).some(id => id === 'archives' && g.corp.discard.some(p => p.faceup && p.card.type === 'agenda'))
}

// These decisions depend only on the public board. Even a facedown card
// the Corp can't rez gets a stop, so a pause doesn't give away its identity.
function boardStop(g: Game, side: Side, window: Stop) {
  const r = g.run
  if (side === 'runner') return window === 'encounter-ice' && !!r?.subs.some((s) => !s.broken && !s.fired)
  if ((window === 'initiation' || window === 'inward') && r?.position && !central(r.server))
    return !!nextIce(g)?.rezzed && g.servers.some(s => s.id === r.server && s.root.some(facedown)) &&
      (possibleDefense(g, 'mitra_aman') || possibleDefense(g, 'zato_city_grid'))
  if (window === 'approach-ice' && r?.ice) {
    if (!r.ice.rezzed) return true
    if (possibleDefense(g, 'rime') && strengthMatters(g, r.ice)) return true
    if (g.servers.some(s => s.id === r.server && s.root.some(facedown))) {
      if (r.ice.counters.advancement && couldFundRez(g, 'isaac_liberdade')) return true
      if (canSpendOutsidePool(g) && couldFundRez(g, 'shackleton_grid')) return true
    }
    if (!hiddenRemote(g)) return false
    if (g.subtype(r.ice, 'bioroid') && couldFundRez(g, 'trieste_model_bioroids')) return true
    return couldFundRez(g, 'prana_condenser') && g.subs(r.ice).some(({ effect }) => {
      const hit = effect.subEffect
      return (hit?.damage && !hit.core) || (hit?.damagePerTag && g.runner.tags)
    })
  }
  if (window === 'start-window') return (g.active === 'corp' || beforeVirusTrigger(g)) && hiddenRoot(g)
  if (window === 'response') return beforeVirusCashOut(g) && hiddenRoot(g)
  if (window === 'end-window' && g.active === 'runner')
    return g.servers.some(s => !s.root.some(p => p.rezzed && g.subtype(p, 'region')) &&
      s.root.some(p => facedown(p) && p.counters.advancement >= 2 &&
        s.root.some(q => q !== p && (facedown(q) || q.card.type === 'agenda' || def(q).advanceable))))
  if (window === 'approach-server') {
    const approaching = approachServers(g)
    return g.servers.some(s => approaching.includes(s.id) && s.root.some(facedown)) ||
      accessRoots(g).some(s => s.root.some(facedown)) ||
      (hiddenRoot(g) && publicSteal(g) && ['phat_gioan_baotixita', 'the_red_room',
        'magistrate_revontulet', 'vera_ivanovna_shuyskaya'].some(id => possibleDefense(g, id)))
  }
  return false
}

// A specialty rez can still give a timing clue away from the attacked
// server. A skipped opportunity can be informative too. Guard undo using
// the public opportunity, never by looking for the actual hidden card.
export function privateTiming(g: Game, side: Side, mode: Policy, window: Stop) {
  if (mode === 'able') {
    if (g.activeCards(side).some(p => def(p).smartBluff?.(g, p, window))) return true
    return side === 'corp' && window !== 'movement' && window !== 'encounter-ice' &&
      (hiddenRoot(g) || !!g.run?.ice && !g.run.ice.rezzed)
  }
  // Always and Pause next can stand in for the same hidden Smart option.
  if (mode === 'pass' || side !== 'corp') return false
  const r = g.run
  if (window === 'initiation' || window === 'inward')
    return !!r?.position && (g.servers.some(s => s.id === r.server && s.root.some(facedown)) ||
      (window === 'initiation' && hiddenRoot(g) && hasPurgeEffect(g)))
  if (window === 'approach-ice' && r?.ice?.rezzed)
    return g.servers.some(s => s.id === r.server && s.root.some(facedown))
  if (window === 'approach-server') return hiddenRoot(g) &&
    (mayAccess(g) || g.runner.tags > 0 || hasPurgeEffect(g) ||
      !!r?.source && (r.source.id === 'stargate' || r.source.id === 'burner'))
  if (window === 'end-window') return !!(g.flags.steal || g.flags.score) && hiddenRoot(g)
  if (window === 'response') return g.active === 'runner' && !g.runner.clicks &&
    g.runner.hand.length >= g.handSize('runner') && hiddenRemote(g)
  return false
}

export function priorityStop(
  g: Game,
  side: Side,
  mode: Policy,
  window: Stop,
  options: Option[],
  displaced: boolean,
  afterOpponent = false,
  prior?: IceOffer,
): Decision['pause'] {
  if (mode === 'always') return { reason: 'always' }
  if (mode === 'pass') return
  if (mode === 'able') return options.length ? { reason: 'able' } : undefined
  const timing = displaced ? 'movement' : window
  const declined = side === 'corp' && timing === 'approach-ice' && g.run?.ice?.rezzed &&
    prior?.ice === g.run.ice ? prior.declined : undefined
  if (!declined) {
    if (!displaced && boardStop(g, side, window)) return { reason: 'board' }
    if (g.activeCards(side).some(p => def(p).smartBluff?.(g, p, timing))) return { reason: 'board' }
  }
  const option = options.find(a => {
    if (declined?.has(semanticId({ side, phase: 'approach-ice', options }, a))) return false
    return smartStop(g, side, a, timing, afterOpponent)
  })
  if (option) return { reason: 'ability', option }
}

export function recordRunPass(game: Game, window: Stop, options: Option[]) {
  for (const option of options) {
    const source = option[sourcePiece]
    if (source && option.kind !== 'rez') def(source).onSmartPass?.({ game, source, window, option })
  }
}

// Only decide whether to pause. Every legal ability is still available
// in a window opened by another card, a public decision, or Hold.
function smartStop(game: Game, side: Side, option: Option, window: Stop, afterOpponent = false) {
  if (option.secondary) return false
  if (option.dynamic !== 'pump' && window === 'response' && side === game.active) return true
  const source = option[sourcePiece]
  const hook = source && (option.kind === 'rez' ? def(source).smartRez : def(source).smartStop)
  if (hook) return hook({ game, source, window, option, afterOpponent })
  // Unresolved subroutines already guarantee an encounter stop.
  return option.kind !== 'rez' && option.dynamic !== 'pump'
}

// Public installation choices can change without changing the ability's own
// identity. Include the visible targets, never the contents of a hidden pile.
function passKey(g: Game, serial: number, side: Side, useful: Option[], cover = false, legacy = false) {
  if (!cover && !useful.length) return ''
  const ids = semanticIds({ side, phase: 'response', options: useful })
  if (!legacy && useful.some(a => a.id === 'no_free_lunch' && a.abilityMode === 'gain'))
    ids.push('cash/' + gainsForDamage(g))
  if (!legacy && side === 'runner') for (const a of useful) {
    const source = a[sourcePiece]
    if (!source) continue
    const install = def(source).responseInstall
    if (typeof install === 'function') {
      const targets = install(g, source).map(p => p.uid).sort()
      ids.push(JSON.stringify([source.uid, targets, source.id === 'simulchip' && !!g.flags.trashedProgram]))
    }
  }
  ids.sort()
  if (cover) ids.push('purge')
  return JSON.stringify([serial, ids])
}

// A disappearing False Lead at one click doesn't renew a declined purge.
// Remember the smaller offer so gaining clicks can restore the opportunity.
export function samePurge(g: Game, previous: string, current: string) {
  if (!previous || !current || previous === current || !beforeVirusCashOut(g)) return false
  const [turn, ids] = JSON.parse(previous) as [number, string[]]
  const [nextTurn, next] = JSON.parse(current) as [number, string[]]
  return turn === nextTurn && next.every(id => ids.includes(id))
}

// Compare only public facts. In particular, the mandatory draw itself is
// expected, and neither its identity nor the contents of HQ enter the key.
export function discardContext(g: Game, beforeDraw = false) {
  const runner = g.activeCards('runner'), corp = g.activeCards('corp')
  return JSON.stringify([
    g.runner.hand.length, g.runner.deck.length, g.runner.tags, g.runner.core,
    g.runner.credits, g.corp.credits, g.corp.hand.length - Number(g.active === 'corp' && !beforeDraw),
    runner.map(p => [p.uid, p.counters.power || 0, !!p.marks.muted]),
    corp.map(p => p.uid),
    // The Class Act and Synapse Global can get a fresh first use.
    !!g.flags['draw:runner'] && runner.some(p => def(p).on?.beforeDraw),
    !!g.flags.removedTags && corp.some(p => def(p).on?.removeTag),
  ])
}

export function passAfterDiscard(g: Game, options: Option[], withInstalls = false) {
  const useful = options.filter(a => {
    const source = a[sourcePiece]
    if (!source) return false
    if (withInstalls && def(source).responseInstall) return smartStop(g, 'runner', a, 'start-window')
    return def(source).carryFromDiscard?.(a) && smartStop(g, 'runner', a, 'end-window')
  })
  if (useful.length) return { key: passKey(g, g.serial + 1, 'runner', useful), context: discardContext(g) }
}

export function passedInstallBeforeTurn(g: Game, pass: { key: string; context: string }, options: Option[]) {
  // A reset once-per-turn ability, newly rezzed source or impending damage
  // deserves a fresh decision before turn-start effects resolve.
  if (pass.context !== discardContext(g, true)) return false
  const useful = options.filter(a => smartStop(g, 'runner', a, 'start-window'))
  if (!useful.length || !useful.every(a => a[sourcePiece] && def(a[sourcePiece]).responseInstall)) return false
  return pass.key === responseKey(g, 'runner', options)
}

// A response pass covers the same useful plays between clicks this turn.
export function responseKey(g: Game, side: Side, options: Option[], legacy = false) {
  // Do not give away a hidden Mavirus by splitting the Runner's combined
  // action menu only when the purge is legal, or on each subsequent click.
  const cover = side === 'corp' && beforeVirusCashOut(g) && hiddenRoot(g)
  const useful = options.filter(a => !(cover && a.kind === 'rez') &&
    !(legacy && a.id === 'no_free_lunch' && a.abilityMode === 'gain') && smartStop(g, side, a, 'response'))
  return passKey(g, g.serial, side, useful, cover, legacy)
}
