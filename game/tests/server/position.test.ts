import test from 'node:test'
import assert from 'node:assert/strict'
import { enrichReceipts } from '../../server/enrichReceipts.ts'
import { fixture, live, step } from '../rulings/corpRulingsHelpers.ts'
import { decks } from '../../catalog.ts'
import { playedMove } from '../../engine/playbackMove.ts'
import { findPuzzle } from '../../puzzles/index.ts'
import { puzzleDecks, puzzleSeed } from '../../puzzles/setup.ts'
import { archiveStep, expandArchive, readStored } from '../../server/boardStorage.ts'
import { withSavedPosition } from './savedPosition.ts'
import { deal, restoreGame, restorePosition } from '../../server/recording.ts'
import { privateBoard, type Match } from '../../server/model.ts'
import type { Action, MovePlan, ResourceChange } from '../../types.ts'
import { validateProgress, validateSelection } from '../../server/progressSchema.ts'
import { PositionLinks } from '../../server/positionLinks.ts'
import { currentAction, turnFlags } from '../../server/positionActions.ts'

const match: Match = {
  id: 'ownership', title: 'Ownership', seed: 'ownership', version: 'test', at: 0,
  head: 0, revision: 0, branch: 0, shares: [], votes: [], memory: {},
  seats: {
    corp: { owner: 'c', name: 'Corp', ready: true, deck: { ...decks['starter-corp'], cards: { konjin: 20 } } },
    runner: { owner: 'r', name: 'Runner', ready: true, deck: decks['starter-runner'] },
  },
}

test('a new board fact remains checksummed across cold reads and rewind without entering an older export', () => {
  const game = deal(match)
  const { bytes } = archiveStep({ frame: game.frame(), menu: game.menu() }, { kind: 'opening' }, 0, undefined, game)
  const opening = { rev: 0, parent: -1, side: game.actingSeat, frame: bytes }
  const future = withSavedPosition(opening, undefined, state => {
    state.facts.board.preview = { $v: [1, { hidden: 'corp only' }] }
  })
  const start = { ...opening, frame: future.bytes }
  const { base, game: resumed } = restoreGame(match, [start])
  for (const board of Object.values(base.boards)) assert.ok(!('preview' in board))
  assert.deepEqual(base.state.facts.board.preview, { $v: [1, { hidden: 'corp only' }] })
  const actor = resumed.actingSeat
  resumed.apply(actor, resumed.project(actor).actions.find(a => a.kind === 'keep')!.key)
  const next = archiveStep({ frame: resumed.frame(), menu: resumed.menu() }, { kind: 'private', actor }, 1, base, resumed)
  const path = [start, { rev: 1, parent: 0, side: actor, frame: next.bytes }]
  const head = restoreGame({ ...match, head: 1, revision: 1 }, path)
  assert.deepEqual(head.game.menu(), resumed.menu())
  assert.deepEqual(restorePosition(base, match).menu(), game.menu())

  const damaged = expandArchive(readStored(start.frame), 0)
  delete damaged.state.facts.board.preview
  assert.throws(() => damaged.boards, /incomplete/)
  const malformed = withSavedPosition(opening, undefined, state => {
    state.facts.board.preview = { $v: [16, 'invalid audience'] }
  })
  assert.throws(() => malformed.base.boards, /audience/)
})

test('resuming a pre-receipt credit preserves its original attribution until the next decision', () => {
  const game = deal(match)
  for (const kind of ['keep', 'keep', 'credit']) {
    const actor = game.actingSeat
    game.apply(actor, game.project(actor).actions.find(a => a.kind === kind)!.key)
  }
  const frame = game.frame()
  for (const board of [frame.corp, frame.runner, frame.omni!]) {
    delete board.receipts
    delete board.boardReceipts
    for (const entry of board.resources!) delete entry.owner
  }
  const { bytes } = archiveStep({ frame, menu: game.menu() }, { kind: 'opening' }, 0, undefined, game)
  const restored = restorePosition(expandArchive(readStored(bytes), 0), match)
  for (const side of ['corp', 'runner'] as const) {
    const view = restored.project(side)
    assert.equal(view.receipts, undefined)
    assert.deepEqual(view.resources, frame[side].resources)
  }
  restored.apply('corp', restored.project('corp').actions.find(a => a.kind === 'credit')!.key)
  const view = restored.project('corp')
  assert.equal(view.receipts, true)
  assert.equal(view.resources![0].owner, view.logCount)
})

