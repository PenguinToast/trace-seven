import { cards, decks, fixedList, type Card } from '../catalog.ts'
import { ruleIndex } from './ruleIndex.ts'
import type { Side } from '../types.ts'
import type { Decision, Game, Option, Piece } from './api.ts'
import type { Policy, Stop } from './timing.ts'
import { choiceValue, sourcePiece } from './api.ts'
import { semanticIds } from './choices.ts'
import { def } from './pieces.ts'
import { accessRoots, approachServers, breachServers, hasCentralReplacement, mayAccess, maySteal } from './approach.ts'
import { central } from './state.ts'
import { beforeVirusCashOut, beforeVirusTrigger, hasPurgeEffect } from './purge.ts'
import { newlyFundedDamage } from './damageThreats.ts'

const facedown = (p: Piece) => !p.rezzed && !p.faceup
export const hiddenRoot = (g: Game) => g.servers.some(s => s.root.some(facedown))
const hiddenRemote = (g: Game) => g.servers.some(s => !central(s.id) && s.root.some(facedown))

// Only the public format and identities exclusive to fixed teaching lists
// narrow the pool. Never use the actual decks or inspect an unknown slot.
const teaching = Object.values(decks).filter(d =>
  d.side === 'corp' && fixedList(d.format) && !cards[d.identity].formats.length)
function possibleDefense(g: Game, card: Card) {
  const format = g.publicFormat
  if (format && fixedList(format)) return Object.hasOwn(decks[format + '-corp'].cards, card.id)
  if (format && !card.formats.includes(format)) return false
  return !teaching.some(d => d.identity === g.corp.identity.id) ||
    teaching.some(d => d.identity === g.corp.identity.id && Object.hasOwn(d.cards, card.id))
}

// A public discount or a restricted credit source may cover the shortfall.
function couldFundRez(g: Game, card: Card) {
  return g.corp.credits >= (card.cost ?? 0) || g.activeCards('corp').some(p =>
    def(p).mod?.rezCost || (p.counters.credit > 0 && def(p).creditFor))
}

// A second hidden slot can supply cash or a discount before the purge.
// Do not inspect installed identities, the deck or private credit choices.
function purgeBluff(g: Game) {
  const slots = g.servers.reduce((n, s) => n + s.root.filter(facedown).length, 0)
  return slots > 0 && ruleIndex().rezBluffs.purge.some(card => possibleDefense(g, card) &&
    (couldFundRez(g, card) || slots > 1 || g.activeCards('corp').some(p => def(p).fundsRez)))
}

