import test from 'node:test'
import assert from 'node:assert/strict'
import { decks } from '../../catalog.ts'
import { currentTimingVersion } from '../../engine/timing.ts'
import { findPuzzle } from '../../puzzles/index.ts'
import type { Puzzle } from '../../puzzles/types.ts'
import { puzzleDecks } from '../../puzzles/setup.ts'
import { step } from '../rulings/corpRulingsHelpers.ts'
import { archiveStep, expandArchive, readStored } from '../../server/boardStorage.ts'
import { positionEncoder } from '../../server/positionJSON.ts'
import { stableJSON } from '../../stableJSON.ts'
import { withSavedPosition } from './savedPosition.ts'
import { deal, restoreGame, restoreOffer, restorePosition } from '../../server/recording.ts'
import type { Match } from '../../server/model.ts'
import type { Action } from '../../types.ts'
import { validateProgress, validateSelection } from '../../engine/restore/progressSchema.ts'
import { PositionLinks } from '../../engine/restore/positionLinks.ts'
import { currentAction, turnFlags } from '../../engine/restore/positionActions.ts'

const match: Match = {
  id: 'ownership', title: 'Ownership', seed: 'ownership', version: 'test', at: 0,
  head: 0, revision: 0, branch: 0, shares: [], votes: [], memory: {},
  seats: {
    corp: { owner: 'c', name: 'Corp', ready: true, deck: { ...decks['starter-corp'], cards: { konjin: 20 } } },
    runner: { owner: 'r', name: 'Runner', ready: true, deck: decks['starter-runner'] },
  },
}

function midway(pool: number, split = false) {
  const base = findPuzzle('pressure-test')!
  const puzzle: Puzzle & { replay: true } = {
    ...base, clicks: 4, rig: [
      { id: 'revolver', counters: { power: 3 } },
      ...(split ? [{ id: 'ghost_runner', counters: { credit: 1 } }] : []),
    ],
    runner: { ...base.runner, credits: 2 },
    servers: [{ id: 'hq', ice: ['rototurret'], root: [{ id: 'midway_station_grid', rezzed: true }] }],
    replay: true as const, solutionPool: pool, solutionVersion: 10,
  }
  const decks = puzzleDecks(puzzle)
  const m = { ...match, cardPoolVersion: pool, puzzle: puzzle.id, seats: {
    corp: { ...match.seats.corp, deck: decks.corp },
    runner: { ...match.seats.runner, deck: decks.runner },
  } }
  const game = deal(m, puzzle)
  if (split) game.apply('runner', 'stop/payment/always')
  const run = game.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!
  game.apply('runner', run.key)
  const quote = (g: typeof game) => g.project('runner').actions.find(a => a.dynamic === 'auto-pump-and-break')!
  const archive = () => {
    const { bytes } = archiveStep({ frame: game.frame(), menu: game.menu() }, { kind: 'opening' }, 0, undefined, game)
    return { rev: 0, parent: -1, side: game.actingSeat, frame: bytes }
  }
  return { m, game, quote, archive }
}

test('an interrupted break finishes both original payments before a live rules upgrade', () => {
  const { game, m, quote, archive } = midway(9, true)
  const fund = (g: typeof game, mode: number) => {
    assert.equal(g.decisionState().choice.choose, 'funding-source')
    g.apply('runner', g.project('runner').actions.find(a => a.mode === mode)!.key)
  }
  game.apply('runner', quote(game).key)
  fund(game, 0)
  const { game: resumed } = restoreGame(m, [archive()])
  assert.equal(resumed.timingVersion, 10)
  assert.deepEqual(resumed.menu(), game.menu())
  assert.equal(resumed.runner.credits, 1)
  fund(resumed, 1)
  assert.equal(resumed.runner.credits, 1)
  assert.equal(resumed.rig[0].counters.power, 1)
  assert.ok(resumed.runner.discard.some(p => p.id === 'ghost_runner'))
  assert.ok(resumed.run!.subs.every(s => s.broken))
  step(resumed, 'continue')
  assert.equal(resumed.timingVersion, currentTimingVersion)
  assert.equal(resumed.cardPoolVersion, 9)
})