test('migration links both campaign payouts only when every perspective matches', () => {
  const m = { ...match, seed: 'rules', room: 'table', spectators: false, seats: {
    ...match.seats, corp: { ...match.seats.corp, deck: decks['starter-corp'] },
  } }
  const game = fixture(true)
  live(game, 'nico_campaign').counters.credit = 3
  live(game, 'nico_campaign')
  step(game, 'keep')
  const parent = archiveStep({ frame: game.frame() }, { kind: 'opening' }, 0, undefined, game).base
  step(game, 'keep')
  const frame = game.frame()
  const seats = ['corp', 'runner', 'spectator', 'omni'] as const
  const expected = game.frame()
  for (const side of seats) {
    const view = frame[side]!
    delete view.receipts
    delete view.boardReceipts
    for (const change of view.resources!) delete change.owner
  }
  function backfill() {
    const { bytes } = archiveStep({ frame }, { kind: 'keep', actor: 'runner' }, 1, parent, game)
    const saved = readStored(bytes)
    return enrichReceipts(parent, expandArchive(saved, 1, parent), saved, m)
  }
  const recovered = backfill()
  assert.ok(typeof recovered !== 'string')
  for (const side of seats) {
    const owners: ResourceChange['owner'][] = recovered[side]!.resources!.map(change => change.owner)
    assert.deepEqual(owners, expected[side]!.resources!.map(change => change.owner))
    assert.equal(new Set(owners).size, 2)
  }
  frame.spectator!.corp.credits++
  assert.equal(backfill(), 'boardMismatch')
  assert.equal(frame.spectator!.receipts, undefined)
})

// Preserve the actual move descriptor and decision, then write the
// resulting board as a historical build without action links would.
function historicalMove(game: ReturnType<typeof deal>, key: string, plan: MovePlan, table = match) {
  const actor = game.actingSeat
  const before = privateBoard(game.project(actor, false, !!table.room), actor)
  const parent = archiveStep({ frame: game.frame() }, { kind: 'opening' }, 0, undefined, game).base
  const move = playedMove(before, key, plan, actor, game.playbackMode(actor, key))
  game.apply(actor, key, plan)
  const expected = game.frame(!!table.room)
  const frame = structuredClone(expected)
  for (const view of [frame.corp, frame.runner, frame.omni!]) {
    delete view.receipts
    delete view.boardReceipts
    for (const change of view.resources ?? []) delete change.owner
    for (const event of view.events ?? []) {
      if (event.kind === 'play') Reflect.deleteProperty(event, 'clickCost')
      if (event.kind === 'resolve') Reflect.deleteProperty(event, 'owner')
    }
  }
  function recover(playback = move) {
    const { bytes } = archiveStep({ frame }, playback, 1, parent, game)
    const saved = readStored(bytes)
    return enrichReceipts(parent, expandArchive(saved, 1, parent), saved, table)
  }
  return { expected, frame, move, recover }
}

test('historical numeric slots and absent Runner run lists keep exact amounts, sources and log identity', () => {
  const game = deal(match)
  for (const kind of ['keep', 'keep', 'play', 'credit', 'credit', 'end-turn']) step(game, kind)
  const { expected, frame, recover } = historicalMove(game, game.project('runner').actions.find(a => a.kind === 'credit')!.key, {})
  const last = frame.runner.logMessages!.at(-1)!
  const credits = last.message.args!.credits
  assert.ok(typeof credits === 'object')
  credits.args!.n = '1'
  delete frame.runner.centralRuns
  const original = structuredClone(frame)
  assert.deepEqual(recover(), expected)
  assert.deepEqual(frame, original)
  frame.runner.centralRuns = ['rd']
  assert.equal(recover(), 'boardMismatch')
  delete frame.runner.centralRuns
  last.side = 'corp'
  assert.equal(recover(), 'boardMismatch')
  last.side = 'runner'
  frame.corp.resources![0].sourceUid = 'another-card'
  assert.equal(recover(), 'boardMismatch')
  delete frame.corp.resources![0].sourceUid
  frame.corp.resources![0].amount++
  assert.equal(recover(), 'boardMismatch')
})

