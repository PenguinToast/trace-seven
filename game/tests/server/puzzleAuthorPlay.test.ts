import assert from 'node:assert/strict'
import test from 'node:test'
import { playbackTape, restorePlayback } from '../../engine/playback.ts'
import { heistCards } from '../../heist/physical.ts'
import { collectLog } from '../../logEvents.ts'
import { findPuzzle } from '../../puzzles/index.ts'
import { blank, sample } from '../../puzzles/starters.ts'
import { currentSolutionVersion } from '../../puzzles/types.ts'
import { puzzleAuthorPlay } from '../../server/puzzleAuthorPlay.ts'
import { puzzleChoice, puzzleOptions } from '../../puzzles/moves.ts'
import { migrateSolution, puzzleSolution } from '../../server/puzzleSolution.ts'
import { checkPuzzle, validateDraft } from '../../server/puzzleValidation.ts'

test('The builder edits hidden cards but a preview and the recorded solution use the solver seat', () => {
  const puzzle = sample('runner', s => s)
  const open = (mode: string) => puzzleAuthorPlay({ mode, puzzle })
  const card = (board: ReturnType<typeof open>) =>
    board.view.servers.find(s => s.id === 'remote1')!.root[0].id
  assert.equal(card(open('edit')), 'offworld_office')
  for (const mode of ['preview', 'record']) {
    const seat = open(mode)
    assert.equal(card(seat), undefined)
    assert.equal(seat.view.corp.deckOrder, undefined)
    assert.equal(seat.view.runner.deckOrder, undefined)
  }
  assert.throws(() => puzzleAuthorPlay({ mode: 'preview', puzzle, action: { key: 'hold' } }))
})

test('Resuming a long draft gives each solver the same full log as playing through the solution', () => {
  for (const id of ['incubation', 'after-hours']) {
    const puzzle = findPuzzle(id)!
    const request = { mode: 'record', puzzle }
    const { view, log } = puzzleAuthorPlay({ ...request, includeLog: true })
    assert.ok(log && log.length > view.log.length)
    assert.equal(log.length, view.logCount)
    assert.deepEqual(log, collectLog(puzzleSolution(puzzle).views, true))
    assert.equal(puzzleAuthorPlay(request).log, undefined)
  }
})

test('Continuing a draft preserves an earlier Corp rez and uses current timing for the next run', () => {
  const puzzle = structuredClone(findPuzzle('cover-charge')!)
  delete puzzle.solutionVersion
  puzzle.clicks = 4
  puzzle.servers![0].root!.push('mavirus')
  puzzle.corp.credits = 3
  const secondRun = puzzle.moves.slice(3)
  // The Runner declined after the rez. With current timing the rez would
  // instead interrupt that answer, leaving the first run in progress.
  puzzle.moves = [...puzzle.moves.slice(0, 5), {
    kind: 'choice', actor: 'runner', source: { id: 'manegarm_skunkworks' }, purpose: 'mode', mode: 'end',
  }]
  assert.equal(migrateSolution(puzzle, true), puzzle)
  const mode = 'record'
  let board = puzzleAuthorPlay({ mode, puzzle })
  assert.equal(board.view.phase, 'action')
  for (const move of secondRun) {
    const { action } = puzzleChoice(board.view, move, puzzle.id)
    board = puzzleAuthorPlay({ mode, puzzle, moves: board.moves, action: { key: action.key } })
    assert.ok(!board.error)
    if (move.kind === 'approach') assert.equal(board.view.earlyChoice?.id, 'manegarm_skunkworks')
  }
  assert.ok(board.verified)
  assert.deepEqual(board.moves, [...puzzle.moves,
    { ...secondRun[0], resumeTiming: currentSolutionVersion }, ...secondRun.slice(1)])
  const published = checkPuzzle({ ...puzzle, moves: board.moves })
  assert.equal(puzzleSolution(published).views.at(-1)?.winner, 'runner')
  published.moves[6].resumeTiming = currentSolutionVersion + 1
  assert.throws(() => validateDraft(published), /Invalid puzzle/)
})

