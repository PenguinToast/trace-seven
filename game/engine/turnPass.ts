import { createHash } from 'node:crypto'
import { cards } from '../catalog.ts'
import { stableJSON } from '../stableJSON.ts'
import type { Side } from '../types.ts'
import { sourcePiece, type Game, type Option } from './api.ts'
import { pricedChoice } from './choices.ts'
import { def } from './pieces.ts'
import { newlyFundedDamage } from './damageThreats.ts'

export type TurnPasses = Partial<Record<Side, Partial<Record<Side, string>>>>

export function forgetTurn(key: string) {
  if (key === 'forget-turn/corp') return 'corp'
  if (key === 'forget-turn/runner') return 'runner'
}

// A facedown agenda has to get the same new offer as a newly affordable
// asset. Saturate at the highest public root price, never the actual one.
const rootPrice = Math.max(...Object.values(cards)
  .filter(c => c.type === 'asset' || c.type === 'upgrade').map(c => c.cost ?? 0))

// A smaller offer is still covered. Fingerprint each opportunity separately
// so losing a play, target, or source of funds doesn't renew the others.
function opportunities(g: Game, side: Side, options: Option[], stackChanges: number) {
  const offers = new Set<string>()
  function include(...facts: unknown[]) {
    offers.add(createHash('sha256').update(stableJSON(facts)).digest('base64url'))
  }
  const decision = { side, phase: 'start-window', window: 'start-window' as const, options }
  const active = g.activeCards()
  let installs = false
  let beforeDraw = false
  for (const o of options) {
    if (o.kind === 'continue' || o.kind === 'rez' || o.kind === 'score' || o.secondary) continue
    const p = o[sourcePiece]
    const d = p && def(p)
    if (p && d?.smartStop && !d.smartStop({ game: g, source: p, window: 'start-window', option: o })) continue
    const install = d?.responseInstall
    installs ||= !!install
    beforeDraw ||= !install && side === 'runner' && g.active === 'runner'
    const choices = p && typeof install === 'function' ? install(g, p) : undefined
    const key = pricedChoice(decision, o)
    include('play', key, p?.marks.used, p?.counters, !!choices?.costWaived,
      // Drawing or shuffling doesn't add a target to a search of the whole stack.
      install === 'top' ? stackChanges : undefined,
      p && d?.emergencyGain?.(g, p), d?.carryFromStart && g.runner.clicks)
    // Keeping a heap install declines the ability at this cost, even
    // with different programs to install or trash. Hosted offers still
    // depend on the cards available on that specific host.
    for (const target of choices?.targets ?? []) {
      if (target.card.type === 'program' && (g.runner.discard.includes(target) || g.rig.includes(target))) continue
      include('install', key, target.uid)
    }
    if (p && d?.changesTurnStartAdvancements && g.active === 'corp')
      for (const target of active)
        if (def(target).usesAdvancementsAtTurnStart && d.changesTurnStartAdvancements(g, p, target))
          include('advance', key, target.uid, target.counters.advancement)
  }

  // A paid setup before an imminent draw can depend on the top card or
  // which cards can be put back from the heap. Installs are covered above.
  if (beforeDraw && active.some(p => def(p).readsStackAtTurnStart?.(g, p))) {
    include('stack', stackChanges)
    for (const target of g.runner.discard) include('heap', target.uid)
  }
  for (const p of active) {
    const d = def(p)
    if (side === 'runner' && g.active === 'corp' && d.threatensTurnStartDamage?.(g, p))
      include('damage', p.uid, p.counters, g.runner.hand.length)
    if (g.active === 'runner' && (d.purgeBefore?.['start-window']?.(g, p) ||
        side === 'runner' && d.chargeBefore?.(g, p, 'start-window')))
      include('trigger', p.uid, p.counters)
    if (installs && d.installCostResets) include('discount', p.uid, d.installCostResets(g, p))
  }
  if (side === 'corp') {
    // A hidden agenda must produce exactly the same pause as an asset.
    // Track the public slots and payment thresholds, never the legal menu
    // of rezzes/scores, which depends on private card identities.
    const slots = g.servers.flatMap(s => s.root.filter(p => !p.rezzed))
    for (const p of slots) {
      const advancement = p.counters.advancement || 0
      include('root', p.server, p.uid, p.installed, p.faceup, advancement,
        p.marks.noScoreRez === g.serial, p.marks.noScore === g.serial)
      if (g.active === 'corp' && advancement >= g.runner.hand.length) include('grip', p.uid)
    }
    if (slots.length) {
      for (let price = 1; price <= Math.min(rootPrice, g.corp.credits); price++) include('rez', price)
      if (g.corp.hand.length >= 3) include('pay-hq')
      if (g.corp.scored.some(p => !p.marks.noForfeit)) include('forfeit')
      if (g.active === 'corp') {
        if (g.installed('corp').length > 1) include('trash-installed')
        include('score', !!g.flags.noScore, g.runner.tags, g.runner.core, g.corp.badPub)
      }
      for (const p of active) {
        const d = def(p)
        if (d.mod?.rezCost || p.owner === 'corp' && (d.fundsRez || d.creditFor))
          include('funding', p.uid, p.counters, d.mod?.rezCost && Math.max(g.corp.points, g.runner.points) >= 4)
      }
    }
    if (g.active === 'corp' && !g.corp.deck.length) include('empty-rd')
  }
  return offers
}

