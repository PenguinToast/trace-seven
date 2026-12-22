// Both the offline recorder and compatibility test use the same observations.
// The reader imports no capture helpers and never serializes a new baseline.
import legacyOrder from './menuOrder.json' with { type: 'json' }
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { Match } from '../../engine.ts'
import { decks } from '../../catalog.ts'
import { checkPlayable, Interruption } from '../../engine/interruption.ts'
import { answerQuestion, checkInterruption, positionAt, settleActivity } from '../../engine/effects.ts'
import { playedMove } from '../../engine/playbackMove.ts'
import { semanticIds } from '../../engine/choices.ts'
import { selectionKey } from '../../engine/decisionIdentity.ts'
import { projectFacts } from '../../engine/observables.ts'
import { archiveStep, expandArchive, readStored, verifyPosition } from '../../server/boardStorage.ts'
import { restoreBoard } from '../../engine/restore/engineState.ts'
import { validateBoundary } from '../../engine/restore/obligations.ts'
import { PositionLinks } from '../../engine/restore/positionLinks.ts'
import { validateProgress } from '../../engine/restore/progressSchema.ts'
import { restoreOffer, restorePosition } from '../../server/recording.ts'

// Part of the frozen observation, independent of how rules execute.
function committedPsiBids({ active, choice, selection }) {
  if (choice.contest === 'psi' && choice.choose === 'bid' && selection.corp !== undefined)
    return { corp: selection.corp }
  const contest = active.findLast(a => a.owner.mechanic === 'psi')
  if (contest) return { corp: contest.state.corp, runner: contest.state.runner }
}

const identity = owner => owner.card ?? '@' + owner.mechanic
const digest = value => createHash('sha256').update(JSON.stringify(value, (key, item) =>
  item && typeof item === 'object' && !Array.isArray(item)
    ? Object.fromEntries(Object.keys(item).sort().map(k => [k, item[k]])) : item)).digest('base64url').slice(0, 22)

function match({ seed, lists, job, intel, spectators, cardPoolVersion }) {
  const seat = cards => ({ deck: { cards } })
  return { id: 'offline-check', branch: 0, seed, cardPoolVersion, seats: { corp: seat(lists.corp), runner: seat(lists.runner) },
    heist: job && { job }, setup: { heistIntel: intel }, room: spectators, spectators }
}

export function decision(item) {
  let base
  for (const [rev, bytes] of item.frames.entries()) {
    const stored = readStored(Buffer.from(bytes, 'base64'))
    base = expandArchive(stored, rev, base)
    // restorePosition checks the destination checksum when it reads base.boards.
    if (rev < item.frames.length - 1) verifyPosition(base, stored)
  }
  return restorePosition(base, match(item.match))
}

// When the exercised child settled synchronously, probe the installed rule
// immediately afterwards. Keep these separate from real decision saves.
function settlement(item) {
  const { owner, progress, image, facts } = item.settlement
  const links = new PositionLinks()
  links.index(progress)
  const g = facts && restoreBoard(image, projectFacts(facts), item.match, links)
  if (!facts) links.loadCards(image.pieces)
  const state = links.read(progress)
  // Two historical inline probes retained only the card and its cost.
  // Like loadResolution, supply the implicit game for the rule's ledger.
  // Only the recorded fields participate in the card-only observation.
  if (!facts) state.g = new Match('settlement', decks['starter-corp'], decks['starter-runner'])
  validateProgress(owner, state)
  return { g, owner, state }
}