test('A resumed install uses Smart payment immediately while an older recorded upgrade keeps its automatic spend', () => {
  const puzzle = sample('runner', s => s)
  puzzle.solutionVersion = 7
  puzzle.clicks = 3
  puzzle.runner.hand = ['the_twinning']
  puzzle.runner.credits = 3
  puzzle.rig = [{ id: 'paladin_poemu', counters: { credit: 3 } }]
  const mode = 'record'
  const moves = [{ kind: 'credit', actor: 'runner' }] as const
  const { view } = puzzleAuthorPlay({ mode, puzzle, moves })
  const install = view.actions.find(a => a.id === 'the_twinning')!
  const split = puzzleAuthorPlay({ mode, puzzle, moves, action: { key: install.key } })
  assert.deepEqual(split.moves.slice(0, -1), moves)
  const recorded = split.moves.at(-1)!
  assert.equal(recorded.resumeTiming, currentSolutionVersion)
  assert.equal(split.view.funding?.cost, 3)
  assert.deepEqual(puzzleAuthorPlay({ mode, puzzle, moves: split.moves }).view, split.view)

  const previous = puzzleAuthorPlay({ mode, puzzle, moves: [...moves, { ...recorded, resumeTiming: 9 }] })
  assert(!previous.error)
  assert(!previous.view.funding)
  assert.equal(previous.view.rig.find(p => p.id === 'paladin_poemu')!.counters!.credit, 0)
  assert.equal(previous.view.runner.credits, 4)
})

test('Recorded timing opens the same extra windows after seeking, verifying and watching the solution', () => {
  const puzzle = sample('runner', s => s)
  const mode = 'record'
  let board = puzzleAuthorPlay({ puzzle, mode })
  function record(key: string) {
    board = puzzleAuthorPlay({ puzzle, mode, moves: board.moves, action: { key } })
    assert(!board.error)
  }
  function choose(kind: string) {
    const option = puzzleOptions(board.view).find(({ move }) =>
      move.kind === kind && (move.kind !== 'run' || move.server === 'remote1'))
    assert(option, kind)
    record(option.action.key)
  }
  record('stop/initiation/always')
  record('windows')
  assert(board.view.manualWindows)
  record('windows')
  record('hold')
  assert(board.view.holding)
  record('hold')
  choose('pass')
  choose('run')
  assert.equal(board.view.window, 'initiation')
  const paused = board
  // Smart skips this early boost. The recorded window must let the
  // solver use the ability and spend the credits before encountering ice.
  choose('ability')
  assert(board.view.runner.credits < paused.view.runner.credits)
  for (const kind of ['pass', 'break', 'approach', 'steal']) choose(kind)
  assert(board.verified)
  const saved = checkPuzzle({ ...puzzle, moves: board.moves })
  assert.deepEqual(puzzleAuthorPlay({ puzzle: saved, mode, moves: paused.moves }).view, paused.view)
  const tape = restorePlayback(playbackTape(puzzleSolution(saved)))
  assert(tape.decisions[1].includes('Run begins · Always'))
  assert(tape.decisions[2].includes('Stop at all windows · On'))
  assert(tape.decisions[5].includes('Pause next · Off'))
  assert.equal(tape.views.at(-1)?.winner, 'runner')
  // An authored line can't alter a player's starting preferences.
  assert.deepEqual(puzzleAuthorPlay({ puzzle: saved, mode: 'preview' }).view.stops, {})
})