export function turnPassQuote(g: Game, side: Side, options: Option[], stackChanges: number) {
  return '2/' + [...opportunities(g, side, options, stackChanges)].sort().join('/')
}

export function coversTurnPass(saved: string, g: Game, side: Side, options: Option[], stackChanges: number) {
  if (!saved.startsWith('2/'))
    return saved === legacyQuote(g, side, options, stackChanges, stableJSON) ||
      saved === legacyQuote(g, side, options, stackChanges, JSON.stringify)
  const declined = new Set(saved.slice(2).split('/'))
  for (const offer of opportunities(g, side, options, stackChanges)) if (!declined.has(offer)) return false
  return true
}

// Existing matches can carry either the original insertion-order fingerprint
// or the canonical one. Honor their narrower authorization until renewed.
function legacyQuote(g: Game, side: Side, options: Option[], stackChanges: number, stringify: typeof stableJSON) {
  const decision = { side, phase: 'start-window', window: 'start-window' as const, options }
  const menu = options.flatMap(o => {
    // Score and rez can be absent from a legal menu for private reasons.
    // Their public slots and possible payment changes are compared below.
    if (o.kind === 'continue' || o.kind === 'rez' || o.kind === 'score' || o.secondary) return []
    const p = o[sourcePiece]
    const d = p && def(p)
    const install = d?.responseInstall
    const choices = p && typeof install === 'function' ? install(g, p) : undefined
    return [stringify([
      pricedChoice(decision, o), p?.marks.used, p?.counters,
      p && d?.smartStop?.({ game: g, source: p, window: 'start-window', option: o }),
      choices?.targets.map(t => t.uid).sort(), !!choices?.costWaived,
      install === 'top' ? stackChanges : install === 'search' ? g.runner.deck.length : undefined,
      p && d?.emergencyGain?.(g, p),
    ])]
  }).sort()
  const roots = g.servers.flatMap(s => s.root.map(p => [
    s.id, p.uid, p.installed, p.rezzed, p.faceup, p.counters.advancement,
    p.marks.noScoreRez === g.serial, p.marks.noScore === g.serial,
  ]))
  const blind = g.servers.some(s => s.root.some(p => !p.rezzed && !p.faceup))
  const active = g.activeCards()
  const threats = active.flatMap(p => {
    const d = def(p)
    if (!d.on?.turnStart && !d.on?.beforeDraw && !d.mod?.rezCost && !d.creditFor && !d.fundsRez &&
        !d.purgeBefore?.['start-window'] && !d.chargeBefore && !d.threatensTurnStartDamage &&
        !d.readsStackAtTurnStart && !d.demandsRunnerClicks && !d.installCostResets) return []
    return [[p.uid, p.counters, d.threatensTurnStartDamage?.(g, p), d.chargeBefore?.(g, p, 'start-window'),
      d.installCostResets && [p.marks.used, d.installCostResets(g, p)],
      d.purgeBefore?.['start-window']?.(g, p), d.readsStackAtTurnStart?.(g, p), d.demandsRunnerClicks?.(g, p)]]
  })
  // A fresh heap target can matter before the first draw, even when the
  // button that puts it on top of the stack still looks identical.
  const stackDraw = side === 'runner' && g.active === 'runner' &&
    active.some(p => def(p).readsStackAtTurnStart?.(g, p))
  return createHash('sha256').update(stringify([
    g.active, side, menu, roots, threats, g[g.active].clicks, g.corp.points, g.runner.points,
    g.runner.tags, g.runner.core, g.runner.hand.length, !!g.runner.deck.length,
    stackDraw && [stackChanges, g.runner.discard.map(p => p.uid).sort()],
    g.active === 'corp' && [Math.min(2, g.corp.deck.length), newlyFundedDamage(g, -1, true)],
    blind && [Math.min(rootPrice, g.corp.credits), g.corp.badPub, g.corp.hand.length >= 3,
      g.corp.scored.some(p => !p.marks.noForfeit), g.installed('corp').length > 1],
  ])).digest('base64url')
}
