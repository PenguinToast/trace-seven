// Both the offline recorder and compatibility test use the same observations.
// The reader imports no capture helpers and never serializes a new baseline.
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { answerQuestion, positionAt, settleActivity } from '../../engine/effects.ts'
import { semanticIds } from '../../engine/choices.ts'
import { selectionKey } from '../../engine/decisionIdentity.ts'
import { projectFacts } from '../../engine/observables.ts'
import { expandArchive, readStored, verifyPosition } from '../../server/boardStorage.ts'
import { restoreBoard } from '../../server/engineState.ts'
import { PositionLinks } from '../../server/positionLinks.ts'
import { validateProgress } from '../../server/progressSchema.ts'
import { restorePosition } from '../../server/recording.ts'

const identity = owner => owner.card ?? '@' + owner.mechanic
const digest = value => createHash('sha256').update(JSON.stringify(value, (key, item) =>
  item && typeof item === 'object' && !Array.isArray(item)
    ? Object.fromEntries(Object.keys(item).sort().map(k => [k, item[k]])) : item)).digest('base64url').slice(0, 22)

function match({ seed, lists, job, intel, spectators }) {
  const seat = cards => ({ deck: { cards } })
  return { seed, seats: { corp: seat(lists.corp), runner: seat(lists.runner) },
    heist: job && { job }, setup: { heistIntel: intel }, room: spectators, spectators }
}

function decision(item) {
  let base
  for (const [rev, bytes] of item.frames.entries()) {
    const stored = readStored(Buffer.from(bytes, 'base64'))
    base = expandArchive(stored, rev, base)
    verifyPosition(base, stored)
  }
  return restorePosition(base, match(item.match))
}

// When the exercised child settled synchronously, probe the installed rule
// immediately afterwards. Keep these separate from real decision saves.
function settlement(item) {
  const { owner, progress, image, facts } = item.settlement
  const links = new PositionLinks()
  links.index(progress)
  const g = facts && restoreBoard(image, projectFacts(facts), match(item.match), links)
  if (!facts) links.loadCards(image.pieces)
  const state = links.read(progress)
  validateProgress(owner, state)
  return { g, owner, state }
}

const piece = p => [p.uid, p.id, p.rezzed, p.faceup, p.zone, p.host?.uid, p.counters, p.marks]
export function position(g, d = g.winner ? null : g.current) {
  const player = p => [p.credits, p.clicks, p.points, p.tags, p.core, p.badPub, piece(p.identity),
    ...[p.hand, p.deck, p.scored, p.discard, p.other].map(zone => zone.map(piece))]
  // No UI text, shortcut, prompt wording, or button key in the comparison.
  const visible = p => [p.uid, p.id, p.hosted?.map(visible)]
  const view = v => [v.side, ...[v.corp, v.runner].map(p =>
    [p.hand.map(visible), p.discard.map(visible), p.other.map(visible), p.deckOrder]),
    v.servers.map(s => [s.id, s.ice.map(visible), s.root.map(visible)]), v.rig.map(visible),
    v.psiBid?.corp, v.traceBid?.corp, v.heist?.progress]
  const sides = ['corp', 'runner', 'omni', ...(g.spectators ? ['spectator'] : [])]
  const r = g.run
  return digest([g.active, g.turn, g.serial, g.winner, g.winCondition, g.sealedBids, g.randomIndex,
    player(g.corp), player(g.runner), g.rig.map(piece), g.servers.map(s => [s.id, s.ice.map(piece), s.root.map(piece)]),
    r && [r.server, r.ice?.uid, r.position, r.phase, r.credits, r.subs.map(s => [s.broken, s.fired])],
    sides.map(side => g.transcript.project(side).events?.map(e =>
      [e.kind, e.side, e.id, e.uid, e.uids, e.amount, e.corp, e.runner])),
    d && [d.side, selectionKey(positionAt(d).choice), semanticIds(d),
      ...sides.map(side => view(g.project(side, false, false)))]])
}

