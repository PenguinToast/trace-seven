// From game/ after building the native server:
// ./postgres run node --experimental-strip-types rust/checkPuzzles.mjs --debug
// --strict also fails on unsupported card definitions and position fields.
// --community runs only the published-edition access and play check.
import assert from 'node:assert/strict'
import { isDeepStrictEqual } from 'node:util'
import { resolve } from 'node:path'
import test from 'node:test'
import { fileURLToPath } from 'node:url'
import { Match } from '../engine.ts'
import { puzzles } from '../puzzles/index.ts'
import { puzzleChoice } from '../puzzles/moves.ts'
import { puzzleDecks, puzzleSeed } from '../puzzles/setup.ts'
import { getPuzzleStats } from '../server/puzzleStats.ts'
import { localServer, testDB } from '../tests/server/testServer.ts'
import { start, move as referenceMove } from '../tests/puzzles/play.ts'
import { soloSession } from './soloSession.mjs'

const game = fileURLToPath(new URL('../', import.meta.url))
const local = 'postgresql://nr_game@localhost:55431/netrunner?host=' +
  Buffer.from(game + '.postgres').toString('hex').replace(/../g, '%$&')
if (process.env.TEST_DATABASE_URL || process.env.DATABASE_URL !== local)
  throw Error('Run ./postgres run with DATABASE_URL and TEST_DATABASE_URL unset on this checkout.')
process.env.TRACE7_SERVER = resolve(game, 'rust/target', process.argv.includes('--debug') ? 'debug' : 'release', 'trace7-server')
const communityOnly = process.argv.includes('--community')

function checkOpening(p, { brief, view, decklist, undo, opponentDecklist }) {
  const decks = puzzleDecks(p)
  const reference = new Match(puzzleSeed(p), decks.corp, decks.runner, undefined, p).project(p.side)
  assert.equal(brief.side, p.side)
  assert.equal(brief.title, p.title)
  assert.equal(brief.puzzle, p.id)
  assert.equal(brief.level, 2)
  assert.equal(brief.solved, undefined)
  assert.equal(undo, false)
  assert.equal(opponentDecklist, undefined)
  assert.deepEqual(decklist, decks[p.side].cards)
  assert.ok(Math.abs(brief.openExpiresAt - brief.at - 7 * 86400e3) < 5000)
  const other = p.side === 'runner' ? 'corp' : 'runner'
  assert.ok(view[other].hand.every(x => !x.id))
  for (const key of ['turn', 'phase', 'decision', 'active'])
    assert.equal(view[key], reference[key], key)
  for (const side of ['runner', 'corp']) for (const key of ['credits', 'clicks', 'points'])
    assert.equal(view[side][key], reference[side][key], side + '.' + key)
}