// The reviewed positions kept every event in the caption window. A busy
// step can now expire earlier events while their captions are still there.
// Track just that missing prefix, separately for every cold fork and viewer.
const prefixes = new WeakMap()
const inWindow = v => {
  // The frozen window predates the extra caption for cards turned
  // faceup in Archives. Keep the events that caption displaced.
  const reveals = v.logMessages.filter(m => m.cause?.kind === 'rule' && m.cause.rule === 'breach-archives')
  const floor = v.logCount - v.log.length - reveals.length
  return e => e.at > floor || (e.at === floor && e.offset)
}
const pieceWithMarks = (p, marks) => [p.uid, p.id, p.rezzed, p.faceup, p.zone, p.host?.uid, p.counters, marks]
const piece = p => pieceWithMarks(p, p.marks)
// Old fixtures hash each menu in the order in which it was displayed.
// Recover those ranks from the private semantic set, independently of
// today's projection. Ice position disambiguates Escher and Seed swaps.
// New sets of offers have a canonical order without a compatibility entry.
function rankedMenu(g, d) {
  const ids = semanticIds(d).sort()
  const key = digest([selectionKey(positionAt(d).choice), ids, g.servers.map(s => s.ice.map(p => p.uid))])
  const order = legacyOrder[key]
  return order ? order.map(i => ids[i]) : ids
}