test('resume and rewind refresh an unpaid break quote without changing the recorded board or naming pool', () => {
  const { game, m, quote, archive } = midway(8)
  const old = quote(game)
  assert.equal(old.creditCost, 0)
  const start = archive()
  let previous: string | undefined
  for (const branch of [0, 1]) {
    const { game: live, base } = restoreGame({ ...m, branch }, [start])
    const action = quote(live)
    assert.equal(live.cardPoolVersion, 8)
    assert.equal(live.timingVersion, currentTimingVersion)
    assert.equal(action.creditCost, 2)
    assert.throws(() => live.apply('runner', old.key))
    if (previous) assert.throws(() => live.apply('runner', previous!))
    previous = action.key
    live.apply('runner', action.key)
    assert.equal(live.runner.credits, 0)
    assert.equal(live.rig[0].counters.power, 1)
    const recorded = restorePosition(base, m)
    assert.equal(recorded.timingVersion, 10)
    assert.equal(quote(recorded).creditCost, 0)
    assert.equal(recorded.runner.credits, 2)
  }
})

test('archive checksums and picker sizes match the writer when deltas share multilingual facts', () => {
  const encode = positionEncoder()
  const keys = JSON.parse('{"__proto__":1,"10":2,"2":3,"01":4,"4294967294":5,"4294967295":6,"":7}')
  const shared = { ['\uE000']: '雪😀', ['𐀀']: '\ud800', escape: '\t"\\\u0001', numbers: [0, -0, 1e21, 1e-7, null] }
  // Adjacent positions can have the same first field and field count,
  // different optional fields, and a common subtree that outlives a resize.
  for (const record of [
    { rev: 0, state: shared, keys }, { rev: 1, state: shared, caption: undefined },
    { rev: 2, state: shared, caption: 'é'.repeat(150_000) }, { rev: 3, keys, state: shared },
  ]) {
    const expected = stableJSON(record)
    const { bytes, chars } = encode(record)
    assert.ok(Buffer.from(expected).equals(bytes))
    assert.equal(chars, expected.length)
  }
})

test('live checksums include changed visibility and contents of a reused object', () => {
  const encode = positionEncoder('live')
  const card = { id: { $v: [5, 'project_atlas'] } }
  const record = { rev: 0, state: { hand: [card] } }
  encode(record)
  record.rev++
  card.id.$v[0] = 7
  assert.ok(Buffer.from(stableJSON(record)).equals(encode(record).bytes))
  record.rev++
  card.id.$v[0] = 5
  card.id.$v[1] = 'hedge_fund'
  assert.ok(Buffer.from(stableJSON(record)).equals(encode(record).bytes))
})

test('a resumed match adopts current timing between actions and leaves the rewind target intact', () => {
  const game = deal(match)
  game.timingVersion = 0
  step(game, 'keep')
  step(game, 'keep')
  const { bytes } = archiveStep({ frame: game.frame(), menu: game.menu() }, { kind: 'opening' }, 0, undefined, game)
  const start = { rev: 0, parent: -1, side: game.actingSeat, frame: bytes }
  const { game: resumed, base } = restoreGame(match, [start])
  assert.equal(resumed.timingVersion, 0)
  assert.deepEqual(resumed.menu(), game.menu())
  step(resumed, 'credit')
  assert.equal(resumed.timingVersion, currentTimingVersion)
  const next = archiveStep({ frame: resumed.frame(), menu: resumed.menu() }, { kind: 'private', actor: 'corp' }, 1, base, resumed)
  const { game: head } = restoreGame({ ...match, head: 1, revision: 1 }, [start, { rev: 1, parent: 0, side: 'corp', frame: next.bytes }])
  assert.equal(head.timingVersion, currentTimingVersion)
  const { game: rewound } = restoreGame(match, [start])
  assert.equal(rewound.timingVersion, 0)
  step(rewound, 'credit')
  assert.deepEqual(rewound.frame(), head.frame())
})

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