async function solve(db, solver, match, p) {
  const { watch, move } = soloSession(match)
  const opening = await watch(solver)
  for (const key of ['puzzlePlan', 'puzzleDefinition', 'moves', 'puzzleOpeningThrough', 'seed', 'alternatives']) {
    assert.equal(opening[key], undefined)
    assert.equal(opening.brief[key], undefined)
  }
  checkOpening(p, opening)
  const demo = await solver.send('puzzleSolution', { match, perspective: 'omni' })
  assert.equal(demo.perspective, p.side)
  assert.equal(demo.views.at(-1).winner, p.side)
  assert.deepEqual(await watch(solver), opening)
  // The server chooses among authored opponent replies for a fresh
  // attempt. Verify the corresponding published solution before playing it.
  let solution = p
  if (p.alternatives?.length) {
    const tape = await solver.send('puzzleSolution', { match, formatVersion: 3 })
    const moves = tape.steps.slice(1).map(step => step.move).filter(move => move.actor === p.side)
    solution = [p, ...p.alternatives].find(line => isDeepStrictEqual(line.moves, moves))
    assert.ok(solution, p.id + ' demonstration must match a published line')
  }
  await play(solver, match, { ...p, moves: solution.moves })
  const final = await watch(solver)
  assert.equal(final.brief.winner, p.side)
  assert.equal(final.brief.solved, true)
  const request = { match, branch: final.brief.branch }
  const totals = await solver.send('matchTotals', request)
  if (p.target?.kind === 'score' || p.target?.kind === 'steal') assert.ok(totals[p.side].agendas > 0)
  assert.ok(final.brief.puzzleSolvedAt)
  assert.ok(final.undo)
  const counts = async () => (await getPuzzleStats(db, [p.id]))[p.id]
  assert.equal((await counts()).solvers, 1)
  const tape = await solver.send('replay', { match, perspective: p.side })
  assert.equal(tape.views.at(-1).winner, p.side)
  await move(solver, 'undo')
  await assert.rejects(solver.send('matchTotals', request), /replay changed/)
  const retry = await watch(solver)
  assert.equal(retry.brief.winner, undefined)
  assert.equal(retry.brief.solved, true)
  assert.equal(retry.brief.puzzleSolvedAt, final.brief.puzzleSolvedAt)
  assert.equal((await counts()).rewinds, 1)
}

// Some rule values are private to the engine. Rebuild the authored
// prefix in TypeScript and compare the entire offered menu before mapping
// those values to the native signed choices. Never parse translated text.
function playbackModes(p, index, view) {
  const reference = start(p)
  const lookup = key => reference.playbackMode(p.side, key)
  for (const step of p.moves.slice(0, index)) {
    const { action, plan } = puzzleChoice(reference.project(p.side), step, p.id, lookup)
    assert.equal(plan, undefined, 'reference prefix needs a planned move')
    referenceMove(reference, a => a.key === action.key)
  }
  const options = reference.project(p.side).actions
  const fields = a => [a.kind, a.id, a.mode, a.labelMessage]
  assert.deepEqual(view.actions.map(fields), options.map(fields), p.id + ' playback menu')
  const modes = new Map(view.actions.map((a, i) => [a.key, lookup(options[i].key)]))
  return key => modes.get(key)
}

async function play(solver, match, p) {
  const { watch, stamp } = soloSession(match)
  for (const [index, step] of p.moves.entries()) {
    const current = await watch(solver)
    const stage = p.id + ' move ' + (index + 1) + ' (' + step.kind + ')'
    assert.equal(current.brief.winner, undefined, stage + ' already ended')
    assert.equal(current.view.decision, p.side, stage + ' wrong seat')
    const modes = step.kind === 'choice' && step.mode && !current.view.actions.some(a => a.mode === step.mode)
      ? playbackModes(p, index, current.view) : undefined
    const { action, plan } = puzzleChoice(current.view, step, stage, modes)
    const key = (plan?.breakPlan ? 'break/' : '') + action.key
    await solver.send('move', { ...stamp(current), key, ...plan })
  }
}

const unsupported = new Set([
  'Missing card definition', 'Unsupported puzzle setup', 'This puzzle needs rules unavailable in this version.',
])

async function server(t) {
  const db = await testDB(t)
  return localServer(t, { TRACE7_BACKEND: 'native', PATH: '/usr/bin:/bin', DATABASE_URL: db.url }, db)
}

test('published puzzles through signed native WebSocket actions', { skip: communityOnly, timeout: 90000 }, async t => {
  const { peer, db } = await server(t)
  let admitted = 0, solver
  // Reuse connections for multiple deals while respecting the per-account
  // limit on concurrent games and the socket handshake budget.
  t.after(() => solver?.ws.close())
  for (const [n, p] of puzzles.entries()) await t.test(p.id, async t => {
    if (n % 8 === 0) {
      solver?.ws.close()
      solver = await peer('solver' + n)
    }
    let match
    try {
      // A client cannot select an easier position, its own side or an instant win.
      match = await solver.send('solo', {
        puzzle: p.id, level: 0, side: p.side === 'runner' ? 'corp' : 'runner', solved: true, puzzleDefinition: {},
      })
    } catch (e) {
      if (process.argv.includes('--strict') || !unsupported.has(e.message)) throw e
      return t.skip(e.message)
    }
    ++admitted
    await solve(db, solver, match, p)
  })
  t.diagnostic(admitted + '/' + puzzles.length + ' published puzzles admitted')
  assert.ok(admitted)
})