export function position(g, d = g.winner ? null : g.current, frame) {
  // Frozen outcomes recorded the penalty on the identity. Include the live
  // turn-scoped amount at its old location so a lost penalty still fails.
  const penalty = g.flags.handSizePenaltyUntilRunnerTurn
  const identity = p => p === g.runner && penalty
    ? pieceWithMarks(p.identity, { ...p.identity.marks, sifr: penalty })
    : piece(p.identity)
  const player = p => [p.credits, p.clicks, p.points, p.tags, p.core, p.badPub, identity(p),
    ...[p.hand, p.deck, p.scored, p.discard, p.other].map(zone => zone.map(piece))]
  // No UI text, shortcut, prompt wording, or button key in the comparison.
  const visible = p => [p.uid, p.id, p.hosted?.map(visible)]
  // The frozen sources include eligibility, balances and committed amounts.
  // Suggestions and their labels are derived when the decision is reopened.
  const account = ({ suggested, rewards, stealth, ...source }) => source
  const view = v => [v.side, ...[v.corp, v.runner].map(p =>
    [p.hand.map(visible), p.discard.map(visible), p.other.map(visible), p.deckOrder]),
    v.servers.map(s => [s.id, s.ice.map(visible), s.root.map(visible)]), v.rig.map(visible),
    v.psiBid?.corp, v.traceBid?.corp, v.funding?.sources.map(account), v.heist?.progress]
  const sides = ['corp', 'runner', 'omni', ...(g.spectators ? ['spectator'] : [])]
  const views = d && sides.map(side => frame ? frame[side] : g.project(side, false, false))
  const r = g.run
  return digest([g.active, g.turn, g.serial, g.winner, g.winCondition, d ? committedPsiBids(positionAt(d)) : undefined, g.randomIndex,
    player(g.corp), player(g.runner), g.rig.map(piece), g.servers.map(s => [s.id, s.ice.map(piece), s.root.map(piece)]),
    r && [r.server, r.ice?.uid, r.position, r.phase, r.credits, r.subs.map(s => [s.broken, s.fired])],
    (views ?? sides.map(side => g.transcript.project(side))).map((v, i) => {
      // These observations were caption-only in the frozen format.
      // Preserve every original event and the independent board comparison.
      const prefix = prefixes.get(g)?.[sides[i]] ?? []
      const events = prefix.concat(v.events ?? []).filter(inWindow(v))
        .map(e => e.kind === 'look' && e.revealed ? { kind: 'reveal', side: e.side } : e)
        .filter(e => e.kind !== 'effect' && e.kind !== 'look' && e.kind !== 'peek' && e.kind !== 'order' && e.kind !== 'turn')
      return events.length ? events.map(e =>
        [e.kind, e.side, e.id, e.uid, e.uids, e.amount, e.corp, e.runner]) : undefined
    }),
    d && [d.side, selectionKey(positionAt(d).choice), rankedMenu(g, d), ...views.map(view)]])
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

function idsFor(g) {
  const { choice, active } = g.decisionState()
  return [selectionKey(choice), ...active.map(a => identity(a.owner))]
}

export function coverage(item) {
  if (item.settlement) return ['settle:' + identity(item.settlement.owner)]
  return idsFor(decision(item))
}

export function complete(g) {
  return !!g.winner || (!g.run && !g.actionInProgress && g.current.phase === 'action' &&
    !g.decisionState().active.length && g.decisionState().choice.choose === 'action')
}

// Full-match inputs use the identity of the selected option. Wording and
// wire order can change without redirecting the answer to a different card.
export const inputId = (g, i) => digest(g.menu()[i])
function resolveInput(g, token) {
  const index = g.menu().findIndex(id => digest(id) === token)
  assert.ok(index >= 0, 'Missing historical action ' + token)
  return g.wireKey(index)
}

export function openBoundary(item) {
  const stored = readStored(Buffer.from(item.frames[0], 'base64'))
  const base = expandArchive(stored, 0)
  const game = restoreOffer(base, match(item.match), stored)
  return { base, game }
}

// Compare the entire caption window on both paths, even when the newest
// decision pushes earlier events beyond the bounded board transcript.
function rememberEvents(game, prior, frame) {
  const prefix = {}
  for (const [side, before] of prior) {
    const next = frame[side], events = before.events ?? []
    const added = next.eventCount - (before.eventCount ?? events.length)
    const expired = events.length + added - (next.events?.length ?? 0)
    assert.ok(added >= 0 && expired >= 0 && expired <= events.length, 'Invalid successor event window')
    prefix[side] = (prefixes.get(game)?.[side] ?? []).concat(events.slice(0, expired)).filter(inWindow(next))
  }
  prefixes.set(game, prefix)
  return prefix
}

export function applyUninterrupted(game, key) {
  const sides = ['corp', 'runner', 'omni', ...(game.spectators ? ['spectator'] : [])]
  const prior = sides.map(side => [side, game.transcript.project(side)])
  game.apply(game.actingSeat, key)
  rememberEvents(game, prior, Object.fromEntries(sides.map(side => [side, game.transcript.project(side)])))
}

// The old bytes are immutable. The successor is the only position written
// by this build. Require the next replica to load its actual parent delta.
function applyCold(item, previous, game, token) {
  const actor = game.actingSeat, key = resolveInput(game, token)
  const move = playedMove(game.project(actor), key, {}, actor, game.playbackMode(actor, key))
  const prior = Object.keys(previous.boards).map(side => [side, game.transcript.project(side)])
  game.apply(actor, key)
  const frame = game.frame(false), rev = previous.rev + 1
  const prefix = rememberEvents(game, prior, frame)
  const { bytes } = archiveStep({ frame, menu: game.winner ? undefined : game.menu(), build: 'successor' },
    move, rev, previous, game)
  const stored = readStored(bytes)
  const base = expandArchive(stored, rev, previous)
  // Both branches materialize base.boards, which verifies the archive checksum.
  if (game.winner) {
    assert.equal(base.state.engine, undefined)
    assert.equal(base.boards.corp.winner, game.winner)
    assert.equal(base.boards.runner.winner, game.winner)
    return { base, game, outcome: position(game) }
  }
  const restored = restoreOffer(base, match(item.match), stored)
  prefixes.set(restored, prefix)
  for (const [side, before] of prior) {
    const after = restored.transcript.project(side)
    assert.equal(after.eventCount, frame[side].eventCount, 'Lost event count on cold load')
    if (before.eventCount === undefined) {
      // Migration numbers the saved tail from 1. Its retained rows, including
      // any private sources, must survive repacking into the counted stream.
      const rows = after.events ?? [], start = after.eventCount - rows.length
      const retained = (before.events ?? []).slice(start)
      assert.deepEqual(rows.slice(0, retained.length), retained)
    }
  }
  const outcome = position(restored)
  assert.equal(outcome, position(game, game.current, frame), 'Successor changed on cold load')
  if (game.current.funding) assert.deepEqual(restored.current.funding, game.current.funding)
  return { base, game: restored, outcome }
}

function verifyMatch(item, ids) {
  const covered = new Set()
  assert.equal(item.frames.length, 1)
  const opening = openBoundary(item)
  assert.deepEqual(idsFor(opening.game), ids)
  const before = position(opening.game)
  const answers = item.paths.map((inputs, index) => {
    let { game, base } = index === 0 ? opening : openBoundary(item)
    assert.ok(inputs.length)
    const outcomes = []
    for (const input of inputs) {
      for (const id of idsFor(game)) covered.add(id)
      const child = applyCold(item, base, game, input)
      game = child.game
      base = child.base
      outcomes.push(child.outcome)
    }
    // Both historical memory payments for World Tree led straight to a
    // shuffle. Reopen the new private prompt and compare the same final board.
    if (ids[0] === '/free-memory' && ids.includes('world_tree') && inputs.length === 1) {
      assert.equal(idsFor(game)[0], 'world_tree/install-card')
      assert.deepEqual(game.project('runner').actions.map(a => a.mode), ['decline'])
      const shuffled = applyCold(item, base, game, inputId(game, 0))
      game = shuffled.game
      outcomes[outcomes.length - 1] = shuffled.outcome
    }
    assert.ok(complete(game), 'Unfinished match resolution')
    return outcomes
  })
  return { before, covered: [...covered].sort(), answers }
}

// For an open choice answer every small menu, or representative distinct
// decisions and both endpoints of a longer list of equivalent targets.
export function observe(item, ids) {
  if (item.settlement) {
    assert.deepEqual(coverage(item), ids)
    const { g, owner, state } = settlement(item)
    const rule = settleActivity({ owner, state })
    if (g) return { settled: consequence(g, () => rule.next()) }
    const result = rule.next()
    assert.ok(result.done)
    const { g: context, ...fields } = state
    const values = Object.values(fields).map(x => x?.uid ? piece(x) : x)
    return { settled: digest(values), ...(result.value !== undefined && { result: result.value }) }
  }
  if (item.line) return verifyLine(item, ids)
  if (item.paths) return verifyMatch(item, ids)
  const g = decision(item)
  assert.deepEqual(idsFor(g), ids)
  const ranks = rankedMenu(g, g.current)
  const menu = g.menu()
  const byId = new Map(menu.map((id, i) => [id, g.current.options[i]]))
  const options = ranks.map(id => byId.get(id))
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
    const game = i === 0 ? g : decision(item)
    answers[i] = consequence(game, () => answerQuestion(game.current, game.menu().indexOf(ranks[i])))
  }
  return { before, answers }
}

