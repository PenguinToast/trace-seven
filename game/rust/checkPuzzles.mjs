// From game/ after building the native server:
// ./postgres run node --experimental-strip-types rust/checkPuzzles.mjs --debug
// --community runs only the published-edition access and play check.
import assert from 'node:assert/strict'
import { randomUUID } from 'node:crypto'
import { isDeepStrictEqual } from 'node:util'
import { resolve } from 'node:path'
import test from 'node:test'
import { setTimeout as delay } from 'node:timers/promises'
import { fileURLToPath } from 'node:url'
import { native } from './rules/driver.mjs'
import { boardMove } from '../liveMove.ts'
import { puzzles } from '../puzzles/index.ts'
import { prepareLines, puzzleChoice, puzzleLine } from './puzzleLine.mjs'
import { getPuzzleStats } from '../server/puzzleStats.ts'
import { localServer, testDB } from '../tests/server/testServer.ts'
import { soloSession } from './soloSession.mjs'

const game = fileURLToPath(new URL('../', import.meta.url))
const local = 'postgresql://nr_game@localhost:55431/netrunner?host=' +
  Buffer.from(game + '.postgres').toString('hex').replace(/../g, '%$&')
if (process.env.TEST_DATABASE_URL || process.env.DATABASE_URL !== local)
  throw Error('Run ./postgres run with DATABASE_URL and TEST_DATABASE_URL unset on this checkout.')
process.env.TRACE7_SERVER = resolve(process.env.CARGO_TARGET_DIR || resolve(game, 'rust/target'), process.argv.includes('--debug') ? 'debug' : 'release', 'trace7-server')
const communityOnly = process.argv.includes('--community')

// Build the editor before starting any socket deadlines. It reconstructs
// the authored opening, without match IDs or live signed choices.
const openings = new Map()
const demonstrations = new Map()
if (!communityOnly) {
  const lines = native(['--puzzle'], puzzles.map(p => JSON.stringify({ ...p, moves: [] }))).split('\n')
  assert.equal(lines.length, puzzles.length)
  puzzles.forEach((p, i) => openings.set(p.id, JSON.parse(lines[i])))
  prepareLines(puzzles)
  const branching = puzzles.filter(p => p.alternatives?.length)
  if (branching.length) {
    const books = native(['--puzzle-demonstrations'], branching.map(p => JSON.stringify(p))).split('\n')
    assert.equal(books.length, branching.length)
    branching.forEach((p, i) => demonstrations.set(p.id, JSON.parse(books[i])))
  }
}

function checkOpening(p, { brief, view, decklist, undo, opponentDecklist }) {
  const [reference, , decks] = openings.get(p.id)
  const inventory = {}
  for (const id of decks[Number(p.side === 'runner')]) inventory[id] = (inventory[id] ?? 0) + 1
  assert.equal(brief.side, p.side)
  assert.equal(brief.title, p.title)
  assert.equal(brief.puzzle, p.id)
  assert.equal(brief.level, 2)
  assert.equal(brief.solved, undefined)
  assert.equal(undo, false)
  assert.equal(opponentDecklist, undefined)
  assert.deepEqual(decklist, inventory)
  assert.ok(Math.abs(brief.openExpiresAt - brief.at - 7 * 86400e3) < 5000)
  const other = p.side === 'runner' ? 'corp' : 'runner'
  assert.ok(view[other].hand.every(x => !x.id))
  for (const key of ['turn', 'phase', 'decision', 'active'])
    assert.equal(view[key], reference[key], key)
  for (const side of ['runner', 'corp']) for (const key of ['credits', 'clicks', 'points'])
    assert.equal(view[side][key], reference[side][key], side + '.' + key)
}

function freshMenu(view) {
  const fresh = structuredClone(view)
  const issued = new Map()
  fresh.actions.reverse()
  for (const a of fresh.actions) {
    const key = randomUUID()
    issued.set(a.key, key)
    a.key = key
    a.label = 'same'
    a.labelMessage = { key: 'same' }
  }
  return { fresh, issued }
}