test('pinned attempt ownership, retry accounting and restart deadline', { skip: communityOnly }, async t => {
  const { peer, db } = await server(t)
  const [a, b, other] = [await peer('one'), await peer('one'), await peer('two')]
  const puzzle = 'fresh-coat'
  const create = p => p.send('solo', { puzzle })
  await assert.rejects(a.send('solo', { puzzle: 'made-up' }), /Unknown puzzle/)
  const [match, duplicate] = await Promise.all([create(a), create(b)])
  assert.equal(duplicate, match)
  const restart = p => p.send('solo', { puzzle, restartPuzzle: match })
  const s = soloSession(match)
  await assert.rejects(s.watch(other), /Table unavailable/)
  await assert.rejects(other.send('puzzleSolution', { match }), /Table unavailable/)
  const { rows: [{ data }] } = await db.query('SELECT data FROM native_matches WHERE id=$1', [match])
  assert.equal(data.seed, 'puzzle/' + puzzle)
  assert.equal(data.puzzleDefinition.id, puzzle)
  const counts = async () => (await getPuzzleStats(db, [puzzle]))[puzzle]
  assert.equal((await counts()).players, 0)
  assert.equal((await s.watch(a)).opponentPaceOpening, true)
  assert.equal((await a.send('matchHistory', { status: 0, page: 0, query: 'puzzle fresh coat' })).games[0].id, match)
  assert.equal(await restart(a), match)
  await s.move(a, 'credit')
  assert.equal((await s.history(a))[0].turn, 1)
  const request = { ...s.stamp(await s.watch(a)), to: 0, restart: true }
  await a.send('rewind', request, 'twice')
  await a.send('rewind', request, 'twice')
  assert.equal((await counts()).restarts, 1)
  await s.move(a, 'credit')
  await s.move(a, 'undo')
  assert.equal((await counts()).rewinds, 1)
  assert.equal((await s.watch(a)).undo, false)
  await s.move(a, 'concede')
  await assert.rejects(a.send('rematch', { match }), /Restart this puzzle/)
  assert.equal(await restart(a), match)
  await db.query("UPDATE native_matches SET data = jsonb_set(data,'{reopenExpiresAt}','0'::jsonb) WHERE id=$1", [match])
  assert.equal((await s.watch(a)).undo, false)
  await assert.rejects(s.move(a, 'undo'), /30 minutes/)
  assert.equal(await create(a), match)
  const [next, retry] = await Promise.all([restart(a), restart(b)])
  assert.notEqual(next, match)
  assert.equal(next, retry)
  assert.equal(await restart(a), next)
  assert.equal((await soloSession(next).watch(a)).brief.winner, undefined)
  assert.ok((await s.watch(a)).brief.winner)
  assert.equal((await counts()).players, 1)
})