// A pre-approach pass also covers the same paid abilities and bluffs at
// the rezzed ice. An intervening play or approach trigger clears the offer.
// Record the identity of a paid ability once, independent of the window
// where the player saw it. No prices, labels, input keys or menu indices.
export type PaidAbility = {
  kind: string; copy?: string; print?: string; target?: string; server?: string
  dynamic?: string; mode?: string | number
}
export function paidAbility(o: Option): PaidAbility {
  return { kind: o.kind, copy: o.card, print: o.id, target: o.target,
    server: o.server, dynamic: o.dynamic, mode: o[choiceValue] }
}
export function samePaidAbility(a: PaidAbility, o: Option) {
  return a.kind === o.kind && a.copy === o.card && a.print === o.id && a.target === o.target &&
    a.server === o.server && a.dynamic === o.dynamic && a.mode === o[choiceValue]
}
export type IceOffer = { ice?: Piece; declined?: PaidAbility[] }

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
      ruleIndex().rezBluffs.beforeApproach.some(card => possibleDefense(g, card))
  if (window === 'approach-ice' && r?.ice) {
    const ice = r.ice
    if (!ice.rezzed) return true
    return ruleIndex().rezBluffs.atIce.some(({ card, from, useful }) => {
      const slot = from === 'remote' ? hiddenRemote(g) : g.servers.some(s =>
        s.id === (from === 'ice' ? ice.server : r.server) && s[from].some(facedown))
      return slot && possibleDefense(g, card) && couldFundRez(g, card) && useful(g, ice)
    })
  }
  if (window === 'start-window') return g.active === 'corp' ? hiddenRoot(g) : beforeVirusTrigger(g) && purgeBluff(g)
  if (window === 'response') return beforeVirusCashOut(g) && purgeBluff(g)
  if (window === 'end-window' && g.active === 'runner')
    return ruleIndex().rezBluffs.afterDiscard.some(useful => useful(g))
  if (window === 'approach-server') {
    const approaching = approachServers(g)
    return g.servers.some(s => approaching.includes(s.id) && s.root.some(facedown)) ||
      accessRoots(g).some(s => s.root.some(facedown)) ||
      (hiddenRoot(g) && publicSteal(g) && ruleIndex().rezBluffs.beforeSteal.some(card => possibleDefense(g, card)))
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
      hasCentralReplacement(g))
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
    if (declined?.some(ability => samePaidAbility(ability, a))) return false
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
  if (!legacy && side === 'runner') for (const a of useful) {
    const source = a[sourcePiece]
    if (!source) continue
    const { emergencyGain, responseInstall } = def(source)
    if (emergencyGain && a.abilityMode === 'gain') {
      const need = 'cash/' + emergencyGain(g, source)
      if (!ids.includes(need)) ids.push(need)
    }
    if (typeof responseInstall === 'function') {
      const { targets, costWaived = false } = responseInstall(g, source)
      ids.push(JSON.stringify([source.uid, targets.map(p => p.uid).sort(), costWaived]))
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
export function discardContext(g: Game, beforeDraw = false, corpCredits = g.corp.credits) {
  const runner = g.activeCards('runner'), corp = g.activeCards('corp')
  return JSON.stringify([
    g.runner.hand.length, g.runner.deck.length, g.runner.tags, g.runner.core,
    g.runner.credits, corpCredits, g.corp.hand.length - Number(g.active === 'corp' && !beforeDraw),
    runner.map(p => [p.uid, p.counters.power || 0, !!p.marks.muted]),
    corp.map(p => p.uid),
    // The Class Act and Synapse Global can get a fresh first use.
    !!g.flags['draw:runner'] && runner.some(p => def(p).on?.beforeDraw),
    !!g.flags.removedTags && corp.some(p => def(p).on?.removeTag),
  ])
}

// Keep the original spelling of the pass in v2 digests. Only compare
// membership here: the order activeCards enumerates the two sides is not
// itself a change to the public board.
function sameDiscardContext(saved: string, current: string) {
  if (saved === current) return true
  const normalize = (context: string) => {
    const facts = JSON.parse(context)
    facts[7].sort(([a]: [string], [b]: [string]) => a < b ? -1 : a > b ? 1 : 0)
    facts[8].sort()
    return JSON.stringify(facts)
  }
  return normalize(saved) === normalize(current)
}

// Compare only after the useful option keys (including targets) match.
// A routine payout alone need not repeat a declined install. Keep the
// original serialized context because pending passes are part of the save.
export function changedBeforeAction(g: Game, context: string, options: Option[]) {
  if (g.flags.score || g.flags.revealed) return true
  if (sameDiscardContext(context, discardContext(g))) return false
  if (g.active !== 'corp') return true
  const credits: number = JSON.parse(context)[5]
  return credits >= g.corp.credits || !sameDiscardContext(context, discardContext(g, false, credits)) ||
    newlyFundedDamage(g, credits, true) ||
    options.some(a => smartStop(g, 'runner', a, 'response') && !(a[sourcePiece] && def(a[sourcePiece]).responseInstall))
}

// Carry only the opportunities already urgent before the Runner's first
// click. A normal four-click start still leaves a fresh two-click deadline.
export function passAtRunnerStart(g: Game, options: Option[]) {
  const useful = options.filter(a => a[sourcePiece] && def(a[sourcePiece]).carryFromStart &&
    smartStop(g, 'corp', a, 'response'))
  if (useful.length) return { key: passKey(g, g.serial, 'corp', useful), context: discardContext(g) }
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
  if (!sameDiscardContext(pass.context, discardContext(g, true))) return false
  const useful = options.filter(a => smartStop(g, 'runner', a, 'start-window'))
  if (!useful.length || !useful.every(a => a[sourcePiece] && def(a[sourcePiece]).responseInstall)) return false
  return pass.key === responseKey(g, 'runner', options)
}

// A response pass covers the same useful plays between clicks this turn.
export function responseKey(g: Game, side: Side, options: Option[], legacy = false) {
  // Do not give away a hidden Mavirus by splitting the Runner's combined
  // action menu only when the purge is legal, or on each subsequent click.
  const cover = side === 'corp' && beforeVirusCashOut(g) && (legacy ? hiddenRoot(g) : purgeBluff(g))
  const useful = options.filter(a => {
    if (cover && a.kind === 'rez') return false
    const source = a[sourcePiece]
    if (legacy && a.abilityMode === 'gain' && source && def(source).emergencyGain) return false
    return smartStop(g, side, a, 'response')
  })
  return passKey(g, g.serial, side, useful, cover, legacy)
}
