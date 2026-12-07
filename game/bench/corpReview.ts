import { cards } from '../catalog.ts'
import { isAgenda, remote } from '../ai/shared.ts'
import type { Match } from '../engine.ts'
import type { Action, View } from '../types.ts'

// Count completed decisions outside the pilots. An HQ backlog or an open
// central on the last steal is a lead for replay review, not a cause.
export function corpReview() {
  let placed = 0, rezzed = 0, installed = 0, declined = 0, flooded = 0, waiting = 0
  let tagsGiven = 0, iceTags = 0, basicClears = 0, assetIncome = 0, basicCredits = 0, drawsAccepted = 0
  let scores = 0, fastScores = 0, peakProtected = 0, bankedCredits = 0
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
    if (a.kind === 'remove-tag') basicClears++
    if (v.side !== 'corp') return
    // Ordinary operation plays only. Count each title once per game,
    // even if the same card remains in HQ for several action menus.
    if (v.phase === 'action' && v.active === 'corp') {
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
      tagsGiven, iceTags, basicClears, assetIncome, basicCredits, drawsAccepted,
      scores, fastScores, peakProtected, bankedCredits,
      offeredOperations: [...offeredOperations], playedOperations: [...playedOperations],
      flatline: v.flatline,
      condition: v.winCondition, source: source?.startsWith('remote') ? 'remote' : source,
      layers: site?.ice.length, active: site?.ice.filter(t => t.rezzed).length,
      corpPoints: v.corp.points, runnerPoints: v.runner.points, credits: v.corp.credits,
      agendas: v.corp.hand.filter(isAgenda).length, deployed: v.servers.some(s => remote(s) && s.root.some(isAgenda)),
    }
  }
  return { action, endTurn, finish }
}
