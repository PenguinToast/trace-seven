import { resolve } from 'node:path'
import { decide, type Difficulty, type Memory } from '../ai.ts'
import type { Deck } from '../catalog.ts'
import { Match } from '../engine.ts'
import { policyRoll } from '../policyRoll.ts'
import type { Side } from '../types.ts'
import type { SequenceEvidence } from './sequenceEvidence.ts'

export type Pilots = Record<Side, typeof decide>
export async function loadPilot(path?: string): Promise<typeof decide> {
  if (!path) return decide
  const module = await import(resolve(path))
  if (typeof module.decide !== 'function') throw Error('Not a pilot: ' + path)
  return module.decide
}

// Use the server's seat projection, registered counts and seeded variation.
// A paired game changes pilots without changing rules or initial shuffles.
export function skirmish(seed: string, decks: Record<Side, Deck>, pilots: Pilots, level: Difficulty,
    trace = false, evidence?: Pick<SequenceEvidence, 'observe'>) {
  const match = new Match(seed, decks.corp, decks.runner)
  const memory: Record<Side, Memory> = { corp: {}, runner: {} }
  const lineup = Object.entries(pilots).map(([seat, bot]) => seat + ' ' + (bot === decide ? 'current' : 'selected')).join(', ')
  let decisions = 0
  if (trace) console.log(seed, lineup)
  try {
    while (!match.winner) {
      if (++decisions > 4000) throw Error('Possible stall')
      const seat = match.actingSeat, view = match.project(seat)
      const opponent = level === 'hard' ? decks[seat === 'corp' ? 'runner' : 'corp'].cards : undefined
      const pick = pilots[seat](view, level, memory[seat], opponent, true, policyRoll(seed, view, match.decisionNumber))
      if (!Number.isFinite(pick.score)) throw Error('Nonfinite decision')
      if (trace) {
        console.log(view.turn, seat, view.phase, view[seat].credits, pick.action.label, pick.reason)
        if (pick.window || pick.coverage || pick.pressure || pick.contingent)
          console.log(JSON.stringify({ sequence: pick.sequence, window: pick.window, coverage: pick.coverage, pressure: pick.pressure, contingent: pick.contingent }))
      }
      match.apply(seat, pick.action.key)
      evidence?.observe(match, view, pick)
    }
  } catch (cause) {
    throw new Error(seed + ' (' + lineup + ') at decision ' + decisions, { cause })
  }
  return { winner: match.winner, condition: match.winCondition, turns: match.turn, decisions,
    corpPoints: match.corp.points, runnerPoints: match.runner.points,
    stack: match.runner.deck.length, tags: match.runner.tags }
}