test('A solution can raise the credits for Manegarm from the question itself and replay the winning payment', () => {
  const puzzle = blank('runner', s => s)
  puzzle.runner.credits = 2
  puzzle.clicks = 1
  puzzle.rig = ['no_free_lunch']
  puzzle.servers = [{ id: 'remote1', root: [{ id: 'manegarm_skunkworks', rezzed: true }, 'offworld_office'] }]
  const mode = 'record'
  let board = puzzleAuthorPlay({ mode, puzzle })
  function choose(kind: string, option?: string) {
    const found = puzzleOptions(board.view).find(({ move }) =>
      move.kind === kind && (!option || (move.kind === 'run' ? move.server : 'mode' in move && move.mode) === option))
    assert(found, kind)
    board = puzzleAuthorPlay({ mode, puzzle, moves: board.moves, action: { key: found.action.key } })
    assert(!board.error)
  }
  choose('run', 'remote1')
  choose('approach')
  assert.equal(board.view.earlyChoice?.id, 'manegarm_skunkworks')
  assert(!board.view.actions.some(a => a.mode === 'pay'))
  choose('ability', 'gain')
  assert.equal(board.view.runner.credits, 5)
  choose('choice', 'pay')
  assert.equal(board.view.runner.credits, 0)
  const hidden = board.view.servers.find(s => s.id === 'remote1')!.root.find(f => !f.id)!
  const access = board.view.actions.find(a => a.card === hidden.uid)!
  board = puzzleAuthorPlay({ mode, puzzle, moves: board.moves, action: { key: access.key } })
  choose('steal')
  assert(board.verified)
  const saved = validateDraft({ ...puzzle, moves: board.moves })
  assert.equal(restorePlayback(playbackTape(puzzleSolution(saved))).views.at(-1)?.winner, 'runner')
})

test('A solution can request a manual split, seek back to it and replay it without changing solver defaults', () => {
  const puzzle = sample('runner', s => s)
  puzzle.runner.hand = ['buzzsaw']
  puzzle.runner.credits = 4
  puzzle.rig = [{ id: 'paladin_poemu', counters: { credit: 3 } }]
  puzzle.servers = [{ id: 'remote1', root: ['offworld_office'] }]
  const mode = 'record'
  let board = puzzleAuthorPlay({ puzzle, mode, action: { key: 'funding' } })
  assert(board.view.manualFunding)
  const install = board.view.actions.find(a => a.id === 'buzzsaw')!
  const split = puzzleAuthorPlay({ puzzle, mode, moves: board.moves, action: { key: install.key } })
  const source = split.view.funding!.sources[0].uid!
  const pay = split.view.actions.find(a => a.mode === 0)!
  board = puzzleAuthorPlay({ puzzle, mode, moves: split.moves, action: {
    key: pay.key, plan: { fundingPlan: [{ source, amount: 0 }, { source: 'pool', amount: 4 }] },
  } })
  assert.equal(board.view.runner.credits, 0)
  assert.equal(board.view.rig.find(p => p.uid === source)?.counters?.credit, 3)
  board = puzzleAuthorPlay({ puzzle, mode, moves: board.moves, action: { key: 'funding' } })
  assert(!board.view.manualFunding)
  for (const kind of ['run', 'approach', 'steal']) {
    const option = puzzleOptions(board.view).find(({ move }) =>
      move.kind === kind && (move.kind !== 'run' || move.server === 'remote1'))
    assert(option, kind)
    board = puzzleAuthorPlay({ puzzle, mode, moves: board.moves, action: { key: option.action.key } })
  }
  assert(board.verified)
  const saved = checkPuzzle(JSON.parse(JSON.stringify({ ...puzzle, moves: board.moves })))
  assert.deepEqual(puzzleAuthorPlay({ puzzle: saved, mode, moves: split.moves }).view, split.view)
  const replay = restorePlayback(playbackTape(puzzleSolution(saved)))
  assert(replay.decisions[1].includes('Choose credit sources manually · On'))
  assert(replay.decisions[4].includes('Choose credit sources manually · Off'))
  assert.equal(replay.views.at(-1)?.winner, 'runner')
  assert(!puzzleAuthorPlay({ puzzle: saved, mode: 'preview' }).view.manualFunding)
})

test('Recording permits only solver pauses that actually change the current settings', () => {
  const puzzle = sample('corp', s => s)
  const mode = 'record'
  for (const key of ['windows', 'funding']) {
    const paused = puzzleAuthorPlay({ puzzle, mode, action: { key } })
    assert(key === 'windows' ? paused.view.manualWindows : paused.view.manualFunding)
    const first = paused.moves[0]
    for (const moves of [[{ ...first, actor: 'runner' }], [first, first]]) {
      const invalid = puzzleAuthorPlay({ mode, puzzle, moves })
      assert(invalid.error)
      assert.equal(invalid.validCount, moves.length - 1)
    }
  }
  for (const key of ['stop/response/invalid', 'stop/constructor/pass', 'concede'])
    assert.throws(() => puzzleAuthorPlay({ mode, puzzle, action: { key } }))
  assert.throws(() => puzzleAuthorPlay({ mode, puzzle, action: { key: 'hold', plan: { trashInstalled: [] } } }))
})