test('edition grants apply to a new deal and a withdrawal leaves only the solver’s pin', async t => {
  const { db, peer } = await server(t)
  const author = await peer('author')
  const solver = await peer('solver')
  const resume = await peer('solver')
  const other = await peer('other')
  const stranger = await peer('stranger')
  const puzzle = 'user-01234567-89ab-4cde-9123-456789abcdef'
  const puzzleKey = 'test-link-unique-to-this-edition'
  const position = {
    ...puzzles.find(p => p.id === 'late-edition'), id: 'independent-draft', title: '@work {card}',
    timing: { corp: { stops: { 'end-window': 'always' } } },
  }
  // Model a publication made by the previous server. The editable draft may
  // differ from the signed-off edition in every field including its solution.
  await db.query(`INSERT INTO puzzle_drafts(id, owner, edition, link_key, definition, published, published_at)
    SELECT 'draft', owner, $1, $2, $3, $4, now() FROM accounts WHERE username='author'`,
  [puzzle, puzzleKey, { ...position, title: 'Unpublished revision', moves: [] }, position])
  for (const puzzleKey of [undefined, false, 'wrong'])
    await assert.rejects(solver.send('solo', { puzzle, puzzleKey }), /no longer available/)
  const ownerMatch = await author.send('solo', { puzzle })
  const [match, duplicate] = await Promise.all([solver, resume].map(p =>
    p.send('solo', { puzzle, puzzleKey, puzzleAuthor: 'impostor', puzzleDefinition: {}, solved: true })))
  assert.equal(match, duplicate)
  assert.notEqual(match, ownerMatch)
  const s = soloSession(match)
  const opening = await s.watch(solver)
  assert.equal(opening.brief.title, position.title)
  assert.equal(opening.brief.puzzle, puzzle)
  assert.equal(opening.brief.solved, undefined)
  assert.equal(opening.view.stops['end-window'], 'always')
  assert.ok(!JSON.stringify(opening).includes(puzzleKey))
  const { rows: [{ data }] } = await db.query('SELECT data FROM native_matches WHERE id=$1', [match])
  assert.equal(data.seed, puzzleSeed(position))
  assert.deepEqual(data.puzzleDefinition, position)
  assert.equal(data.puzzleAuthor, 'author')
  assert.ok(!JSON.stringify(data).includes(puzzleKey))
  const listing = await resume.send('communityPuzzle', { puzzle, puzzleKey: false })
  assert.equal(listing.id, puzzle)
  assert.equal(listing.public, false)
  assert.equal(listing.title, position.title)
  assert.equal(listing.author, 'author')
  for (const name of ['corp', 'runner', 'moves', 'replies', 'alternatives', 'key', 'puzzleKey', 'timing'])
    assert.equal(listing[name], undefined, name)

  await db.query('UPDATE puzzle_drafts SET link_key=NULL WHERE edition=$1', [puzzle])
  assert.deepEqual(await solver.send('communityPuzzle', { puzzle }), { ...listing, public: true })
  assert.notEqual(await other.send('solo', { puzzle }), match)
  await author.send('deletePuzzleDraft', { draft: 'draft', revision: 1 })
  assert.equal(await resume.send('solo', { puzzle }), match)
  assert.deepEqual(await resume.send('communityPuzzle', { puzzle }), listing)
  assert.deepEqual((await s.watch(resume)).view, opening.view)
  for (const op of ['solo', 'communityPuzzle', 'watch', 'puzzleSolution', 'spectate'])
    await assert.rejects(stranger.send(op, { puzzle, puzzleKey, match }))
  const tape = await resume.send('puzzleSolution', { match, perspective: 'omni' })
  assert.equal(tape.perspective, position.side)
  assert.equal(tape.views.at(-1).winner, position.side)
  assert.ok(!JSON.stringify(tape).includes(puzzleKey))
  await play(solver, match, position)
  assert.equal((await s.watch(resume)).brief.solved, true)
  await db.query("UPDATE native_matches SET data=jsonb_set(data,'{reopenExpiresAt}','1') WHERE id=$1", [match])
  assert.equal(await resume.send('solo', { puzzle }), match)
  await assert.rejects(resume.send('solo', { puzzle, puzzleKey, restartPuzzle: match }), /no longer available/)
  await db.query("UPDATE native_matches SET data=jsonb_set(data,'{guestExpiresAt}','1') WHERE id=$1", [match])
  await assert.rejects(resume.send('communityPuzzle', { puzzle }), /no longer available/)
})