// No accepted inputs are used to reconstruct a board. Each fork begins
// from the exact immutable opening + parent delta prefix under test.
function verifyLine(item, ids) {
  const { line, frames, inputs } = item
  const before = [], answers = [], covered = new Set()
  assert.equal(frames.length, inputs.length)
  let base
  for (const [rev, bytes] of frames.entries()) {
    const stored = readStored(Buffer.from(bytes, 'base64'))
    base = expandArchive(stored, rev, base)
    const load = () => restoreOffer(base, match(item.match), stored)
    const g = load()
    // The sample IDs describe the final saved decision, before its answer.
    if (rev === frames.length - 1) assert.deepEqual(idsFor(g), ids)
    before.push(position(g))
    for (const id of idsFor(g)) covered.add(id)
    if ((line === 'psi' || line === 'trace') && g.project('runner').funding) {
      assert.equal(stored.playback.kind, 'bid')
      assert.equal(stored.playback.credits, 2)
      assert.ok(g.project('runner').funding)
      for (const side of ['corp', 'spectator']) {
        const view = g.project(side)
        assert.equal(view.funding, undefined)
        assert.ok(!view.events?.some(e => e.kind === line))
      }
      for (const runCredits of [0, 1]) {
        const index = g.project('runner').actions.findIndex(o => o.mode === runCredits)
        assert.ok(index >= 0)
        const { game: fork } = applyCold(item, base, load(), inputId(g, index))
        assert.deepEqual([fork.corp.credits, fork.runner.credits, fork.run.credits],
          [g.corp.credits, 3 + runCredits, 1 - runCredits])
        assert.equal(fork.decisionState().active.some(a => a.owner.mechanic === line), false)
        assert.equal(fork.project('runner').events.filter(e => e.kind === line).length, 1)
      }
    }
    if (line === 'tributary' && g.decisionState().active.some(a => a.owner.card === 'tributary')) {
      for (const draw of [true, false]) {
        const offer = applyCold(item, base, load(), inputId(g, g.current.options.findIndex(o => o.answer === draw)))
        assert.equal(offer.game.corp.deck.length, g.corp.deck.length - Number(draw))
        assert.equal(offer.game.corp.hand.length, g.corp.hand.length + Number(draw))
        const decline = offer.game.project('corp').actions.findIndex(a => a.mode === 'decline')
        const move = applyCold(item, offer.base, offer.game, inputId(offer.game, decline))
        const exit = move.game.project('runner').actions.findIndex(a => a.kind === 'jack-out')
        const { game: fork } = applyCold(item, move.base, move.game, inputId(move.game, exit))
        assert.ok(complete(fork))
        assert.equal(fork.installed('corp').length, 1)
        assert.equal(fork.corp.deck.length, g.corp.deck.length - Number(draw))
      }
    }
    if (line === 'tyr' && g.decisionState().active.some(a => a.owner.card === 'tyr')) {
      assert.equal(g.rig.length, 2)
      for (const [i, option] of g.project('corp').actions.entries()) {
        const reissued = load()
        const stale = reissued.wireKey(i)
        reissued.reissueMenu('new-presentation')
        assert.throws(() => reissued.apply('corp', stale), /stale/)
        const { game: fork } = applyCold(item, base, reissued, inputId(g, i))
        assert.equal(fork.corp.credits, g.corp.credits + 3)
        assert.deepEqual(fork.rig.map(p => p.uid), g.rig.filter(p => p.uid !== option.card).map(p => p.uid))
        assert.ok(complete(fork))
      }
    }
    if (line === 'smc' && g.decisionState().selection?.assigned?.length === 1) {
      for (const amount of [0, 1]) {
        const i = g.project('runner').actions.findIndex(o => o.mode === amount)
        const search = applyCold(item, base, load(), inputId(g, i))
        assert.equal(search.game.runner.credits, 2 + amount)
        assert.deepEqual(search.game.rig.map(p => p.counters.credit), [0, 1 - amount])
        assert.equal(search.game.runner.discard.filter(p => p.id === 'self_modifying_code').length, 1)
        for (const kind of ['select', 'decline']) {
          const child = restorePosition(search.base, match(item.match))
          const index = child.project('runner').actions.findIndex(a => a.kind === kind || a.mode === kind)
          const { game: fork } = applyCold(item, search.base, child, inputId(child, index))
          assert.ok(complete(fork))
          assert.equal(fork.rig.length, kind === 'select' ? 3 : 2)
          assert.equal(fork.runner.credits, 2 + amount - Number(kind === 'select'))
          assert.equal(fork.runner.discard.filter(p => p.id === 'self_modifying_code').length, 1)
        }
      }
    }
    const { game: child, outcome } = applyCold(item, base, g, inputs[rev])
    answers.push(outcome)
    if (rev === frames.length - 1) {
      assert.ok(complete(child), 'Unfinished ' + line)
      if (line === 'warehouse') assert.deepEqual([child.winner, child.winCondition], ['runner', 'bonusSecured'])
      if (line === 'installs') {
        assert.equal(child.installed('corp').length, 2)
        assert.equal(child.corp.discard.filter(p => p.id === 'hedge_fund').length, 1)
      }
    }
  }
  return { line, before: digest(before), covered: [...covered].sort(), answers }
}