function consequence(g, answer) {
  let result
  try {
    result = answer()
  } catch (error) {
    if (!g.winner || typeof error !== 'symbol') throw error
  }
  const next = result && !result.done ? result.value : undefined
  if (next) g.current = next
  const outcome = position(g, next ?? null)
  if (!result?.done || result.value === undefined) return outcome
  return { outcome, result: result.value }
}

export function coverage(item) {
  if (item.settlement) return ['settle:' + identity(item.settlement.owner)]
  const { choice, active } = decision(item).decisionState()
  return [selectionKey(choice), ...active.map(a => identity(a.owner))]
}

// For an open choice answer every small menu, or representative distinct
// decisions and both endpoints of a longer list of equivalent targets.
export function observe(item) {
  if (item.settlement) {
    const { g, owner, state } = settlement(item)
    const rule = settleActivity({ owner, state })
    if (g) return { settled: consequence(g, () => rule.next()) }
    const result = rule.next()
    assert.ok(result.done)
    const values = Object.values(state).map(x => x?.uid ? piece(x) : x)
    return { settled: digest(values), ...(result.value !== undefined && { result: result.value }) }
  }
  if (item.line) return verifyLine(item)
  const g = decision(item)
  const options = g.current.options
  if (!options.length) throw Error('No legal answers')
  const indices = new Set([0, options.length - 1])
  const kinds = new Set()
  for (const [i, o] of options.entries()) {
    const id = JSON.stringify([o.kind, o.mode, o.dynamic])
    if (options.length <= 5 || !kinds.has(id) && indices.size < 6) indices.add(i)
    kinds.add(id)
  }
  const before = position(g, g.current), answers = {}
  for (const i of [...indices].sort((a, b) => a - b)) {
    const game = decision(item)
    answers[i] = consequence(game, () => answerQuestion(game.current, i))
  }
  return { before, answers }
}

// No accepted inputs are used to reconstruct a board. Each fork begins
// from the exact immutable opening + parent delta prefix under test.
function verifyLine(item) {
  const { line, frames, inputs } = item
  const before = [], answers = []
  assert.equal(frames.length, inputs.length)
  let base
  for (const [rev, bytes] of frames.entries()) {
    const stored = readStored(Buffer.from(bytes, 'base64'))
    base = expandArchive(stored, rev, base)
    verifyPosition(base, stored)
    const load = () => restorePosition(base, match(item.match))
    const g = load()
    before.push(position(g))
    if (rev === frames.length - 1 && (line === 'psi' || line === 'trace')) {
      assert.equal(stored.playback.kind, 'bid')
      assert.equal(stored.playback.credits, 2)
      assert.ok(g.project('runner').funding)
      for (const side of ['corp', 'spectator']) {
        const view = g.project(side)
        assert.equal(view.funding, undefined)
        assert.ok(!view.events?.some(e => e.kind === line))
      }
      for (const runCredits of [0, 1]) {
        const fork = load()
        const option = fork.project('runner').actions.find(o => o.mode === runCredits)
        assert.ok(option)
        fork.apply('runner', option.key)
        assert.deepEqual([fork.corp.credits, fork.runner.credits, fork.run.credits],
          [g.corp.credits, 3 + runCredits, 1 - runCredits])
        assert.equal(fork.sealedBids, undefined)
        assert.equal(fork.project('runner').events.filter(e => e.kind === line).length, 1)
      }
    }
    g.apply(g.actingSeat, g.wireKey(inputs[rev]))
    answers.push(position(g))
    if (rev === frames.length - 1) {
      if (line === 'warehouse') assert.deepEqual([g.winner, g.winCondition], ['runner', 'bonusSecured'])
      if (line === 'installs') {
        assert.equal(g.installed('corp').length, 2)
        assert.equal(g.corp.discard.filter(p => p.id === 'hedge_fund').length, 1)
      }
    }
  }
  return { line, before: digest(before), answers }
}
