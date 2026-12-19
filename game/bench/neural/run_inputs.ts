/** Replay E400 development tapes through the actual TS evaluation streams.
 * A tape is an offline assertion only. Each simulator sees its own game. */
import assert from 'node:assert/strict'
import { createHash, type Hash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import type { Deck } from '../../catalog.ts'
import { perturb } from './choice_equivalence.ts'
import { setup, play } from './sim.ts'

type Tape = {
  seed: string; corp: Deck; runner: Deck; choices: number[]; winner: string; steps: number
  events: [number, 'start' | 'success', string][]
}

function stream(tape: Tape, net: 'manual-compact-9-pass' | 'manual-compact-10-pass', strip = false) {
  const end = tape.seed.lastIndexOf('/'), index = Number(tape.seed.slice(end + 1))
  assert(end > 0 && Number.isSafeInteger(index) && index >= 0)
  const init = setup({ profiles: { net }, seed: tape.seed.slice(0, end), pool: 'dev', games: 1, parallel: 1,
    workers: 1, shard: 0, version: 2, headless: true, manual: true, maxSteps: 24000,
    decks: [tape.corp, tape.runner] })(index)
  const game = init.game
  if (strip) {
    const project = game.project.bind(game)
    game.project = (...args) => perturb(project(...args))
    const window = game.transcript.eventWindow.bind(game.transcript)
    game.transcript.eventWindow = side => {
      assert.equal(side, 'runner')
      const { eventCount, events } = window(side)
      return { eventCount, events: events.map(e => ({ ...e, at: 0, offset: undefined })) }
    }
  }
  let steps = 0
  const apply = game.apply.bind(game)
  game.apply = (...args) => { steps++; return apply(...args) }
  const moves = play(() => init, { index, corp: 'net', runner: 'net' }, 24000)
  let next = moves.next()
  return {
    game, steps: () => steps,
    row() {
      assert(!next.done && 'row' in next.value)
      assert.equal(next.value.side, game.actingSeat)
      return next.value.row
    },
    advance(choice: number) { next = moves.next(choice) },
    result() {
      assert(next.done)
      assert.equal(next.value.winner, tape.winner)
      assert.equal(next.value.steps, tape.steps)
      return next.value
    },
  }
}

function check(tape: Tape, hash: Hash) {
  const baseline = stream(tape, 'manual-compact-9-pass')
  const current = stream(tape, 'manual-compact-10-pass')
  const stripped = stream(tape, 'manual-compact-10-pass', true)
  const starts = new Map<string, number>(), successful = new Set<string>()
  let event = 0, turn = -1, changed = 0
  for (const choice of tape.choices) {
    const v = current.game.project(current.game.actingSeat)
    const at = tape.seed + ' step ' + current.steps()
    assert.equal(baseline.steps(), current.steps(), at)
    assert.equal(stripped.steps(), current.steps(), at)
    assert.equal(baseline.game.actingSeat, v.side, at)
    assert.equal(stripped.game.actingSeat, v.side, at)
    const old = Buffer.from(baseline.row()), actual = current.row()
    assert(actual.equals(stripped.row()), 'Presentation affected input at ' + at)
    // Bind the whole compact 10 observation, including row boundaries, to
    // the decision. A renderer change must leave this digest untouched.
    hash.update(JSON.stringify([tape.seed, current.steps(), v.side, choice, actual.length]) + '\n').update(actual)
    changed += +!old.equals(actual)
    if (turn !== v.turn) {
      turn = v.turn
      starts.clear()
      successful.clear()
    }
    while (event < tape.events.length && tape.events[event][0] <= current.steps()) {
      const [, kind, server] = tape.events[event++]
      if (kind === 'start') starts.set(server, (starts.get(server) ?? 0) + 1)
      else {
        assert.equal(kind, 'success')
        successful.add(server)
      }
    }
    // Construct the expected frame by changing precisely two words on
    // each Runner server row. Include previous actions and all padding.
    if (v.side === 'runner') for (let j = 0; j < old.readInt16LE(0); j++) {
      const offset = 2 * (52 + 32 * j)
      if (old.readInt16LE(offset + 2) !== 14) continue
      const server = v.servers[old.readInt16LE(offset + 4) - 1].id
      old.writeInt16LE(starts.get(server) ?? 0, offset + 32)
      old.writeInt16LE(+successful.has(server), offset + 34)
    }
    assert(old.equals(actual), 'Unexpected feature change at ' + at)
    for (const s of [baseline, current, stripped]) s.advance(choice)
  }
  assert.deepEqual(baseline.result(), current.result())
  assert.deepEqual(stripped.result(), current.result())
  return changed
}

if (import.meta.main) {
  const hash = createHash('sha256')
  const totals = { games: 0, steps: 0, decisions: 0, changed: 0 }
  const seen = new Set<string>()
  for (const path of process.argv.slice(2)) {
    for (const line of readFileSync(path, 'utf8').trim().split('\n')) {
      const tape: Tape = JSON.parse(line)
      assert(!seen.has(tape.seed), 'Repeated deal')
      seen.add(tape.seed)
      totals.changed += check(tape, hash)
      totals.games++
      totals.steps += tape.steps
      totals.decisions += tape.choices.length
    }
  }
  assert(totals.games > 0, 'Expected one or more E400 development tapes')
  console.log(JSON.stringify({ ...totals, inputSha256: hash.digest('hex') }))
}