test('an explicit empty install and a replacement recover the actual ice and payment', () => {
  for (const replace of [false, true]) {
    const game = deal(match)
    for (const kind of ['keep', 'keep', 'play']) step(game, kind)
    const view = game.project('corp')
    const first = view.servers.find(s => s.id === 'hq')!.ice[0]
    const action = view.actions.find(a => a.serverInstall?.server === 'hq')!
    const { expected, recover } = historicalMove(game, action.key, { trashInstalled: replace ? [first.uid] : [] })
    assert.equal(expected.corp.servers.find(s => s.id === 'hq')!.ice.length, replace ? 1 : 2)
    assert.deepEqual(recover(), expected)
  }
})

test('discard recovery preserves private copy choices and refuses hidden or duplicate targets', () => {
  const game = deal(match)
  for (const kind of ['keep', 'keep', 'draw', 'credit', 'credit']) step(game, kind)
  const view = game.project('corp')
  const action = view.actions.find(a => a.discardCount === 2)!
  const discards = [view.corp.hand[2].uid, view.corp.hand[0].uid]
  const { expected, move, recover } = historicalMove(game, action.key, { discards })
  assert.ok(move.kind === 'discard')
  assert.deepEqual(recover(), expected)
  assert.ok(expected.runner.corp.discard.every(card => !card.id && !discards.includes(card.uid)))
  assert.equal(recover({ ...move, targets: [{ hidden: true }, move.targets[1]] }), 'noChoice')
  assert.equal(recover({ ...move, targets: [move.targets[0], move.targets[0]] }), 'invalidPlan')
})

test('a grouped Business As Usual selection restores both advances and the operation resolution', () => {
  const puzzle = findPuzzle('low-tide')!
  const { corp, runner } = puzzleDecks(puzzle)
  const table = { ...match, puzzle: puzzle.id, seed: puzzleSeed(puzzle),
    seats: { corp: { ...match.seats.corp, deck: corp }, runner: { ...match.seats.runner, deck: runner } } }
  const game = deal(table)
  game.apply('corp', game.project('corp').actions.find(a => a.id === 'business_as_usual')!.key)
  game.apply('corp', game.project('corp').actions.find(a => a.mode === 'advance')!.key)
  const pickKeys = game.project('corp').actions.filter(a => a.kind === 'select').map(a => a.key)
  assert.equal(pickKeys.length, 2)
  const { expected, recover } = historicalMove(game, pickKeys[0], { pickKeys }, table)
  assert.deepEqual(recover(), expected)
})