test('every published reply line can bind a reordered public menu', { skip: communityOnly }, () => {
  for (const p of puzzles) for (const branch of [p, ...p.alternatives ?? []].keys()) {
    for (const [i, frame] of puzzleLine(p, branch).entries()) {
      if (!frame.view) continue // Timing controls have no menu.
      const where = p.id + ' line ' + branch + ' move ' + (i + 1)
      const { fresh, issued } = freshMenu(frame.view)
      const { action } = puzzleChoice(fresh, frame, where)
      assert.equal(action.key, issued.get(frame.key), where)
    }
  }
})

test('Savant on Rainbow resolves both paid abilities and Break all after a fresh projection', { skip: communityOnly }, () => {
  const p = {
    id: 'granted', title: 'Payment', solutionVersion: 12, difficulty: 1, side: 'runner', clicks: 4,
    target: { kind: 'steal', card: 'offworld_office', server: 'remote1' },
    corp: { identity: 'haas_bioroid_precision_design', credits: 6, hand: ['hedge_fund'], deck: ['palisade'] },
    runner: { identity: 'the_catalyst_convention_breaker', credits: 8, hand: ['sure_gamble'] },
    servers: [{ id: 'remote1', root: ['offworld_office'], ice: ['rainbow'] }],
    rig: ['savant', 'cybersolutions_mem_chip'],
    moves: [{ kind: 'run', actor: 'runner', server: 'remote1' }],
  }
  const [view, options] = JSON.parse(native(['--puzzle'], [JSON.stringify(p)]))
  const offers = options.filter(step => step.variant)
  assert.equal(offers.length, 3)
  const { fresh: rekeyed } = freshMenu(view)
  const resolve = step => {
    const frame = puzzleLine({ ...p, moves: [...p.moves, step] }).at(-1)
    const { action } = puzzleChoice(rekeyed, frame, 'Savant')
    assert.equal(action.id, 'savant')
    assert.equal(action.creditCost, 2)
    return action
  }
  const selected = offers.map(resolve)
  assert.equal(new Set(selected.map(a => a.key)).size, 3)
  assert.deepEqual(selected.filter(a => a.breakQuote).map(a => a.breakQuote.per).sort(), [1, 2])
  const shortcut = selected.find(a => a.dynamic === 'auto-pump-and-break')
  assert.ok(shortcut)
  // Frozen from the previous recorder for this exact authored setup.
  const prior = (kind, variant) => {
    assert.ok(!offers.some(step => step.variant === variant))
    return resolve({ ...offers.find(step => step.kind === kind), variant })
  }
  assert.equal(prior('break', 'd1c814301f05f40a18afc3278f352b3e').key, shortcut.key)
  assert.equal(prior('ability', '5bbe300b116fa88e14693d2df6894df4').breakQuote.per, 1)
  assert.equal(prior('ability', '695f32ff77c53bb999dcc95f51f2b11f').breakQuote.per, 2)
})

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
  let branch = 0
  if (p.alternatives?.length) {
    const tape = await solver.send('puzzleSolution', { match, formatVersion: 3 })
    // A public order or decline has different facts from the private
    // selector that produced it. Match the complete projected sequence,
    // then play the corresponding original commands against fresh menus.
    const moves = tape.steps.map(step => step.move)
    const matches = demonstrations.get(p.id).flatMap((line, i) => isDeepStrictEqual(line, moves) ? [i] : [])
    assert.equal(matches.length, 1, p.id + ' demonstration must identify one published line')
    branch = matches[0]
    const solverMoves = moves.filter(move => move?.actor === p.side)
    if (p.id === 'match-point') {
      const decline = solverMoves.find(move => move.kind === 'choice' && move.answer === false)
      assert.ok(decline && !('source' in decline), 'publish the decline without the private selector')
    }
    if (p.id === 'branch-office') {
      const first = solverMoves.find(move => move.kind === 'order')
      assert.deepEqual(first?.targets.map(t => t.id), ['world_tree'])
    }
  }
  await play(solver, match, p, branch)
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

