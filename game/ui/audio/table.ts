import { eventRewind } from '../../engine/eventWindow.ts'
import { rival } from '../../protocol.ts'
import type { BoardEvent, Cascade, Face, View } from '../../types.ts'
import type { Cue } from './effects.ts'

type Beat = { cue: Cue; count?: number; delay?: number }

// Only receipts visible to this seat. A focus change can be a private
// choice or a priority pass. It doesn't mean a card was accessed.
function eventBeat(e: BoardEvent): Beat | undefined {
  switch (e.kind) {
    case 'run':
      if (e.start) return { cue: 'run' }
      if (e.access) return { cue: 'access' }
      if (e.break?.indices.length) return { cue: 'break', count: e.break.indices.length }
      if (e.outcome) return { cue: e.outcome.kind === 'ice' ? 'stop' : e.outcome.kind }
      return
    case 'successfulRun': return { cue: 'success' }
    case 'draw': return { cue: 'draw', count: e.count }
    case 'recover': return { cue: 'draw' }
    case 'transfer': return e.destination === 'discard' ? undefined : { cue: 'return' }
    case 'trash': return { cue: e.removed ? 'remove' : 'trash' }
    case 'sabotage': return { cue: 'trash' }
    case 'resolve': return e.destination === 'removed' ? { cue: 'remove' } : undefined
    case 'forfeit': return { cue: 'remove' }
    case 'addToScore': return { cue: e.points < 0 ? 'counter' : 'score' }
    case 'mulligan': return { cue: 'shuffle' }
    case 'reveal': return { cue: 'access' }
    case 'look': return e.revealed ? { cue: 'access' } : undefined
    case 'psi': return { cue: e.corp === e.runner ? 'traceEvade' : 'traceHit' }
    case 'trace': return { cue: e.success ? 'traceHit' : 'traceEvade' }
    case 'aside': case 'peek': case 'order': case 'turn': case 'effect': return
    default: return { cue: e.kind }
  }
}

function cardsOnTable(v: View) {
  const cards = [v.corp.identity, v.runner.identity, ...v.corp.scored, ...v.runner.scored, ...v.rig]
  for (const server of v.servers) cards.push(...server.ice, ...server.root)
  for (const card of cards) if (card.hosted) cards.push(...card.hosted)
  return cards
}

function cardDeltas(before: View, after: View) {
  const old = new Map<string, Face>()
  for (const f of cardsOnTable(before)) old.set(f.uid, f)
  let rez = false, derez = false, counter = false, advance = 0, held = 0
  for (const f of cardsOnTable(after)) {
    const p = old.get(f.uid)
    if (f.rezzed && !p?.rezzed) rez = true
    if (p?.rezzed && !f.rezzed && (f.facedown || !f.id)) derez = true
    // Don't sound the setup or teardown of a card's starting counters.
    if (!p || (!p.counters && !f.counters)) continue
    for (const kind of Object.keys({ ...p.counters, ...f.counters })) {
      const delta = (f.counters?.[kind] ?? 0) - (p.counters?.[kind] ?? 0)
      if (kind === 'credit') held += delta
      else if (kind === 'advancement' && delta > 0) advance += delta
      else if (delta) counter = true
    }
  }
  return { rez, derez, advance, counter, held }
}

// A subroutine can pause halfway through resolution. Count its onset
// just once, even if the pause adds a row or changes a row's index.
const fired = (c?: Cascade) => c?.rows.filter(r => r.status === 'resolving' || r.status === 'fired').length ?? 0

// In a dense frame, keep the result and its most salient cause.
function priority(cue: Cue) {
  switch (cue) {
    case 'win': case 'loss': return 4
    case 'damage': case 'steal': case 'score': return 3
    case 'success': case 'jack': case 'stop': case 'tag': case 'clear':
    case 'rez': case 'derez': case 'break': case 'advance': case 'turn': return 2
    case 'play': case 'discard': case 'shuffle': return 0
    default: return 1
  }
}

export function tableSounds(before: View, after: View, events: readonly BoardEvent[]): Beat[] {
  if (before.winner || before.side !== after.side || eventRewind(before, after)) return []
  const beats = new Map<Cue, Beat>()
  function add(cue: Cue, count?: number) {
    const prior = beats.get(cue)
    if (!prior) beats.set(cue, count ? { cue, count } : { cue })
    else if (count) prior.count = (prior.count ?? 0) + count
  }
  const turn = before.active !== after.active || before.turn !== after.turn
  if (turn && events.some(e => e.kind === 'discard' && e.side === before.active)) add('discard')
  if (turn) add('turn')
  if (after.servers.some(s => s.marked && (turn || !before.servers.find(p => p.id === s.id)?.marked))) add('mark')
  const { rez, derez, advance, counter, held } = cardDeltas(before, after)
  if (rez) {
    if (events.some(e => e.kind === 'install')) add('install')
    add('rez')
  }
  if (after.cascades?.some(c => fired(c) > fired(before.cascades?.find(p => p.seq === c.seq)))) add('fire')
  for (const e of events) {
    const beat = eventBeat(e)
    if (beat) add(beat.cue, beat.count)
  }
  if (derez) add('derez')
  if (advance) add('advance', advance)
  const tags = (after.runner.tags ?? 0) - (before.runner.tags ?? 0)
  if (tags) add(tags > 0 ? 'tag' : 'clear')
  if (after.corp.points > before.corp.points) add('score')
  if (after.runner.points > before.runner.points) add('steal')

  // An install, advance or break already has a sound. Keep its payment
  // quiet. For transfers from a card to the pool, emphasize the payout.
  const me = after.side, them = rival(me)
  const credits = after[me].credits - before[me].credits || after[them].credits - before[them].credits
  if (!beats.size) {
    const run = before.run && after.run ? (after.run.credits ?? 0) - (before.run.credits ?? 0) : 0
    const money = credits || held || run
    if (counter || before.corp.badPub !== after.corp.badPub) add('counter')
    else if (money) add(money > 0 ? 'credit' : 'spend')
    else if (events.some(e => e.kind === 'resolve')) add('discard')
  } else if (beats.size === 1 && beats.has('play') && credits > 0) add('credit')
  if (after.winner && after.winner !== 'draw') add(after.winner === after.side ? 'win' : 'loss')

  // Preserve event order. For equal priorities, favor the latest events
  // (the ones still visible). Never queue a backlog behind the board.
  const sequence = [...beats.values()]
  const best = [...sequence].sort((a, b) => priority(a.cue) - priority(b.cue)).slice(-2)
  const audible = sequence.filter(beat => best.includes(beat))
  if (audible.length === 2) audible[1].delay = after.winner ? 0.46 : 0.14
  return audible
}