// Report the strongest exercised boundary per registered choice, printed
// ability and shared mechanic. A synchronous probe cannot satisfy a prior
// match-level requirement. CI compares the complete map, including new IDs.
export function inventory(cases) {
  const categories = { decisions: {}, abilities: {}, mechanics: {} }
  for (const tier of ['settlement', 'isolated', 'match', 'history']) {
    for (const { ids, expected } of cases) {
      const level = expected.line ? 'history' : expected.covered ? 'match' :
        Object.hasOwn(expected, 'settled') ? 'settlement' : 'isolated'
      if (level !== tier) continue
      for (const id of expected.covered ?? ids) {
        const key = id.replace(/^settle:/, '')
        if (key.includes('/')) categories.decisions[key] = tier
        else if (key.startsWith('@')) categories.mechanics[key.slice(1)] = tier
        else categories.abilities[key] = tier
      }
    }
  }
  return Object.fromEntries(Object.entries(categories).map(([category, entries]) =>
    [category, Object.fromEntries(Object.keys(entries).sort().map(key => [key, entries[key]]))]))
}

// Do not treat a crash, an unsupported rule, or an unrelated decoder
// error as evidence of a rejected game invariant.
const invalid = { name: 'Error', message: /^(?:Invalid |Missing firing subroutine$)/ }