async function play(solver, match, p, branch) {
  const { watch, stamp } = soloSession(match)
  for (const [index, frame] of puzzleLine(p, branch).entries()) {
    const { step } = frame
    const current = await watch(solver)
    const stage = p.id + ' move ' + (index + 1) + ' (' + step.kind + ')'
    assert.equal(current.brief.winner, undefined, stage + ' already ended')
    assert.equal(current.view.decision, p.side, stage + ' wrong seat')
    const { action, plan } = puzzleChoice(current.view, frame, stage)
    await solver.send('move', { ...stamp(current), ...boardMove(current.view, action.key, plan) })
  }
}

async function server(t) {
  const db = await testDB(t)
  return localServer(t, { PATH: '/usr/bin:/bin', DATABASE_URL: db.url }, db)
}

// All the solvers share one loopback address, even across reconnects.
// Pace this synthetic batch below the local 600 burst / 200 messages per
// second limit. Leave headroom for hello and WebSocket control frames.
function puzzleBatch() {
  let next = performance.now()
  return ({ send, ...peer }) => ({
    ...peer,
    async send(...args) {
      const now = performance.now()
      next = Math.max(now, next) + 6
      const wait = next - now - 250 * 6
      if (wait > 0) await delay(Math.ceil(wait))
      return send(...args)
    },
  })
}