test('Recording preserves portable copy references, split payments and intervening Architect turns', () => {
  for (const id of ['pocket-change', 'service-entrance', 'double-exposure']) {
    const { moves, ...puzzle } = structuredClone(findPuzzle(id)!)
    const payment = moves.find(m => m.kind === 'pay')
    if (payment) {
      payment.credits = 2
      payment.remaining = [{ account: 'pool', credits: 1 }]
    }
    let board = puzzleAuthorPlay({ puzzle, mode: 'record' })
    for (const move of moves) {
      const { action, plan } = puzzleChoice(board.view, move, id)
      board = puzzleAuthorPlay({ puzzle, mode: 'record', moves: board.moves, action: { key: action.key, plan } })
      assert(!board.error)
    }
    assert(board.verified)
    assert.deepEqual(board.moves, moves)
    checkPuzzle({ ...puzzle, moves: board.moves })
  }
})

test('Ob can find either copy in R&D after Extract trashes rezzed ice', () => {
  const puzzle = sample('corp', s => s)
  const identity = 'ob_superheavy_logistics_extract_export_excel'
  puzzle.corp = { identity, hand: ['extract'], deck: ['mavirus', 'afshar', 'mavirus'], credits: 3 }
  puzzle.servers![0].ice = ['winchester']
  puzzle.clicks = 2
  const open = { puzzle, mode: 'record' }
  const search = puzzleAuthorPlay({ ...open, moves: [
    { kind: 'play', actor: 'corp', card: { id: 'extract' }, credits: 3 },
    { kind: 'select', actor: 'corp', purpose: 'trash', targets: [{ id: 'winchester' }] },
    { kind: 'choice', actor: 'corp', source: { id: identity }, answer: true },
  ] })
  const copies = search.view.actions.filter(a => a.id === 'mavirus')
  assert.equal(copies.length, 2)
  for (const [i, copy] of copies.entries()) {
    let board = puzzleAuthorPlay({ ...open, moves: search.moves, action: { key: copy.key } })
    assert(!board.error)
    const pick = board.moves.at(-1)!
    assert.equal(pick.kind, 'install')
    assert.deepEqual(pick.card, { id: 'mavirus', uid: 'pick.' + (i + 1) })
    const reordered = { ...search.view, actions: [...search.view.actions].reverse() }
    assert.equal(puzzleChoice(reordered, pick, 'Search').action.key, copy.key)
    const key = board.view.actions.find(a => a.server === 'rd')!.key
    board = puzzleAuthorPlay({ ...open, moves: board.moves, action: { key } })
    assert(board.view.servers.find(s => s.id === 'rd')!.root.some(c => c.id === 'mavirus' && c.rezzed))
    for (const kind of ['advance', 'score']) {
      const key = board.view.actions.find(a => a.kind === kind && a.id === 'offworld_office')!.key
      board = puzzleAuthorPlay({ ...open, moves: board.moves, action: { key } })
    }
    assert(board.verified)
    const saved = checkPuzzle({ ...puzzle, id: 'another-search-seed', moves: board.moves })
    const tape = restorePlayback(playbackTape(puzzleSolution(saved)))
    assert.equal(tape.views.at(-1)?.winner, 'corp')
    const found = tape.moves!.find(m => m.kind === 'install')!
    assert.equal(found.kind, 'install')
    assert.deepEqual(found.card, { id: 'mavirus' })
  }
})