test('a restored encounter keeps its own declarations and distinguishes earlier installations of the same piece', () => {
  const game = deal(match)
  for (const kind of ['keep', 'keep', 'play', 'credit', 'credit', 'end-turn', 'run', 'rez']) {
    const side = game.actingSeat
    const action = game.project(side).actions.find(a => a.kind === kind && (!a.server || a.server === 'hq'))
    assert.ok(action, kind)
    game.apply(side, action.key)
  }
  const run = game.run!
  const ice = run.ice!
  // A lingering effect can retain a card as it was, including the previous
  // installation, even after that card has returned with the same handle.
  run.persistent = [{ ...ice, marks: {} }]
  // Turn declarations are encoded before the run's lingering snapshot.
  // Both declarations must still belong to the earlier installation.
  game.turnChoices = (['scoreLock', 'scoreRezLock'] as const).map(rule => ({
    choice: { rule, card: ice.uid, source: ice.uid, id: ice.id },
    through: game.serial, installation: run.persistent![0].marks,
  }))
  run.lastEncountered = ice.marks
  run.declarations = [{
    choice: { rule: 'noEnd', card: ice.uid, source: ice.uid, id: ice.id },
    installation: ice.marks, applies: { encounter: run.boosts },
  }]
  Object.assign(game, { transientCache: { menu: game.menu() } })
  const { bytes } = archiveStep({ frame: game.frame(false), menu: game.menu() }, { kind: 'opening' }, 0, undefined, game)
  const base = expandArchive(readStored(bytes), 0)
  const image = base.state.engine!
  assert.ok(!Object.hasOwn(image.root, 'transientCache'))
  const restored = restorePosition(base, match)
  const live = restored.run!, prior = live.persistent![0]
  assert.equal(live.ice, restored.servers.find(s => s.id === 'hq')!.ice[0])
  assert.equal(prior.uid, live.ice!.uid)
  assert.notEqual(prior, live.ice)
  assert.equal(prior.counters, live.ice!.counters)
  assert.notEqual(prior.marks, live.ice!.marks)
  for (const held of restored.turnChoices!) assert.equal(held.installation, prior.marks)
  assert.equal(live.lastEncountered, live.ice!.marks)
  const { installation, applies } = live.declarations![0]
  assert.equal(installation, live.ice!.marks)
  assert.ok(applies && 'encounter' in applies)
  assert.equal(applies.encounter, live.boosts)
  const fork = restorePosition(base, match)
  assert.notEqual(fork.run!.ice!.marks, live.ice!.marks)
  assert.deepEqual(fork.menu(), game.menu())
  image.root.run!.lastEncountered = { $installation: 'unknown' }
  assert.throws(() => restorePosition(base, match), /missing card/)
  delete image.root.run!.lastEncountered
  Reflect.deleteProperty(image.root, 'randomIndex')
  assert.throws(() => restorePosition(base, match), /randomIndex/)
})

test('Devil Charm and the encounter still refer to one installation after Arruaceiras Crew trashes the ice', () => {
  const table: Match = {
    ...match,
    seats: {
      corp: { ...match.seats.corp, deck: { ...decks['starter-corp'], cards: { ping: 20 } } },
      runner: { ...match.seats.runner, deck: {
        ...decks['starter-runner'], cards: { devil_charm: 10, arruaceiras_crew: 10 },
      } },
    },
  }
  const game = deal(table)
  for (const cmd of ['keep', 'keep', 'play', 'credit', 'credit', 'end-turn', 'play/devil_charm',
    'play/arruaceiras_crew', 'run', 'rez', 'choice', 'ability']) {
    const [kind, id] = cmd.split('/')
    const side = game.actingSeat
    const action = game.project(side).actions.find(a => a.kind === kind && (!id || a.id === id) &&
      (!a.server || a.server === 'hq') && (kind !== 'choice' || a.answer) && (kind !== 'ability' || a.abilityMode === 'trash'))
    assert.ok(action, cmd)
    game.apply(side, action.key)
  }
  const { bytes } = archiveStep({ frame: game.frame(), menu: game.menu() }, { kind: 'opening' }, 0, undefined, game)
  const restored = restorePosition(expandArchive(readStored(bytes), 0), table)
  const run = restored.run!
  assert.equal(run.ice!.zone, 'discard')
  assert.equal(run.lastEncountered, run.declarations![0].installation)
  assert.notEqual(run.lastEncountered, run.ice!.marks)
  assert.deepEqual(JSON.parse(JSON.stringify(restored.frame())), JSON.parse(JSON.stringify(game.frame())))
})

test('the contracts reject missing and inconsistent progress before a later parent ability can run', () => {
  const g = deal(match)
  const p = g.corp.hand[0]
  const owner = { card: 'humanoid_resources' }
  validateProgress(owner, { g, p, installations: 1 })
  assert.throws(() => validateProgress(owner, { g, p }), /progress/)
  assert.throws(() => validateProgress(owner, { g, p, installations: 3 }), /progress/)
  assert.throws(() => validateProgress({ card: 'mitosis' }, { g, p, targets: [] }), /progress/)
  assert.throws(() => validateProgress({ mechanic: 'draw' }, { g, drawing: 'individual', side: 'runner' }), /progress/)
  assert.throws(() => validateSelection({ card: 'mitosis', choose: 'install-card' }, { g, targets: [p.uid] }), /progress/)
  const bid = { choose: 'bid', contest: 'psi' } as const
  validateSelection(bid, { g, p, corp: 0 })
  assert.throws(() => validateSelection(bid, { g, p, corp: 3 }), /progress/)
  assert.throws(() => validateProgress({ mechanic: 'psi' },
    { g, p, corp: 1, runner: 3, payer: 'corp' }), /progress/)
})