test('published puzzles through signed native WebSocket actions', { skip: communityOnly, timeout: 90000 }, async t => {
  const { peer, db } = await server(t)
  const paced = puzzleBatch()
  let admitted = 0, solver
  // Reuse connections for multiple deals while respecting the per-account
  // limit on concurrent games and the socket handshake budget.
  t.after(() => solver?.ws.close())
  for (const [n, p] of puzzles.entries()) await t.test(p.id, async () => {
    if (n % 8 === 0) {
      solver?.ws.close()
      solver = paced(await peer('solver' + n))
    }
    // A client cannot select an easier position, its own side or an instant win.
    const match = await solver.send('solo', {
      puzzle: p.id, level: 0, side: p.side === 'runner' ? 'corp' : 'runner', solved: true, puzzleDefinition: {},
    })
    ++admitted
    await solve(db, solver, match, p)
  })
  t.diagnostic(admitted + '/' + puzzles.length + ' published puzzles admitted')
  assert.equal(admitted, puzzles.length)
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
  // Active puzzle attempts are resumable from the puzzle, and excluded
  // from match history (server/matchArchive.ts).
  assert.equal(await create(a), match)
  assert.deepEqual((await a.send('matchHistory', { status: 0, page: 0, query: 'puzzle fresh coat' })).games, [])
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
  assert.equal(data.seed, 'puzzle/' + position.id)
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

test('a hosted Botulus spends one virus to break the selected Ansel row on R&D', { skip: communityOnly, timeout: 30000 }, async t => {
  const { db, peer, url } = await server(t)
  const solver = await peer('solver')
  const puzzle = 'user-01234567-89ab-4cde-9123-456789abcdef'
  const position = {
    id: 'counter-break', title: 'Selective break', hints: [], insight: '', goal: 'Steal an agenda.', side: 'runner', clicks: 4,
    target: { kind: 'steal', card: 'offworld_office' },
    corp: { identity: 'the_syndicate_profit_over_principle', credits: 10,
      hand: ['hedge_fund'], deck: ['offworld_office'] },
    runner: { identity: 'the_catalyst_convention_breaker', credits: 4,
      hand: ['botulus', 'sure_gamble', 'carmen'], deck: ['creative_commission'] },
    rig: [{ id: 'fermenter', counters: { virus: 2 } }, 'marrow', 'ghosttongue'],
    servers: [{ id: 'rd', root: [], ice: [{ id: 'ansel_2_0', rezzed: false }] }],
    moves: [],
  }
  await db.query(`INSERT INTO puzzle_drafts(id, owner, edition, definition, published, published_at)
    SELECT 'draft', owner, $1, $2, $2, now() FROM accounts WHERE username='solver'`, [puzzle, position])
  const { watch, stamp } = soloSession(await solver.send('solo', { puzzle }))
  let s = await watch(solver)
  const move = async (action, plan) => {
    await solver.send('move', { ...stamp(s), ...boardMove(s.view, action.key, plan) })
    s = await watch(solver)
  }
  const install = s.view.actions.find(a => a.kind === 'play' && a.id === 'botulus')
  assert.ok(install?.iceHosts?.length)
  await move(install, { iceHost: install.iceHosts[0] })
  for (let i = 0; i < 3 && !s.view.actions.some(a => a.kind === 'run'); i++) {
    const pick = s.view.actions.find(a => a.kind === 'choice')
    assert.ok(pick)
    await move(pick)
  }
  await move(s.view.actions.find(a => a.kind === 'run' && a.server === 'rd'))
  for (let i = 0; i < 10 && !s.view.actions.some(a => a.breakQuote); i++)
    await move(s.view.actions.find(a => a.kind === 'continue') ?? assert.fail(JSON.stringify(s.view.actions)))
  assert.equal(s.view.corp.credits, 2)
  const ability = s.view.actions.find(a => a.id === 'botulus' && a.breakQuote)
  assert.ok(ability)
  assert.deepEqual(ability.breakQuote.breakCounter, { type: 'virus', count: 1 })
  const ice = () => s.view.servers.find(v => v.id === 'rd').ice[0]
  assert.equal(ice().hosted[0].counters.virus, 1)
  const { credits, clicks } = s.view.runner
  const rows = ice().subs.map(r => r.rowId)
  const plan = { breakPlan: { ice: ability.breakQuote.ice, subs: [0] } }
  if (process.argv.includes('--browser')) {
    const { launchBrowser } = await import('../tests/audit/responsive.mjs')
    const browser = await launchBrowser('chromium')
    t.after(() => browser.close())
    const ctx = await browser.newContext({ viewport: { width: 1798, height: 1356 }, reducedMotion: 'reduce' })
    const [name, value] = solver.cookie.split('=')
    await ctx.addCookies([{ name, value, url: url() }])
    await ctx.addInitScript({ path: 'tests/audit/muteAudio.js' })
    await ctx.addInitScript(() => { localStorage.homeScreenTipDismissed = '1' })
    const page = await ctx.newPage()
    page.setDefaultTimeout(8000)
    const requests = []
    const sent = Promise.withResolvers()
    const errors = []
    page.on('pageerror', error => errors.push(error.message))
    page.on('websocket', socket => socket.on('framesent', ({ payload }) => {
      const cmd = JSON.parse(payload)
      if (cmd.op === 'move') {
        requests.push(cmd)
        sent.resolve()
      }
    }))
    await page.goto(new URL('/match/' + s.brief.id, url()).href)
    const first = page.locator('.task button.subRow[data-sub="0"]')
    await first.click()
    assert.equal(await first.getAttribute('aria-pressed'), 'true')
    const control = page.locator('.task button[data-action="' + ability.key + '"]:visible').last()
    await control.click()
    await sent.promise
    assert.equal(requests.length, 1)
    assert.deepEqual(requests[0].breakPlan, boardMove(s.view, ability.key, plan).breakPlan)
    assert.equal(requests[0].key, 'break/' + ability.key)
    await first.waitFor({ state: 'hidden' })
    assert.deepEqual(errors, [])
    s = await watch(solver)
  } else {
    await move(ability, plan)
  }
  assert.equal(s.view.runner.credits, credits)
  assert.equal(s.view.runner.clicks, clicks)
  assert.deepEqual(ice().subs.map(r => r.rowId), rows)
  assert.deepEqual(ice().subs.map(r => r.broken), [true, false, false, false])
  assert.equal(ice().hosted[0].counters?.virus ?? 0, 0)
  assert.equal(s.view.rig.find(c => c.id === 'fermenter').counters.virus, 2)
})