test('Ob records which trashed card sets the rez cost after Mutually Assured Destruction', () => {
  const puzzle = sample('corp', s => s)
  const identity = 'ob_superheavy_logistics_extract_export_excel'
  puzzle.corp = { identity, hand: ['mutually_assured_destruction'], deck: ['mavirus', 'diviner'], credits: 8 }
  puzzle.servers![0].ice = ['winchester', 'afshar', 'winchester']
  puzzle.clicks = 4
  const open = { puzzle, mode: 'record' }
  const play = puzzleAuthorPlay({ ...open, moves: [
    { kind: 'play', actor: 'corp', card: { id: 'mutually_assured_destruction' }, clicks: 3, credits: 4 },
  ] })
  const pickKeys = play.view.actions.filter(a => a.id === 'winchester' || a.id === 'afshar').map(a => a.key)
  const order = puzzleAuthorPlay({ ...open, moves: play.moves, action: { key: pickKeys[0], plan: { pickKeys } } })
  assert.equal(order.view.actions.length, 3)
  for (const { action, move } of puzzleOptions(order.view)) {
    assert(move.kind === 'ability' && move.target && 'id' in move.target)
    const replacement = move.target.id === 'winchester' ? 'mavirus' : 'diviner'
    let board = puzzleAuthorPlay({ ...open, moves: order.moves, action: { key: action.key } })
    assert(!board.error)
    assert.deepEqual(board.moves.at(-1), move)
    for (const pick of ['yes', replacement, 'rd', 'advance', 'score']) {
      const next = board.view.actions.find(a => pick === 'yes' ? a.answer === true :
        a.id === pick || a.server === pick || a.kind === pick)
      assert(next, pick)
      board = puzzleAuthorPlay({ ...open, moves: board.moves, action: { key: next.key } })
      assert(!board.error)
    }
    assert(board.verified)
    const saved = checkPuzzle({ ...puzzle, id: 'trash-order', moves: board.moves })
    const end = restorePlayback(playbackTape(puzzleSolution(saved))).views.at(-1)!
    assert.equal(end.runner.tags, 3)
    const rd = end.servers.find(s => s.id === 'rd')!
    assert([...rd.ice, ...rd.root].some(c => c.id === replacement && c.rezzed))
  }
})

test('Cataloguer records a complete R&D order with duplicate prints and no private copy handles', () => {
  const puzzle = blank('runner', s => s)
  puzzle.rig = [{ id: 'cataloguer', counters: { power: 2 } }]
  puzzle.corp.deck = ['hedge_fund', 'offworld_office', 'hedge_fund', 'tithe']
  const open = { puzzle, mode: 'record' }
  const arrange = puzzleAuthorPlay({ ...open, moves: [
    { kind: 'run', actor: 'runner', server: 'rd' },
    { kind: 'approach', actor: 'runner', server: 'rd' },
    { kind: 'choice', actor: 'runner', source: { id: 'cataloguer' }, answer: true },
  ] })
  assert(arrange.view.actions.every(a => !a.card))
  const pickKeys = [2, 3, 4, 1].map(n => arrange.view.actions.find(a => a.deckPosition === n)!.key)
  const repeated = puzzleAuthorPlay({ ...open, moves: arrange.moves,
    action: { key: pickKeys[0], plan: { pickKeys: [...pickKeys.slice(0, 3), pickKeys[1]] } } })
  assert(repeated.error)
  assert.deepEqual(repeated.moves, arrange.moves)
  let board = puzzleAuthorPlay({ ...open, moves: arrange.moves, action: { key: pickKeys[0], plan: { pickKeys } } })
  assert(!board.error)
  // The fourth card is the only one left. The engine places it automatically.
  assert.deepEqual(board.moves.slice(arrange.moves.length).map(m => m.kind === 'select' && m.targets[0]), [
    { id: 'offworld_office' }, { id: 'hedge_fund', uid: 'top.3' }, { id: 'tithe' },
  ])
  for (const kind of ['ability', 'steal']) {
    const key = puzzleOptions(board.view).find(o => o.move.kind === kind)!.action.key
    board = puzzleAuthorPlay({ ...open, moves: board.moves, action: { key } })
  }
  assert(board.verified)
  const saved = validateDraft({ ...puzzle, moves: board.moves })
  const tape = restorePlayback(playbackTape(puzzleSolution(saved)))
  assert.equal(tape.views.at(-1)?.winner, 'runner')
  assert.deepEqual(tape.moves!.flatMap(m => m.kind === 'select' ? m.targets : []), [
    { id: 'offworld_office' }, { id: 'hedge_fund' }, { id: 'tithe' },
  ])
  assert(tape.views.every(v => !v.corp.deckOrder))
})