test('distinct actions keep the original copy and mode even when the source returns to a private zone', () => {
  const card = deal(match).corp.hand[0]
  const original = card.uid
  const kind = 'ability:' + JSON.stringify([original, 0])
  const action = { kind, source: { card, slot: original }, target: card }
  const before = currentAction(new PositionLinks()).write(action)
  assert.deepEqual(before, { kind: 'ability', mode: 0, target: original, source: { slot: true } })
  card.uid = 'private'
  const writer = new PositionLinks(), saved = currentAction(writer).write(action)
  assert.deepEqual(saved, { kind: 'ability', mode: 0, target: 'private', source: { slot: original } })
  const reader = new PositionLinks()
  reader.loadCards(writer.saveCards())
  const restored = currentAction(reader).read(saved)
  assert.equal(restored.kind, kind)
  assert.equal(restored.source.card, restored.target)
  assert.equal(restored.source.slot, original)
  const history = turnFlags.write({ ['action:' + kind]: 2 })
  assert.deepEqual(history.abilitiesUsed, [{ copy: original, mode: 0, count: 2 }])
  assert.equal(turnFlags.read(history)['action:' + kind], 2)
  assert.throws(() => currentAction(reader).read({ kind: 'ability', mode: 0 }), /copy/)
  assert.throws(() => reader.read({ $piece: card.uid, amount: 9 }), /reference/)
  assert.throws(() => reader.read({ $map: [[1]] }), /map entry/)
})

test('A Teia and a trashed AMAZE Amusements retain one installation until the breach ends', () => {
  const table: Match = { ...match, seats: {
    ...match.seats,
    corp: { ...match.seats.corp, deck: { ...decks['starter-corp'], identity: 'a_teia_ip_recovery',
      cards: { bran_1_0: 10, amaze_amusements: 10 } } },
  } }
  const game = deal(table)
  function act(kind: string, matches: (a: Action) => boolean = () => true) {
    const side = game.actingSeat
    const action = game.project(side).actions.find(a => a.kind === kind && matches(a))
    assert.ok(action, kind)
    game.apply(side, action.key)
  }
  act('keep')
  act('keep')
  act('play', a => a.id === 'bran_1_0' && a.server === 'new')
  act('select', a => a.id === 'amaze_amusements')
  for (const kind of ['credit', 'credit', 'end-turn']) act(kind)
  act('run', a => a.server === 'remote1')
  act('rez', a => a.id === 'bran_1_0')
  act('continue')
  // Replace Brân with another copy. A Teia installs a second AMAZE in Server 2.
  act('select', a => a.id === 'bran_1_0')
  act('select', a => a.pickPurpose === 'replace')
  act('select', a => a.id === 'amaze_amusements')
  act('choice', a => a.mode === 'decline')
  act('jack-out')
  act('run', a => a.server === 'remote2')
  act('continue')
  const target = game.turnChoices![0].choice.card
  act('rez', a => a.card === target)
  act('continue')
  act('choice', a => a.card === target)
  act('choice', a => a.access === 'trash')

  const { bytes } = archiveStep({ frame: game.frame(), menu: game.menu() }, { kind: 'opening' }, 0, undefined, game)
  const restored = restorePosition(expandArchive(readStored(bytes), 0), table)
  for (const g of [game, restored]) {
    const snapshot = g.run!.persistent![0]
    assert.equal(snapshot.uid, target)
    assert.equal(g.turnChoices![0].installation, snapshot.marks)
    assert.notEqual(snapshot.marks, g.corp.discard.find(p => p.uid === target)!.marks)
  }
  assert.deepEqual(restored.frame(), game.frame())
  const leave = game.project('runner').actions.find(a => a.access === 'leave')!
  for (const g of [game, restored]) {
    g.apply('runner', leave.key)
    assert.equal(g.run, undefined)
    assert.equal(g.runner.credits, 2)
  }
  assert.deepEqual(restored.frame(), game.frame())
})