test('a newer position can resume and rewind without exposing its extra private fields', () => {
  const game = deal(match)
  const { bytes } = archiveStep({ frame: game.frame(), menu: game.menu() }, { kind: 'opening' }, 0, undefined, game)
  const opening = { rev: 0, parent: -1, side: game.actingSeat, frame: bytes }
  const future = withSavedPosition(opening, undefined, ({ engine }) => {
    const { root, pieces } = engine!
    for (const owner of [root, root.corp, root.servers[0], pieces[root.corp.identity]])
      Object.assign(owner, { futureField: { hidden: 'corp only' } })
  })
  const start = { ...opening, frame: future.bytes }
  const { game: resumed, base } = restoreGame(match, [start])
  for (const owner of [resumed, resumed.corp, resumed.servers[0], resumed.corp.identity])
    assert.ok(!Object.hasOwn(owner, 'futureField'))
  assert.deepEqual(resumed.frame(), game.frame())
  const actor = resumed.actingSeat
  resumed.apply(actor, resumed.project(actor).actions.find(a => a.kind === 'keep')!.key)
  const next = archiveStep({ frame: resumed.frame(), menu: resumed.menu() }, { kind: 'private', actor }, 1, base, resumed)
  const head = restoreGame({ ...match, head: 1, revision: 1 }, [start, { rev: 1, parent: 0, side: actor, frame: next.bytes }])
  assert.deepEqual(head.game.menu(), resumed.menu())
  assert.ok(!Object.hasOwn(head.base.state.engine!.root, 'futureField'))
  assert.ok(Object.hasOwn(base.state.engine!.root, 'futureField'))
  assert.deepEqual(restorePosition(base, match).menu(), game.menu())

  for (const patch of [
    { timingVersion: 999 },
    { futureField: [{ $id: 12345 }] },
    { priorityIntent: { window: 'movement', side: 'runner', state: 'open', choice: 'jack-out' } },
  ]) {
    const invalid = withSavedPosition(opening, undefined, state => Object.assign(state.engine!.root, patch))
    assert.throws(() => restorePosition(invalid.base, match), /Invalid saved/)
  }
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

test('a saved card with both legacy flags resumes rezzed and turns facedown on derez', () => {
  const links = new PositionLinks()
  links.loadCards({ guard: {
    id: 'konjin', owner: 'corp', zone: 'installed', server: 'hq', installed: 0,
    rezzed: true, faceup: true, counters: {}, marks: {},
  } })
  const guard = links.piece.read('guard')
  assert.ok(guard.rezzed)
  assert.equal(guard.faceup, false)
  assert.throws(() => { guard.faceup = true }, /rezzed/)
  const previous = guard.snapshot()
  guard.rezzed = false
  assert.equal(guard.faceup, false)
  assert.ok(previous.rezzed)
  const current = new PositionLinks()
  current.piece.write(guard)
  const saved = current.saveCards().guard
  assert.equal(saved.rezzed, false)
  assert.equal(saved.faceup, false)
  assert.deepEqual({ ...guard.marks }, { runnerSeen: 1 })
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
  run.persistent = [ice.snapshot({ marks: {} })]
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
  const { base } = withSavedPosition({ rev: 0, frame: bytes }, undefined, state => {
    Object.assign(state.engine!.root.run!, { futureField: true })
  })
  const image = base.state.engine!
  assert.ok(!Object.hasOwn(image.root, 'transientCache'))
  const restored = restorePosition(base, match)
  const live = restored.run!, prior = live.persistent![0]
  assert.ok(!Object.hasOwn(live, 'futureField'))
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
  // Reorder every JSON object. The original checksum, decision keys and
  // references between the run and turn declarations must still work.
  const saved = JSON.parse(stableJSON(readStored(bytes)))
  const restored = restoreOffer(expandArchive(saved, 0), table, saved)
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
