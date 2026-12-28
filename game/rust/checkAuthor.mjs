// Exercise the signed server boundary and the native editor. A private schema
// isolates publications, comments and solver attempts from checkout saves.
// ./postgres run node --experimental-strip-types rust/checkAuthor.mjs --debug
import assert from 'node:assert/strict'
import { resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import test from 'node:test'
import { localServer, testDB } from '../tests/server/testServer.ts'
import { soloSession } from './soloSession.mjs'
import { authorMove, boardMove } from '../liveMove.ts'
import { puzzleChoice, puzzleLine } from './puzzleLine.mjs'
import { sample } from '../puzzles/starters.ts'

const game = fileURLToPath(new URL('../', import.meta.url))
const local = 'postgresql://nr_game@localhost:55431/netrunner?host=' +
  Buffer.from(game + '.postgres').toString('hex').replace(/../g, '%$&')
if (process.env.TEST_DATABASE_URL || process.env.DATABASE_URL !== local)
  throw Error('Run ./postgres run with DATABASE_URL and TEST_DATABASE_URL unset on this checkout.')
process.env.TRACE7_SERVER = resolve(process.env.CARGO_TARGET_DIR || resolve(game, 'rust/target'), process.argv.includes('--debug') ? 'debug' : 'release', 'trace7-server')

function position() {
  return {
    id: 'office-close', title: 'Office Close', side: 'corp', turns: 1, clicks: 1,
    art: 'offworld_office', difficulty: 1, intel: [],
    target: { kind: 'score', card: 'offworld_office', server: 'remote1' },
    corp: { identity: 'the_syndicate_profit_over_principle', credits: 5,
      deck: ['hedge_fund'], hand: ['hedge_fund'] },
    runner: { identity: 'the_catalyst_convention_breaker', credits: 5, deck: ['unity'] },
    servers: [{ id: 'remote1', root: [{id: 'offworld_office', counters: {advancement: 3}}] }],
    rig: [], moves: [], hints: ['', ''], insight: '',
  }
}

test('authoring binds a partial break to the offered row and reopens its portable position', async t => {
  const db = await testDB(t)
  const { peer } = await localServer(t, { PATH: '/usr/bin:/bin', DATABASE_URL: db.url }, db)
  const author = await peer('author')
  const puzzle = { ...sample('runner', key => key), id: 'draft-fixture', rig: ['cleaver', 'unity', 'cleaver'] }
  const record = action => author.send('puzzleAuthorPlay', { mode: 'record', puzzle, action })
  const start = await record()
  const run = start.view.actions.find(a => a.kind === 'run' && a.server === 'remote1')
  const encounter = await record(authorMove(start.view, run.key))
  puzzle.moves = encounter.moves
  const ice = v => v.servers.find(s => s.id === 'remote1').ice[0]
  const view = encounter.view
  const ability = view.actions.findLast(a => a.breakQuote)
  const plan = { breakPlan: { ice: ice(view).uid, subs: [1] } }
  const stale = await record({ key: ability.key, plan })
  assert.ok(stale.error)
  assert.equal(stale.validCount, 1)
  const result = await record(authorMove(view, ability.key, plan))
  assert.equal(result.validCount, 2, JSON.stringify(result.error))
  const move = result.moves[1]
  assert.deepEqual(move.breaker, { id: 'cleaver', uid: 'rig.3' })
  assert.deepEqual(move.subroutines, [1])
  assert.deepEqual(ice(result.view).subs.map(r => r.broken), [false, true])
  assert.equal(result.view.runner.credits, view.runner.credits - 1)
  puzzle.moves = result.moves
  const reopened = await record()
  assert.deepEqual(reopened.view, result.view)
})

test('the signed editor reopens all selected rows and Break all as the same paid activation', async t => {
  const db = await testDB(t)
  const { peer } = await localServer(t, { PATH: '/usr/bin:/bin', DATABASE_URL: db.url }, db)
  const author = await peer('author')
  const puzzle = { ...sample('runner', key => key), id: 'draft-fixture' }
  const record = action => author.send('puzzleAuthorPlay', { mode: 'record', puzzle, action })
  const start = await record()
  const run = start.view.actions.find(a => a.kind === 'run' && a.server === 'remote1')
  const { moves, view } = await record(authorMove(start.view, run.key))
  const ice = v => v.servers.find(s => s.id === 'remote1').ice[0]
  const direct = view.actions.find(a => a.id === 'cleaver' && a.breakQuote)
  const full = view.actions.find(a => a.card === direct.card && a.dynamic === 'auto-pump-and-break')
  const plan = { breakPlan: { ice: ice(view).uid, subs: [0, 1] } }
  for (const command of [authorMove(view, direct.key, plan), authorMove(view, full.key)]) {
    puzzle.moves = moves
    const result = await record(command)
    assert.equal(result.validCount, 2, JSON.stringify(result.error))
    assert.equal(result.view.runner.credits, view.runner.credits - 1)
    assert.deepEqual(ice(result.view).subs.map(r => r.broken), [true, true])
    puzzle.moves = result.moves
    assert.deepEqual((await record()).view, result.view)
  }
})

test('only a server-verified line can produce a public or link-only edition', async t => {
  const db = await testDB(t)
  const { peer } = await localServer(t, { PATH: '/usr/bin:/bin', DATABASE_URL: db.url }, db)
  const author = await peer('author')
  const reader = await peer('reader')
  const multi = position()
  multi.turns = 2
  multi.corp.hand = ['ping', ...Array(8).fill('hedge_fund')]
  multi.servers[0].ice = ['maskirovka', 'maskirovka']
  const editor = action => author.send('puzzleAuthorPlay', { mode: 'record', puzzle: multi, action })
  const openBoard = await editor()
  const iceAt = output => output.view.servers.find(s => s.id === 'remote1').ice
  const second = iceAt(openBoard)[1].uid
  const install = openBoard.view.actions.find(a => a.id === 'ping' && a.server === 'remote1')
  const placed = await editor({ key: install.key, plan: { trashInstalled: [second] } })
  assert.equal(placed.validCount, 1, JSON.stringify(placed.error))
  const pick = placed.moves[0].bundle.trashInstalled[0]
  assert.deepEqual(pick, { slot: 'remote1.ice.2', id: 'maskirovka' })
  assert.equal(iceAt(placed)[0].uid, iceAt(openBoard)[0].uid)
  multi.moves = placed.moves
  const again = await editor()
  assert.deepEqual(iceAt(again), iceAt(placed))
  assert.equal(again.validCount, 1)
  assert.deepEqual(iceAt(again).map(c => c.id), ['maskirovka', 'ping'])
  const end = again.view.actions.find(a => a.kind === 'end-turn')
  const discards = again.view.corp.hand.slice(-end.discardCount).map(c => c.uid)
  assert.ok(discards.length > 1)
  const invalid = await editor({ key: end.key, plan: { discards: discards.slice(1) } })
  assert.ok(invalid.error)
  assert.deepEqual(invalid.moves, multi.moves)
  const done = await editor({ key: end.key, plan: { discards } })
  assert.equal(done.validCount, 2, JSON.stringify(done.error))
  assert.equal(new Set(done.moves[1].bundle.discards.map(c => c.slot)).size, discards.length)
  multi.servers[0].ice[1] = 'tithe'
  assert.equal((await editor()).validCount, 0)
  const puzzle = position()
  const send = (op, p) => author.send(op, p)
  const record = key => send('puzzleAuthorPlay', { puzzle, mode: 'record', ...(key && {action: {key}}) })
  const edit = await send('puzzleAuthorPlay', { puzzle, mode: 'edit' })
  const initial = await record()
  for (const side of ['runner', 'corp']) {
    assert.deepEqual(edit.view[side].deckOrder, puzzle[side].deck)
    assert.equal(initial.view[side].deckOrder, undefined)
  }
  const paused = await record('hold')
  assert.deepEqual(paused.moves, [{kind:'pause', actor:'corp', when:'next', enabled:true}])
  const resumed = await send('puzzleAuthorPlay', { puzzle: {...puzzle, moves:paused.moves}, mode:'record' })
  assert.equal(resumed.validCount, 1, JSON.stringify(resumed.error))
  assert.equal(initial.validCount, 0)
  puzzle.solutionVersion = initial.solutionVersion
  const current = v => ({ draft: v.id, revision: v.revision })
  const publish = (v, visibility) => send('publishPuzzle', { ...current(v), visibility })
  const created = await send('savePuzzleDraft', { puzzle })
  await assert.rejects(publish(created, 'public'))
  const find = (value, kind) => value.view.actions.find(a => a.kind === kind).key
  const advance = find(initial, 'advance')
  const step = await record(advance)
  puzzle.moves = step.moves
  const stale = await record(advance)
  assert.equal(stale.validCount, 1)
  assert.ok(stale.error)
  const finish = await record(find(step, 'score'))
  assert.equal(finish.verified, true, JSON.stringify(finish.error))
  puzzle.moves = finish.moves
  assert.deepEqual(puzzle.moves.map(m => m.kind), ['advance', 'score'])
  // Seeking to the opening of an existing recording keeps its edition.
  // Repeating the first action can be compared directly to the old prefix.
  for (const solutionVersion of [undefined, 12, initial.solutionVersion]) {
    const prior = { ...puzzle, solutionVersion }
    const seek = (cursor, action) => send('puzzleAuthorPlay', { puzzle: prior, mode: 'record', cursor, action })
    const start = await seek(0)
    assert.equal(start.cursor, 0)
    assert.equal(start.solutionVersion, solutionVersion)
    assert.equal(start.validCount, 0)
    const redo = await seek(0, {key: find(start, 'advance')})
    assert.equal(redo.solutionVersion, solutionVersion)
    assert.deepEqual(redo.moves, puzzle.moves.slice(0, 1))
    assert.deepEqual(redo.moves, (await seek(1)).moves)
    assert.equal((await seek(2)).verified, true)
    await assert.rejects(seek(3))
  }
  const saved = await send('savePuzzleDraft', { ...current(created), puzzle })
  const linked = await publish(saved, 'link')
  const edition = linked.publication.id
  const open = key => reader.send('communityPuzzle', { puzzle: edition, ...(key && { puzzleKey:key }) })
  await assert.rejects(open())
  const listing = await open(linked.publication.key)
  for (const field of ['moves','alternatives','replies','decisions','corp','runner'])
    assert.equal(listing[field], undefined)
  const publicCopy = await publish(linked, 'public')
  assert.equal(publicCopy.publication.id, edition)
  await open()
  // Resolve the portable recording on a fresh solver's signed menu. An
  // editor capability must never be necessary to play a published line.
  const solver = await peer('solver')
  const match = await solver.send('solo', { puzzle: edition })
  const { watch, stamp } = soloSession(match)
  for (const frame of puzzleLine(puzzle)) {
    const { step: move } = frame
    const s = await watch(solver)
    const { action, plan } = puzzleChoice(s.view, frame, 'Published office')
    assert.equal(action.kind, move.kind)
    if (move.kind === 'score') {
      const target = s.view.servers.find(site => site.id === 'remote1').root[0]
      assert.equal(target.counters.advancement, 4)
      assert.equal(s.view.corp.credits, 4)
    }
    await solver.send('move', { ...stamp(s), ...boardMove(s.view, action.key, plan) })
  }
  const result = await watch(solver)
  assert.equal(result.brief.solved, true)
  assert.equal(result.brief.winner, 'corp')
  assert.equal(result.view.corp.points, 2)
  const locked = await publish(publicCopy, 'link')
  assert.notEqual(locked.publication.key, linked.publication.key)
  await assert.rejects(open(linked.publication.key))
  const changed = await send('savePuzzleDraft', { ...current(locked), puzzle: { ...puzzle, title: 'Last Click' } })
  const next = await publish(changed, 'link')
  assert.notEqual(next.publication.id, edition)
  await assert.rejects(open(locked.publication.key))
  await publish(next, 'private')
  await assert.rejects(reader.send('communityPuzzle', { puzzle: next.publication.id, puzzleKey: next.publication.key }))
})
