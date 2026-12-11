import { cards } from '../catalog.ts'
import { cardHints } from '../registry.ts'
import { isAgenda, remote, upkeepTag } from '../ai/shared.ts'
import type { Match } from '../engine.ts'
import type { Action, View } from '../types.ts'

// Count completed decisions outside the pilots. An HQ backlog or an open
// central on the last steal is a lead for replay review, not a cause.
export function corpReview() {
  let placed = 0, rezzed = 0, installed = 0, declined = 0, flooded = 0, waiting = 0
  let upkeepOffers = 0, upkeepAccepted = 0
  let tagsGiven = 0, iceTags = 0, basicClears = 0, assetIncome = 0, basicCredits = 0, drawsAccepted = 0
  const research: {
    turn: number; source?: string; hand: number; agendas: number; credits: number
    choice: string | number | boolean; purpose: string; options?: string[]
  }[] = []
  let scores = 0, fastScores = 0, peakProtected = 0, bankedCredits = 0
  let scoreTurn = -1, turnScores = 0, mostScoresInTurn = 0
  // Pair the first surviving final-tag hit with the next Corp action.
  // A tag taken and cleared during the intervening turn isn't a follow-up.
  let lastTagHit: {
    turn: number; id: string; grip: number; upkeep: boolean; draws: number; clears: number
    next?: { tags: number; grip: number; inHQ: boolean }
  } | undefined
  const offeredOperations = new Set<string>(), playedOperations = new Set<string>()
  // Read each resolved change once, including effects triggered by Runner
  // actions and the final move. Do not count hosted credits as payouts.
  function action(v: View, a: Action, g: Match) {
    for (const change of g.resources.project('corp') ?? []) {
      if (change.amount <= 0) continue
      const type = cards[change.sourceId ?? '']?.type
      if (change.kind === 'tags') {
        tagsGiven += change.amount
        if (type === 'ice') iceTags += change.amount
      }
      if (type === 'asset' && change.side === 'corp' && change.kind === 'credits')
        assetIncome += change.amount
    }
    const cost = a.pickPurpose === 'optional' && cardHints[v.focus?.id ?? '']?.optional
    if (cost && cost.kind === 'upkeep' && cost.cost === 'tag' && a.answer !== undefined) {
      upkeepOffers++
      if (a.answer) upkeepAccepted++
    }
    if (a.kind === 'remove-tag') basicClears++
    if (lastTagHit && v.side === 'runner' && v.turn === lastTagHit.turn) {
      if (a.kind === 'draw') lastTagHit.draws++
      if (a.kind === 'remove-tag') lastTagHit.clears++
    }
    if (v.side !== 'corp') return
    // Record only the Corp's menu. In particular, a blind draw doesn't
    // reveal the next card, even to the offline decision report.
    const purpose = a.pickPurpose
    if (purpose === 'draw' || (a.deckPosition && (purpose === 'order' || purpose === 'trash' || purpose === 'recover'))) {
      research.push({
        turn: v.turn, source: v.focus?.id, hand: v.corp.hand.length,
        agendas: v.corp.hand.filter(isAgenda).length, credits: v.corp.credits,
        choice: a.answer ?? a.mode ?? a.id!, purpose,
        options: a.deckPosition ? v.actions.flatMap(t => t.deckPosition && t.id ? [t.id] : []) : undefined,
      })
    }
    // Ordinary operation plays only. Count each title once per game,
    // even if the same card remains in HQ for several action menus.
    if (v.phase === 'action' && v.active === 'corp') {
      if (lastTagHit && !lastTagHit.next && v.turn > lastTagHit.turn) {
        lastTagHit.next = {
          tags: v.runner.tags ?? 0, grip: v.runner.hand.length,
          inHQ: v.corp.hand.some(t => t.id === lastTagHit?.id),
        }
      }
      if (!lastTagHit && v.runner.tags === 1 && a.kind === 'play' && a.id) {
        const hit = cardHints[a.id]?.tagDamage
        if (hit?.spendsTag && v.runner.hand.length >= hit.max)
          lastTagHit = { turn: v.turn, id: a.id, grip: v.runner.hand.length, upkeep: v.rig.some(upkeepTag), draws: 0, clears: 0 }
      }
      for (const t of v.actions)
        if (t.kind === 'play' && t.id && cards[t.id]?.type === 'operation') offeredOperations.add(t.id)
      if (a.kind === 'play' && a.id && cards[a.id]?.type === 'operation') playedOperations.add(a.id)
    }
    if (a.kind === 'credit') {
      basicCredits++
      if (v.corp.credits >= 10 && v.corp.hand.some(isAgenda)) bankedCredits++
    }
    if (a.kind === 'score') {
      scores++
      turnScores = scoreTurn === v.turn ? turnScores + 1 : 1
      scoreTurn = v.turn
      mostScoresInTurn = Math.max(mostScoresInTurn, turnScores)
      if (v.servers.some(s => s.root.some(f => f.uid === a.card && f.installedThisTurn))) fastScores++
    }
    if (a.answer && a.pickPurpose === 'draw') drawsAccepted++
    const type = a.id && cards[a.id]?.type
    if (a.kind === 'play' && a.server) {
      if (type === 'ice') placed++
      if (type === 'agenda') installed++
    }
    if (a.kind === 'rez' && type === 'ice') rezzed++
    if (v.phase === 'approach-ice' && a.kind === 'continue' &&
        v.actions.some(t => t.kind === 'rez' && t.card === v.run?.ice)) declined++
  }
  function endTurn(g: Match) {
    const occupied = g.servers.filter(s => s.id.startsWith('remote') && s.root.length && s.ice.length)
    peakProtected = Math.max(peakProtected, occupied.length)
    const n = g.corp.hand.filter(f => f.card.type === 'agenda').length
    if (n >= 2 && 2 * n >= g.corp.hand.length) flooded++
    if (n && !g.servers.some(s => s.root.some(f => f.card.type === 'agenda'))) waiting++
  }
  function finish(g: Match) {
    const v = g.project('corp')
    const source = v.agendaWin?.from
    const site = v.servers.find(s => s.id === source)
    return {
      placed, rezzed, installed, declined, flooded, waiting,
      tagsGiven, iceTags, upkeepOffers, upkeepAccepted, basicClears, assetIncome, basicCredits, drawsAccepted,
      scores, fastScores, mostScoresInTurn, peakProtected, bankedCredits,
      offeredOperations: [...offeredOperations], playedOperations: [...playedOperations],
      flatline: v.flatline, lastTagHit, research: research.length ? research : undefined,
      condition: v.winCondition, source: source?.startsWith('remote') ? 'remote' : source,
      layers: site?.ice.length, active: site?.ice.filter(t => t.rezzed).length,
      corpPoints: v.corp.points, runnerPoints: v.runner.points, credits: v.corp.credits,
      agendas: v.corp.hand.filter(isAgenda).length, deployed: v.servers.some(s => remote(s) && s.root.some(isAgenda)),
    }
  }
  return { action, endTurn, finish }
}