function rejectMulligan(g, active, index) {
  const graft = {
    active: active.slice(0, index + 1), choice: { choose: 'mulligan' },
    selection: { g, side: 'corp' },
  }
  const child = new Interruption(g, graft, index)
  assert.throws(() => checkInterruption(child, false), invalid,
    'Unexpected mulligan during ' + identity(child.parent.owner))
}

function inspect(g, playable, checked) {
  const position = g.decisionState()
  const { active } = position
  const validate = () => {
    validateBoundary(g, position)
    if (playable) checkPlayable(g)
  }
  // First establish that this exact, unmodified boundary really is valid.
  validate()
  for (const [index, parent] of active.entries()) {
    const id = identity(parent.owner)
    rejectMulligan(g, active, index)
    const context = active.map(a => identity(a.owner)).join(' > ') + ' > ' + selectionKey(position.choice)
    const reject = (change, replacement) => {
      // Both validators must see the same mutation. Restore before the next
      // trial or input so no corrupt data enters a subsequent position.
      position.active = active.toSpliced(index, 1, ...replacement)
      try {
        assert.throws(validate, invalid, change + ' ' + id + ' was accepted in ' + context)
      } finally {
        position.active = active
      }
    }
    // Distinct activity and progress records. Real game references (pieces,
    // run, attribution and matched reactions) must still point to this table.
    const copy = { owner: { ...parent.owner }, state: { ...parent.state },
      control: parent.control && { ...parent.control } }
    reject('Duplicate', [parent, copy])
    const edge = new Interruption(g, position, index)
    if (id === '@trigger' && edge.source && edge.selection.p === edge.source) {
      // Another card controlled by the same seat still cannot take credit.
      const other = g[edge.source.owner].identity
      if (other !== edge.source) {
        const source = { ...parent.control.source, card: other }
        reject('Wrong source', [{ ...copy, control: { ...copy.control, source } }])
      }
    }
    if (id === '@priority' && ['planned-break', 'break'].includes(parent.state.interrupt)) {
      const interrupt = parent.state.interrupt === 'break' ? 'planned-break' : 'break'
      reject('Changed break commitment', [{ ...copy, state: { ...copy.state, interrupt } }])
    }
    // A standalone rules probe has no enclosing turn. Only a playable
    // match can prove that its outermost owner is required as well.
    if (playable) reject('Missing', [])
    checked.add(id)
  }
}

// Keep negative trials separate from the continuity oracle. Test every
// occurrence, including ones only reached by a consequential fork. Inline
// settlements have no interrupted child, so only the impossible graft applies.
export function rejectInvalidChildren(samples) {
  const checked = new Set()
  for (const item of samples) {
    if (item.settlement) {
      const { g, owner, state } = settlement(item)
      rejectMulligan(g, [{ owner, state }], 0)
      checked.add(identity(owner))
    } else if (item.line) {
      let base
      for (const [rev, bytes] of item.frames.entries()) {
        const stored = readStored(Buffer.from(bytes, 'base64'))
        base = expandArchive(stored, rev, base)
        inspect(restorePosition(base, match(item.match)), true, checked)
      }
    } else if (item.paths) {
      const { game: opening } = openBoundary(item)
      inspect(opening, true, checked)
      // All forks share this opening. The final answer has no owner left to inspect.
      for (const [index, path] of item.paths.entries()) {
        if (path.length <= 1) continue
        const game = index === 0 ? opening : openBoundary(item).game
        for (const token of path.slice(0, -1)) {
          game.apply(game.actingSeat, resolveInput(game, token))
          inspect(game, true, checked)
        }
      }
    } else inspect(decision(item), false, checked)
  }
  return [...checked].sort()
}
