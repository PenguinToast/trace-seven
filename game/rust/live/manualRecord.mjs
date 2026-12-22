// Playback-only baseline for the manual controller. Keep the two JSON
// payloads seat-specific. Only the private archive gets merged visibility.
import { deepStrictEqual } from 'node:assert'
import { board, legal, piece } from '../../bench/rust/oracle.ts'
import { captureFacts, projectFacts } from '../../engine/observables.ts'
import { encodePosition } from '../../server/boardStorage.ts'
import { positionEncoder } from '../../server/positionJSON.ts'

function seatView(game, side) {
  if (game.winner) return { side, turn: game.turn, winner: game.winner, winCondition: game.winCondition }
  const v = game.project(side)
  const view = { ...board(v), side }
  if (side !== game.actingSeat) return view
  return {
    ...view, focus: v.focus && piece(v.focus), accessing: v.accessing, prompt: v.prompt,
    phase: v.phase, window: v.window ?? null, actions: legal(v),
  }
}

export function recorder() {
  const canonical = positionEncoder('live')
  let previous
  return (game, playback) => {
    const corp = seatView(game, 'corp'), runner = seatView(game, 'runner')
    // Materialize each outbound message once, without network or disk I/O.
    const corpBytes = Buffer.from(JSON.stringify(corp))
    const runnerBytes = Buffer.from(JSON.stringify(runner))
    if (!corpBytes.length || !runnerBytes.length) throw Error('Missing seat view')
    const state = { facts: captureFacts({ corp, runner }), playbackOnly: true }
    const rev = previous ? previous.rev + 1 : 0
    const header = { formatVersion: 3, build: 'manual', playback, reversible: false }
    if (previous) header.base = previous.rev
    const bytes = encodePosition(header, rev, state, previous, canonical)
    previous = { rev, state }
    return bytes.length
  }
}

// Preflight only. Validate the Rust merge independently of TS presentation
// fields by running the same two wire boards through the archive contract.
export function checkFacts([corp, runner], facts) {
  deepStrictEqual(facts, captureFacts({ corp, runner }), 'Manual archive facts differ')
  deepStrictEqual(projectFacts(facts, 'corp'), { corp }, 'Corp projection differs')
  deepStrictEqual(projectFacts(facts, 'runner'), { runner }, 'Runner projection differs')
}
