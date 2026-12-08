import { cardHints } from '../../registry.ts'
import type { Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { isAgenda, left, remote, spec } from '../shared.ts'
import { defaultServer, findScoringLine, scoringPoints } from './scoring.ts'

// Project three clicks with the known bank and no help from the mandatory
// draw. Use the same accelerator search as the actual scoring decision.
export function nextScore(x: Context, hand: Face[], discard: Face[]) {
  const corp = { ...x.v.corp, hand, discard, clicks: 3, playedDouble: false }
  const next: Context = {
    ...x, m: { ...x.m, usedTools: [], cannotScore: false },
    v: { ...x.v, corp, phase: 'action', active: 'corp' },
  }
  const installed = x.roots.find(isAgenda)
  if (installed) {
    const site = x.v.servers.find(s => s.root.includes(installed))!
    return findScoringLine(next, site, installed, false) ? scoringPoints(next, installed) : 0
  }
  const servers = [defaultServer, ...x.v.servers.filter(s =>
    remote(s) && (s.ice.length || s.root.length) && s.root.every(t => spec(t).type === 'upgrade'))]
  let best = 0
  for (const f of hand) {
    if (!isAgenda(f)) continue
    const points = scoringPoints(next, f)
    if (points > best && servers.some(s => findScoringLine(next, s, f, true))) best = points
  }
  return best
}

// Mandatory discards and card effects select a group before moving it.
// A discarded agenda can still fuel Moon Pool. A shuffled copy cannot.
export function costsScore(x: Context, f: Face, destination: 'discard' | 'deck' | 'shuffleHQ') {
  const { corp: c, pickProgress, actions } = x.v
  const pending = c.hand.filter(t => pickProgress
    ? pickProgress.picked.includes(t.uid) : !actions.some(a => a.card === t.uid))
  const hand = c.hand.filter(t => !pending.includes(t))
  const facedown = (t: Face) => ({ ...t, facedown: true })
  const discard = destination === 'discard' ? c.discard.concat(pending.map(facedown)) : c.discard
  const before = nextScore(x, hand, discard)
  // A direct shuffle can clear HQ without exposing Archives. Keep that
  // protection unless it would break a winning line.
  if (destination === 'shuffleHQ' && c.points + before < c.goal) return false
  return before > 0 && nextScore(x, hand.filter(t => t !== f),
    destination === 'discard' ? discard.concat(facedown(f)) : discard) < before
}

// Keep a live recovery or advancement line until the rescue asset or
// Archives itself comes under attack. Do not count unknown draws.
export function neededInArchives(x: Context) {
  const c = x.v.corp
  if (!x.hard || !x.strategy.planFromDeck || !c.discard.some(isAgenda)) return false
  if (!x.roots.some(isAgenda) && c.hand.some(t => {
    const route = cardHints[t.id!]?.advancedInstall
    return route?.from === 'archives' && (spec(t).cost ?? 0) <= c.credits &&
      c.discard.some(f => isAgenda(f) && left(f) <= route.counters + (cardHints[f.id!]?.outsideHQBonus?.counters ?? 0))
  })) return true
  if (!c.discard.some(f => f.facedown && isAgenda(f)) ||
      ![...x.roots, ...c.hand].some(t => cardHints[t.id!]?.recycleAdvance)) return false
  return nextScore(x, c.hand, c.discard) > nextScore(x, c.hand, c.discard.filter(f => !isAgenda(f)))
}