test('Verification allows optional player notes while the official catalog still requires two hints and an explanation', () => {
  const { hints, insight, ...position } = findPuzzle('pocket-change')!
  const empty = validateDraft(position)
  assert.deepEqual(empty.hints, ['', ''])
  assert.equal(empty.insight, '')
  for (const notes of [{}, { hints: [], insight }, { hints: [hints[0]] }, { hints: ['', hints[1]], insight }, { hints }]) {
    const puzzle = { ...position, ...notes }
    const recorded = puzzleAuthorPlay({ mode: 'record', puzzle })
    assert(recorded.verified)
    assert.deepEqual(recorded.moves, position.moves)
    assert.throws(() => checkPuzzle(puzzle), /Invalid (hint|insight)/)
  }
})

test('A missing title, invalid intel or stale recording prevents verification', () => {
  const p = sample('corp', s => s)
  const moves = [
    { actor: 'corp', kind: 'advance', card: { id: 'offworld_office' }, credits: 1 },
    { actor: 'corp', kind: 'score', card: { id: 'offworld_office' } },
  ]
  const run = (puzzle: unknown) => puzzleAuthorPlay({ mode: 'record', puzzle, moves })
  assert(run(p).verified)
  const stale = run({ ...p, corp: { ...p.corp, credits: 0 } })
  assert.equal(stale.validCount, 0)
  assert.deepEqual(stale.moves, moves)
  assert(!stale.verified && stale.error)
  for (const missing of [{ title: ' ' }, { intel: [' '] }, { intel: [{ zone: 'hq', start: 5 }] }]) {
    const draft = validateDraft({ ...p, moves, ...missing })
    const incomplete = run(draft)
    assert.equal(incomplete.validCount, moves.length)
    assert.equal(incomplete.view.winner, 'corp')
    assert(!incomplete.verified && incomplete.error)
    assert.throws(() => checkPuzzle(draft))
  }
})

test('The browser cannot inject arbitrary state, scripts or oversized positions', () => {
  const p = sample('runner', s => s)
  for (const unsafe of [
    { hints: ['a', 'b', 'c'] }, { hints: [null] }, { hints: ['\u0000'] }, { insight: 'x'.repeat(2001) },
    { art: heistCards[0].id },
    { flags: { other: 1 } }, { rig: [{ id: 'cleaver', counters: { constructor: 2 } }] },
    { replies: [{}] }, { servers: [{ id: 'hq', root: ['offworld_office'] }] },
    { runner: { ...p.runner, deck: Array(100).fill('cleaver'), hand: Array(100).fill('unity') } },
    { rig: Array(30).fill('cleaver'), servers: [{ id: 'hq', ice: Array(21).fill('maskirovka') }] },
  ]) assert.throws(() => validateDraft({ ...p, ...unsafe }), /Invalid puzzle/)
})

test('A partial break replays only the chosen rows with the same breaker copy and price', () => {
  const puzzle = sample('runner', s => s)
  puzzle.rig!.push('cleaver')
  const mode = 'record'
  let r = puzzleAuthorPlay({ puzzle, mode, moves: [{ kind: 'run', actor: 'runner', server: 'remote1' }] })
  const a = r.view.actions.filter(a => a.breakQuote).at(-1)!
  r = puzzleAuthorPlay({ puzzle, mode, moves: r.moves,
    action: { key: a.key, plan: { breakPlan: { ice: a.breakQuote!.ice, subs: [1] } } },
  })
  const move = r.moves[1]
  assert.equal(move.kind, 'break')
  assert.deepEqual(move.breaker, { id: 'cleaver', uid: 'rig.3' })
  assert.deepEqual(move.subroutines, [1])
  assert.deepEqual(r.view.servers.find(s => s.id === 'remote1')!.ice[0].subs!.map(s => !!s.broken), [false, true])
  for (const bad of [{ credits: 0 }, { subroutines: [1, 1] }, { subroutines: [2] }]) {
    const changed = puzzleAuthorPlay({ puzzle, mode, moves: [r.moves[0], { ...move, ...bad }] })
    assert.equal(changed.validCount, 1)
    assert(changed.error)
  }
  for (const kind of ['auto-pump-and-break', 'continue', 'steal']) {
    const a = r.view.actions.find(a => a.dynamic === kind || a.kind === kind || a.access === kind)!
    r = puzzleAuthorPlay({ puzzle, mode, moves: r.moves, action: { key: a.key } })
  }
  assert(r.verified)
  checkPuzzle({ ...puzzle, id: 'another-seed', moves: r.moves })
})

test('A solution records optional program trashes with distinct copies and reopens the same install', () => {
  const puzzle = sample('runner', s => s)
  puzzle.rig = ['cleaver', 'unity', 'unity']
  puzzle.runner.hand = ['rezeki']
  const open = { mode: 'record', puzzle }
  const install = puzzleAuthorPlay(open).view.actions.find(a => a.id === 'rezeki')!
  const target = install.programTargets![2]
  const review = puzzleAuthorPlay({ ...open, action: { key: install.key, plan: { reviewPrograms: target } } })
  assert.equal(review.view.programInstall?.target, target)
  const [first, , third] = review.view.actions
  const completed = puzzleAuthorPlay({ ...open, moves: review.moves,
    action: { key: first.key, plan: { trashInstalled: [first.card, third.card] } } })
  assert(!completed.error)
  assert.equal(completed.view.runner.memory, 2)
  assert.deepEqual(completed.view.rig.map(q => q.id), ['unity', 'rezeki'])
  assert.deepEqual(puzzleAuthorPlay({ ...open, moves: completed.moves }).view, completed.view)
})

test('A puzzle solution can turn on program install reviews without pausing at unrelated windows', () => {
  const puzzle = sample('runner', s => s)
  puzzle.rig = ['cleaver']
  puzzle.runner.hand = ['rezeki']
  const open = { mode: 'record', puzzle }
  const start = puzzleAuthorPlay({ ...open, action: { key: 'stop/program-install/always' } })
  assert.deepEqual(start.moves, [{ actor: 'runner', kind: 'timing', window: 'program-install', policy: 'always' }])
  const key = start.view.actions.find(a => a.id === 'rezeki')!.key
  const review = puzzleAuthorPlay({ ...open, moves: start.moves, action: { key } })
  assert(review.view.programInstall)
  assert.deepEqual(puzzleAuthorPlay({ ...open, moves: review.moves }).view, review.view)
  assert(!puzzleAuthorPlay({ ...open, mode: 'preview', moves: review.moves }).view.stops?.['program-install'])
})

test('An optional paid subroutine selection survives an authored puzzle replay', () => {
  const puzzle = sample('runner', s => s)
  puzzle.runner.credits = 20
  puzzle.rig = ['corroder', 'e3_feedback_implants']
  puzzle.servers!.find(s => s.id === 'remote1')!.ice = ['endless_eula']
  const mode = 'record'
  let r = puzzleAuthorPlay({ puzzle, mode, moves: [{ kind: 'run', actor: 'runner', server: 'remote1' }] })
  for (const row of [0, 4]) {
    const action = r.view.actions.find(a => row === 0 ? a.breakQuote && a.id === 'corroder' : a.paidSub)!
    r = puzzleAuthorPlay({ puzzle, mode, moves: r.moves, action: {
      key: action.key, plan: { breakPlan: { ice: r.view.run!.ice!, subs: [row] } },
    } })
  }
  const replay = puzzleAuthorPlay({ puzzle, mode, moves: r.moves })
  assert.equal(replay.validCount, 3)
  assert.equal(replay.view.runner.credits, 18)
  const rows = replay.view.servers.find(s => s.id === 'remote1')!.ice[0].subs!
  assert.deepEqual(rows.flatMap((s, i) => s.broken ? [i] : []), [0, 4])
})
