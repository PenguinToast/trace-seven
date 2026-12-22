import { ruleIndex } from '../../engine/ruleIndex.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { boardMoves } from '../../boardMoves.ts'
import type { Match as Game } from '../../engine.ts'
import type { Decision } from '../../engine/api.ts'
import { eSub, grantSub } from '../../engine/cards/shared/ice.ts'
import { answerQuestion } from '../../engine/effects.ts'
import { english } from '../../engine/messages.ts'
import { checkPlayable } from '../../engine/interruption.ts'
import { EncounterRow } from '../../engine/encounterSubs.ts'
import { createRun } from '../../engine/state.ts'
import { packBoard, playbackWriter, restorePlayback, visibleMove } from '../../engine/playback.ts'
import { playedMove } from '../../engine/playbackMove.ts'
import { archiveStep, expandArchive, offerFingerprint, readStored, verifyPosition } from '../../server/boardStorage.ts'
import { findPuzzle } from '../../puzzles/index.ts'
import { puzzleDecks } from '../../puzzles/setup.ts'
import type { Match } from '../../server/model.ts'
import { registry } from '../../engine/api.ts'
import { deal, restorePosition, restoreGame } from '../../server/recording.ts'
import { add, install, live, scored, start, step } from '../rulings/corpRulingsHelpers.ts'

const table: Match = {
  id: 'abilities', title: 'Printed rules', seed: 'rules', version: 'test', at: 0,
  head: 0, revision: 0, branch: 0, shares: [], votes: [], memory: {},
  seats: {
    corp: { owner: 'c', name: 'Corp', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'r', name: 'Runner', ready: true, deck: decks['starter-runner'] },
  },
}

function resume(game: Game) {
  const { bytes } = archiveStep({ frame: game.frame(false), menu: game.menu() }, { kind: 'opening' }, 0, undefined, game)
  const base = expandArchive(readStored(bytes), 0)
  assert.doesNotMatch(JSON.stringify(base.state.engine), /"\$rule"|"subset"/)
  const restored = restorePosition(base, table)
  assert.deepEqual(restored.menu(), game.menu())
  return restored
}

test('An older encounter order keeps its keys. A direct confirmation can skip the remaining bypasses after recovery.', () => {
  let game = deal(table)
  live(game, 'palisade', 'rd')
  install(game, 'malandragem').counters.power = 1
  for (let i = 0; i < 2; i++) install(game, 'malandragem')
  install(game, 'cleaver')
  game.active = 'runner'
  start(game)
  game.apply('runner', game.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
  delete game.run!.flags.reactionShortcuts
  const frame = game.frame(false)
  assert.equal(frame.runner.actions.pop()!.mode, 'skip-encounter')
  const menu = game.menu().slice(0, -1)
  const { bytes } = archiveStep({ frame, menu, build: 'older-encounter' }, { kind: 'opening' }, 0, undefined, game)
  game = restoreGame(table, [{ rev: 0, parent: -1, side: 'runner', frame: bytes }]).game
  assert.deepEqual(game.project('runner').actions, frame.runner.actions)
  game.apply('runner', frame.runner.actions[0].key)
  assert.ok(!game.project('runner').actions.some(a => a.mode === 'skip-encounter'))
  game.apply('runner', game.project('runner').actions.find(a => a.mode === 'decline')!.key)
  const before = game.project('runner')
  assert.equal(before.focus?.id, 'malandragem')
  const skip = before.actions.find(a => a.mode === 'skip-encounter')!
  const writer = playbackWriter({ version: table.version, perspective: 'runner', branch: 0 })
  writer.append({ kind: 'opening' }, () => packBoard(before))
  const restored = resume(game)
  for (const g of [game, restored]) g.apply('runner', skip.key)
  const after = restored.project('runner')
  assert.deepEqual(after.actions, game.project('runner').actions)
  assert.equal(after.phase, 'encounter-ice')
  writer.append(playedMove(before, skip.key), () => packBoard(after))
  assert.match(restorePlayback(JSON.parse(JSON.stringify(writer.tape))).decisions[1], /Skip Malandragem this encounter/)
})

test('An older Archives picker keeps its keys. A later hosting decline survives recovery and private replay.', () => {
  let game = deal(table)
  Object.assign(game, { cardPoolVersion: 9 })
  start(game)
  for (const kind of ['credit', 'credit', 'credit', 'end-turn']) step(game, kind)
  step(game, 'select', game.corp.hand.find(p => p.id === 'offworld_office'))
  install(game, 'cupellation')
  const first = add(game, 'hedge_fund', 'discard')
  add(game, 'hedge_fund', 'discard')
  add(game, 'mavirus', 'discard')
  game.apply('runner', game.project('runner').actions.find(a => a.kind === 'run' && a.server === 'archives')!.key)
  step(game, 'continue')

  // An old build stored the same order without the new shortcut.
  delete game.run!.flags.archivesShortcuts
  const frame = game.frame(false)
  delete frame.runner.archivesQuote
  for (const a of frame.runner.actions) delete a.archives
  assert.equal(frame.runner.actions.pop()!.mode, 'skip-faceup')
  const menu = game.menu().slice(0, -1)
  const { bytes } = archiveStep({ frame, menu, build: 'older-archives' }, { kind: 'opening' }, 0, undefined, game)
  game = restoreGame(table, [{ rev: 0, parent: -1, side: 'runner', frame: bytes }]).game
  assert.deepEqual(game.project('runner').actions, frame.runner.actions)
  game.apply('runner', frame.runner.actions.find(a => a.card === first.uid)!.key)
  const access = game.project('runner').actions
  assert.deepEqual(access.map(a => a.access), ['leave', 'ability'])
  game = resume(game)
  game.apply('runner', access[0].key)

  const before = game.project('runner')
  const skip = before.actions.find(a => a.mode === 'skip-faceup')!
  const move = playedMove(before, skip.key)
  const writer = playbackWriter({ version: table.version, perspective: 'runner', branch: 0 })
  writer.append({ kind: 'opening' }, () => packBoard(before))
  const restored = resume(game)
  for (const g of [game, restored]) g.apply('runner', skip.key)
  const after = game.project('runner')
  assert.deepEqual(restored.project('runner').actions, after.actions)
  assert.deepEqual(after.actions.map(a => a.id), ['mavirus', 'offworld_office'])
  writer.append(move, () => packBoard(after))
  assert.match(restorePlayback(JSON.parse(JSON.stringify(writer.tape))).decisions[1], /Skip Cupellation on faceup discards this breach/)
  assert.deepEqual(visibleMove(move, 'corp'), { kind: 'private', actor: 'runner' })

  for (const g of [game, resume(restored)]) {
    g.apply('runner', after.actions[0].key)
    const steal = g.project('runner').actions.find(a => a.access === 'steal')!
    g.apply('runner', steal.key)
    assert.equal(g.runner.points, 2)
    assert.equal(g.project('runner').phase, 'action')
  }
})

test('Archives prices protect the whole plan independently of individual access keys', () => {
  const game = deal(table)
  start(game)
  for (const kind of ['credit', 'credit', 'credit', 'end-turn']) step(game, kind)
  step(game, 'select', game.corp.hand.find(p => p.id === 'offworld_office'))
  install(game, 'cupellation')
  install(game, 'heliamphora')
  const selected = add(game, 'hedge_fund', 'discard')
  const other = add(game, 'ice_wall', 'discard')
  game.apply('runner', game.project('runner').actions.find(a => a.kind === 'run' && a.server === 'archives')!.key)
  step(game, 'continue')
  const before = game.project('runner')
  const quote = before.archivesQuote!
  assert.ok(quote)
  assert.equal(game.project('corp').archivesQuote, undefined)
  assert.ok(!('archivesQuote' in packBoard(before)))
  const fingerprint = offerFingerprint(before, game.menu())
  const key = before.actions.find(a => a.card === selected.uid)!.key
  const { options }: Decision = Reflect.get(game, 'current')
  const tools = options.find(o => o.card === other.uid)!.archives!.tools
  options.reverse()
  tools.reverse()
  assert.equal(game.archivesQuote(), quote)
  options.reverse()
  tools.reverse()
  tools[0].price++
  assert.throws(() => boardMoves(game, key, { archives: { quote, picks: [{ key }] } }).next())
  const updated = game.project('runner')
  assert.equal(offerFingerprint(updated, game.menu()), fingerprint)
  assert.deepEqual(updated.actions.map(a => a.key), before.actions.map(a => a.key))
  tools[0].price--
  game.apply('runner', key)
  assert.ok(game.project('runner').actions.length)
})

test('A saved Cupellation-only picker gains the Heliamphora shortcut on its next decision', () => {
  let game = deal(table)
  start(game)
  for (const kind of ['credit', 'credit', 'credit', 'end-turn']) step(game, kind)
  step(game, 'select', game.corp.hand.find(p => p.id === 'offworld_office'))
  install(game, 'cupellation')
  install(game, 'heliamphora')
  add(game, 'hedge_fund', 'discard')
  add(game, 'hedge_fund', 'discard')
  game.apply('runner', game.project('runner').actions.find(a => a.kind === 'run' && a.server === 'archives')!.key)
  step(game, 'continue')

  game.run!.flags.archivesShortcuts = 1
  const frame = game.frame(false)
  delete frame.runner.archivesQuote
  for (const a of frame.runner.actions) delete a.archives
  assert.equal(frame.runner.actions.pop()!.accessSource, 'heliamphora')
  const menu = game.menu().slice(0, -1)
  const { bytes } = archiveStep({ frame, menu, build: 'cupellation-only' }, { kind: 'opening' }, 0, undefined, game)
  game = restoreGame(table, [{ rev: 0, parent: -1, side: 'runner', frame: bytes }]).game
  assert.deepEqual(game.project('runner').actions, frame.runner.actions)
  game.apply('runner', frame.runner.actions.find(a => a.accessSource === 'cupellation')!.key)
  const skip = game.project('runner').actions.find(a => a.mode === 'skip-faceup')!
  assert.equal(skip.accessSource, 'heliamphora')
  game = resume(game)
  game.apply('runner', skip.key)
  game = resume(game)
  game.apply('runner', game.project('runner').actions.find(a => a.access === 'steal')!.key)
  assert.equal(game.runner.points, 2)
  assert.equal(game.project('runner').phase, 'action')
})

test('two copies of a variable instruction remain independently breakable alongside a granted subroutine', () => {
  const game = deal(table)
  const ice = live(game, 'envelopment', 'rd')
  const breaker = install(game, 'cleaver')
  game.active = 'runner'
  game.run = createRun('rd', { ice, phase: 'encounter-ice', position: 1 })
  game.run.subs = game.subs(ice).map(s => new EncounterRow(s))
  grantSub(game, ice, eSub)
  const first = game.breakSubs(breaker, 2).next()
  assert.ok(!first.done)
  const second = answerQuestion(first.value, 1)
  assert.ok(!second.done)
  Reflect.set(game, 'current', second.value)
  game.transcript.endStep()

  const restored = resume(game)
  const { subs, gainedSubs } = restored.run!
  assert.equal((subs[0] as EncounterRow).instruction, (subs[1] as EncounterRow).instruction)
  assert.equal(subs[0].broken, false)
  assert.equal(subs[1].by, restored.rig[0])
  assert.equal(gainedSubs![ice.uid][0], eSub)
  assert.equal((subs.at(-1) as EncounterRow).instruction, eSub)
  const decision: Decision = Reflect.get(restored, 'current')
  const granted = decision.options.findIndex(a => a.subIndex === subs.length - 1)
  assert.ok(granted >= 0)
  const result = answerQuestion(decision, granted)
  assert.ok(result.done)
  assert.deepEqual(subs.map(s => s.broken), [false, true, false, false, false, true])
})

test('changing a Smart shortcut never skips a pending response or accepts an old key', t => {
  const game = deal(table)
  install(game, 'self_modifying_code')
  const print = registry.self_modifying_code
  const original = print.smartStop
  t.after(() => { print.smartStop = original })
  print.smartStop = () => true
  step(game, 'keep')
  step(game, 'keep')
  if (game.actingSeat === 'corp') step(game, 'continue')
  const frame = game.frame(false)
  assert.equal(frame.runner.window, 'start-window')
  const pass = frame.runner.actions.find(a => a.keepTurnPass)
  assert.ok(pass)
  const { bytes } = archiveStep({ frame, menu: game.menu(), build: 'older-timing' }, { kind: 'opening' }, 0, undefined, game)
  let calls = 0
  print.smartStop = () => { calls++; return false }
  const base = expandArchive(readStored(bytes), 0)
  for (let i = 0; i < 2; i++) assert.deepEqual(restorePosition(base, table).menu(), game.menu())
  assert.equal(calls, 0)
  const { game: restored } = restoreGame(table, [{ rev: 0, parent: -1, side: 'corp', frame: bytes }])
  assert.equal(restored.actingSeat, 'runner')
  assert.deepEqual(restored.menu(), game.menu())
  const current = restored.project('runner')
  assert.equal(current.window, frame.runner.window)
  assert.ok(!current.actions.some(a => a.keepTurnPass))
  assert.throws(() => restored.apply('runner', pass.key), /stale/)
  restored.apply('runner', current.actions.find(a => a.kind === 'continue')!.key)
  assert.equal(restored.actingSeat, 'corp')
})

test('a resumed turn-start order keeps the offered triggers and can enable another matched ability', () => {
  const game = deal(table)
  const charlotte = live(game, 'charlotte_cacador')
  live(game, 'la_costa_grid', charlotte.server)
  live(game, 'clearinghouse').counters.advancement = 2
  live(game, 'csr_campaign')
  step(game, 'keep')
  step(game, 'keep')
  while (!game.project('corp').reaction?.order) step(game, 'continue')
  // A timing change applies to future windows. The open picker must not
  // acquire Charlotte until La Costa has actually advanced it.
  game.manualWindows.corp = true
  const { base } = archiveStep({ frame: game.frame(false), menu: game.menu() }, { kind: 'opening' }, 0, undefined, game)
  const unavailable = structuredClone(base)
  const queue = unavailable.state.engine!.resolution.selection!.reactions as { list: { trigger: string }[] }
  queue.list[0].trigger = 'retired'
  assert.throws(() => restorePosition(unavailable, table), /Missing printed ability/)
  const restored = resume(game)
  const actions = () => restored.project('corp').actions
  assert.deepEqual(actions().map(a => a.id), ['la_costa_grid', 'clearinghouse', 'csr_campaign'])
  restored.apply('corp', actions()[0].key)
  restored.apply('corp', actions().find(a => a.card === charlotte.uid)!.key)
  assert.deepEqual(actions().map(a => a.id), ['charlotte_cacador', 'clearinghouse', 'csr_campaign'])
})

function opening(g: Game) {
  const { bytes } = archiveStep({ frame: g.frame(false), menu: g.menu() }, { kind: 'opening' }, 0, undefined, g)
  return expandArchive(readStored(bytes), 0)
}

function act(game: Game, command: string) {
  const side = game.actingSeat
  const actions = game.project(side).actions
  const action = actions.find(a => (a.mode === command || a.kind === command) &&
    (!a.server || a.server === 'new' || a.server === 'remote1'))
  assert.ok(action, command + ' / ' + actions.map(a => a.label))
  game.apply(side, action.key)
}

test('Bling plays and installs resume with the hosted copy after it leaves the console', () => {
  let g = deal(table)
  const ice = install(g, 'palisade', 'hq')
  install(g, 'palisade', 'rd')
  const bling = install(g, 'bling')
  const program = add(g, 'botulus', 'deck')
  const event = add(g, 'privileged_access', 'deck')
  const grip = add(g, event.id)
  g.host(bling, program)
  g.host(bling, event)
  start(g)
  for (const kind of ['credit', 'credit', 'credit', 'end-turn', 'select']) step(g, kind)

  step(g, 'play', program)
  checkPlayable(g)
  g = resume(g)
  checkPlayable(g)
  step(g, 'select', ice)
  assert.equal(g.rig.find(p => p.id === program.id)?.host?.uid, ice.uid)

  step(g, 'play', event)
  checkPlayable(g)
  g = resume(g)
  checkPlayable(g)
  assert.equal(g.run?.server, 'archives')
  step(g, 'continue')
  assert.equal(g.runner.tags, 1)
  assert.ok(g.runner.discard.some(p => p.uid === event.uid))
  assert.ok(g.runner.hand.some(p => p.uid === grip.uid))
})

test('resuming an older puzzle hides a derezzed upgrade in an open access choice', () => {
  const puzzle = 'cold-call'
  const { corp, runner } = puzzleDecks(findPuzzle(puzzle)!)
  const match = { ...table, puzzle, seats: {
    corp: { ...table.seats.corp, deck: corp }, runner: { ...table.seats.runner, deck: runner },
  } }
  const game = deal(match, findPuzzle(puzzle))
  const upgrade = game.installed('corp').find(p => p.id === 'manegarm_skunkworks')!
  upgrade.rezzed = false
  delete upgrade.marks.runnerSeen
  upgrade.faceup = true
  for (const command of ['run', 'continue', 'continue']) act(game, command)
  const frame = game.frame(false)
  const old = frame.runner.actions.find(a => a.id === upgrade.id)!
  assert.equal(old.pickPurpose, 'access')
  const { bytes } = archiveStep({ frame, menu: game.menu(), build: match.version }, { kind: 'opening' }, 0, undefined, game)
  const { game: resumed, base } = restoreGame(match, [{ rev: 0, parent: -1, side: 'runner', frame: bytes }])
  verifyPosition(base, readStored(bytes))
  assert.deepEqual(base.boards.runner.servers, frame.runner.servers)
  const view = resumed.project('runner')
  assert.equal(view.servers.flatMap(s => s.root).find(p => p.uid === upgrade.uid)!.id, undefined)
  const slot = view.actions.find(a => a.card === upgrade.uid)!
  assert.equal(slot.id, undefined)
  assert.throws(() => resumed.apply('runner', old.key), /stale/)
  resumed.apply('runner', slot.key)
  assert.equal(resumed.project('runner').focus?.id, upgrade.id)
})

test('Ob and Buffer Drive resume on either side of turn-start damage without repeating it', () => {
  const identity = 'ob_superheavy_logistics_extract_export_excel'
  for (const [id, type] of [['clearinghouse', 'meat'], ['reaper_function', 'net']]) {
    const match = { ...table, seats: {
      corp: { ...table.seats.corp, deck: { ...decks['starter-corp'], identity, cards: { [id]: 20 } } },
      runner: { ...table.seats.runner, deck: { ...decks['starter-runner'], cards: { buffer_drive: 20 } } },
    } }
    let game = deal(match)
    const click = id === 'clearinghouse' ? 'advance' : 'credit'
    for (const command of ['keep', 'keep', 'play', 'rez', click, click, 'end-turn',
      'play', 'credit', 'credit', 'credit', 'end-turn']) act(game, command)
    const yes = () => game.apply('corp', game.project('corp').actions.find(a => a.answer === true)!.key)
    game = restorePosition(opening(game), match)
    assert.equal(game.project('corp').earlyChoice?.id, id)
    assert.equal(game.project('corp').window, 'start-window')
    yes()
    const trash = opening(game)
    assert.equal(trash.state.engine!.resolution.choice.card, identity)
    game = restorePosition(trash, match)
    assert.equal(game.corp.discard.length, 1)
    assert.equal(game.runner.hand.length, 4)
    yes()
    const damage = opening(game)
    assert.equal(damage.state.engine!.resolution.choice.card, 'buffer_drive')
    game = restorePosition(damage, match)
    const hits = game.project('runner').events?.flatMap(e => e.kind === 'damage' ? [[e.source, e.type, e.amount]] : [])
    assert.deepEqual(hits, [[id, type, 2]])
    assert.equal(game.runner.discard.length, 2)
    act(game, 'select')
    assert.equal(game.decisionState().choice.choose, 'action')
    assert.equal(game.corp.discard.length, 1)
    assert.equal(game.runner.hand.length, 2)
    assert.equal(game.runner.discard.length, 1)
  }
})

test('Biawak resumes its discounted rez after Greenmail pays out and Zwicky offers a draw', () => {
  const identity = 'the_zwicky_group_invisible_hands'
  const match = { ...table, seats: { ...table.seats,
    corp: { ...table.seats.corp, deck: { ...decks['starter-corp'], identity, cards: { biawak: 20 } } },
  } }
  const game = deal(match)
  scored(game, 'greenmail')
  for (const command of ['keep', 'keep', 'play', 'credit', 'credit', 'end-turn', 'run', 'rez']) act(game, command)
  const credits = game.corp.credits
  const hand = game.corp.hand.length
  assert.equal(game.decisionState().choice.choose, 'forfeit-for-rez-discount')
  act(game, 'select')
  const draw = opening(game)
  assert.equal(draw.state.engine!.resolution.choice.card, identity)
  for (const answer of [true, false]) {
    const fork = restorePosition(draw, match)
    assert.equal(fork.corp.scored.length, 0)
    assert.equal(fork.corp.credits, credits + 4)
    assert.equal(fork.run!.ice!.rezzed, false)
    const hidden = fork.project('runner')
    assert.ok(!JSON.stringify([hidden.logMessages, hidden.boardReceipts]).includes('biawak'))
    fork.apply('corp', fork.project('corp').actions.find(a => a.answer === answer)!.key)
    const view = fork.project('runner')
    const receipt = view.boardReceipts?.findLast(r => r.kind === 'price')
    assert.ok(receipt)
    assert.equal(view.log.at(receipt.at - view.logCount! - 1), 'Corp rezzes Biawak for 4 credits')
    assert.deepEqual(receipt.parts.map(p => [english(p.label), p.amount]), [['Forfeit Greenmail', -10]])
    const settled = restorePosition(opening(fork), match)
    assert.equal(settled.run!.phase, 'encounter-ice')
    assert.equal(settled.run!.ice!.rezzed, true)
    assert.equal(settled.corp.credits, credits + 4 - (14 - 10))
    assert.equal(settled.corp.hand.length, hand + Number(answer))
  }
})

test('Humanoid Resources owns only its direct installs across a nested A Teia choice and forks', () => {
  const match = { ...table, seed: 'swap-sample', seats: {
    corp: { ...table.seats.corp, deck: { ...decks['starter-corp'], identity: 'a_teia_ip_recovery',
      cards: { humanoid_resources: 15, hedge_fund: 5 } } },
    runner: { ...table.seats.runner, deck: { ...decks['starter-runner'], cards: { cleaver: 20 } } },
  } }
  const g = deal(match)
  for (const command of ['keep', 'keep', 'play', 'decline', 'rez', 'credit', 'credit', 'end-turn',
    'credit', 'credit', 'credit', 'credit', 'end-turn', 'ability', 'select']) act(g, command)
  const base = opening(g)
  const { choice, active } = base.state.engine!.resolution
  assert.equal(choice.card, 'a_teia_ip_recovery')
  assert.deepEqual(active!.map(a => 'card' in a ? a.card : a.mechanic), ['humanoid_resources', 'trigger'])
  assert.equal(active![0].progress!.installations, 1)
  for (const count of [undefined, 0, 1.5, 3]) {
    const invalid = structuredClone(base)
    invalid.state.engine!.resolution.active![0].progress!.installations = count
    assert.throws(() => restorePosition(invalid, match), /progress|install count/)
  }
  // Each edited progress variant is valid on its own. Even a writer
  // committing a fresh checksum must reject the wrong event or parent.
  for (const progress of [{ cost: 'trash' }, { creditsGained: true }]) {
    const invalid = structuredClone(base)
    const parent = invalid.state.engine!.resolution.active![0]
    parent.progress = { subject: parent.progress!.subject, ...progress }
    assert.throws(() => restorePosition(invalid, match), /Humanoid Resources/)
    const broken = restorePosition(base, match)
    const owner = broken.decisionState().active[0]
    const { p } = owner.state as { p: unknown }
    owner.state = { g: broken, p, ...progress }
    assert.throws(() => opening(broken), /Humanoid Resources/)
  }
  const orphaned = structuredClone(base)
  orphaned.state.engine!.resolution.active!.shift()
  assert.throws(() => restorePosition(orphaned, match), /Humanoid Resources/)
  const repeated = structuredClone(base)
  repeated.state.engine!.resolution.active!.unshift(structuredClone(active![0]))
  assert.throws(() => restorePosition(repeated, match), /install count|Humanoid Resources/)
  for (const extra of [true, false]) {
    let restored = restorePosition(base, match)
    act(restored, extra ? 'select' : 'decline')
    assert.equal(restored.installed('corp').length, extra ? 2 : 1)
    assert.equal(restored.decisionState().choice.choose, 'install')
    restored = restorePosition(opening(restored), match)
    act(restored, extra ? 'decline' : 'select')
    if (!extra) act(restored, 'choice') // Install in a new remote.
    assert.equal(restored.installed('corp').length, 2)
    assert.equal(restored.decisionState().choice.choose, 'operation-from-hq')
    restored = restorePosition(opening(restored), match)
    const credits = restored.corp.credits
    act(restored, 'select')
    assert.equal(restored.corp.credits, credits + 4)
    assert.equal(restored.corp.discard.filter(p => p.id === 'hedge_fund').length, 1)
  }
})

test('a completed Red Level Clearance mode stays spent when an unresolved mode changes', t => {
  const g = deal(table)
  const op = add(g, 'red_level_clearance')
  start(g)
  step(g, 'play', op)
  act(g, 'gain-2-credits')
  const credits = g.corp.credits
  const base = opening(g)
  const invalid = structuredClone(base)
  invalid.state.engine!.resolution.selection!.taken = ['unknown-mode']
  assert.throws(() => restorePosition(invalid, table), /chosen modes/)

  const modes = registry.red_level_clearance.modes!
  const build = modes.build
  t.after(() => { modes.build = build })
  modes.build = (game, source) => {
    const choices = build(game, source)
    choices['gain-1-click'].effect = function* (game) { game.changeClicks('corp', 2, source) }
    return choices
  }
  const restored = restorePosition(base, table)
  assert.equal(restored.corp.credits, credits)
  assert.ok(!restored.project('corp').actions.some(a => a.mode === 'gain-2-credits'))
  const clicks = restored.corp.clicks
  act(restored, 'gain-1-click')
  assert.equal(restored.corp.clicks, clicks + 2)
  assert.equal(restored.corp.credits, credits)
})

test('Mitosis remembers the first install and locks exactly the selected cards on either branch', () => {
  const g = deal(table)
  const op = add(g, 'mitosis')
  const first = add(g, 'nico_campaign')
  add(g, 'clearinghouse')
  start(g)
  step(g, 'play', op)
  step(g, 'select', first)
  const base = opening(g)
  const invalid = structuredClone(base)
  const ability = invalid.state.engine!.resolution.active!.find(a => 'card' in a && a.card === 'mitosis')!
  delete ability.progress!.targets
  assert.throws(() => restorePosition(invalid, table), /progress/)
  for (const more of [false, true]) {
    const restored = restorePosition(base, table)
    act(restored, more ? 'select' : 'decline')
    const targets = restored.installed('corp')
    assert.equal(targets.length, more ? 2 : 1)
    for (const p of targets) {
      assert.equal(p.counters.advancement, 2)
      assert.equal(p.marks.noScoreRez, restored.serial)
    }
  }
})

test('a Class Act interruption owes a draw, while Sprint already moved its three cards', () => {
  const g = deal(table)
  install(g, 'the_class_act')
  g.active = 'runner'
  g.serial++
  const next = g.draw('runner', 2).next()
  assert.ok(!next.done)
  Reflect.set(g, 'current', next.value)
  g.transcript.endStep()
  const base = opening(g)
  const draw = base.state.engine!.resolution.active!.find(a => 'mechanic' in a && a.mechanic === 'draw')!
  assert.equal(draw.progress!.quantity, 2)
  const restored = restorePosition(base, table)
  const top = restored.runner.deck.slice(0, 3)
  const hand = restored.runner.hand.length
  const decision: Decision = Reflect.get(restored, 'current')
  const bottom = decision.options.findIndex(o => o.card === top[0].uid)
  assert.ok(bottom >= 0)
  assert.ok(answerQuestion(decision, bottom).done)
  assert.equal(restored.runner.hand.length, hand + 2)
  for (const drawn of top.slice(1)) assert.ok(restored.runner.hand.includes(drawn))
  assert.equal(restored.runner.deck.at(-1), top[0])
  delete draw.progress!.quantity
  assert.throws(() => restorePosition(base, table), /progress/)

  const corp = deal(table)
  const sprint = add(corp, 'sprint')
  start(corp)
  const deck = corp.corp.deck.length
  step(corp, 'play', sprint)
  assert.equal(corp.corp.deck.length, deck - 3)
  const after = resume(corp)
  assert.equal(after.corp.deck.length, deck - 3)
  assert.ok(!after.decisionState().active.some(a => 'mechanic' in a.owner && a.owner.mechanic === 'draw'))
  act(after, 'select')
  act(after, 'select')
  assert.equal(after.corp.deck.length, deck - 1)
})

test('Oppo Research keeps the first two tags when forking its optional Threat payment', () => {
  const g = deal(table)
  const oppo = add(g, 'oppo_research')
  start(g)
  g.corp.credits = 10
  g.flags.lastTrash = 1
  g.runner.extraPoints = g.runner.points = 3
  step(g, 'credit')
  step(g, 'play', oppo)
  const base = opening(g)
  const { choice, selection } = base.state.engine!.resolution
  assert.deepEqual(choice, { card: 'oppo_research', choose: 'pay-for-bonus' })
  assert.deepEqual(Object.keys(selection!).sort(), ['fee', 'subject'])
  for (const pay of [false, true]) {
    const restored = restorePosition(base, table)
    assert.equal(restored.runner.tags, 2)
    const actions = restored.project('corp').actions
    restored.apply('corp', actions[pay ? 0 : 1].key)
    assert.equal(restored.corp.credits, pay ? 4 : 9)
    assert.equal(restored.runner.tags, pay ? 4 : 2)
  }
})

test('a suspended Piranhas rez requires the quote and the additional cost before debiting the Grid', () => {
  const g = deal(table)
  live(g, 'mahkota_langit_grid', 'rd')
  const ice = install(g, 'piranhas', 'rd')
  g.manualFunding.corp = true
  const next = g.rez(ice).next()
  assert.ok(!next.done)
  Reflect.set(g, 'current', next.value)
  g.transcript.endStep()
  const base = opening(g)
  const missingCost = structuredClone(base)
  delete missingCost.state.engine!.resolution.active![0].progress!.extra
  assert.throws(() => restorePosition(missingCost, table), /progress|rez funding/)
  const missingOwner = structuredClone(base)
  delete missingOwner.state.engine!.resolution.active
  assert.throws(() => restorePosition(missingOwner, table), /rez funding/)
  const wrongPrice = structuredClone(base)
  wrongPrice.state.engine!.resolution.active![0].progress!.cost = 4
  assert.throws(() => restorePosition(wrongPrice, table), /rez progress/)

  const restored = restorePosition(base, table)
  assert.equal(restored.corp.badPub, 0)
  const decision: Decision = Reflect.get(restored, 'current')
  assert.ok(answerQuestion(decision, 0).done)
  assert.equal(restored.corp.badPub, 1)
  assert.equal(restored.corp.credits, 2)
  assert.ok(restored.servers[1].ice[0].rezzed)
})

test('copied Event Horizon arrows keep distinct rules at the same price through a cold handoff', () => {
  for (const ordinal of [1, 2]) {
    const game = deal(table)
    const source = live(game, 'event_horizon', 'hq')
    const copy = live(game, 'palisade', 'rd')
    const breaker = install(game, 'cleaver')
    game.active = 'runner'
    game.run = createRun('rd', { ice: copy, phase: 'encounter-ice', position: 1 })
    const offer = game.fireSub(copy, game.subs(source)[ordinal - 1]).next()
    assert.ok(!offer.done)
    Reflect.set(game, 'current', offer.value)
    game.transcript.endStep()

    const restored = resume(game)
    const { choice, selection } = restored.decisionState()
    assert.deepEqual(choice, { choose: 'pay-ice-toll', card: 'event_horizon', ordinal })
    assert.deepEqual(selection, { g: restored, p: restored.run!.ice, n: 3 })
    const decision: Decision = Reflect.get(restored, 'current')
    const decline = answerQuestion(decision, 1)
    if (ordinal === 1) {
      assert.ok(!decline.done)
      assert.equal(decline.value.options[0].card, breaker.uid)
      assert.ok(answerQuestion(decline.value, 0).done)
      assert.equal(restored.runner.discard.at(-1)?.id, 'cleaver')
      assert.equal(restored.run!.ended, false)
    } else {
      assert.ok(decline.done)
      assert.equal(restored.run!.ended, true)
      assert.equal(restored.rig[0].uid, breaker.uid)
    }
  }
})

test('a stolen SDS agenda can interrupt for its program cost without a prior advancement', () => {
  const g = deal(table)
  const agenda = add(g, 'sds_drone_deployment')
  const program = install(g, 'cleaver')
  g.active = 'runner'
  const request = g.agenda(agenda, 'runner').next()
  assert.ok(!request.done)
  Reflect.set(g, 'current', request.value)
  g.transcript.endStep()
  const base = opening(g)
  const cost = base.state.engine!.resolution.active!.at(-1)!
  assert.equal(cost.progress!.lastAdvance, null)
  const restored = restorePosition(base, table)
  const decision: Decision = Reflect.get(restored, 'current')
  assert.ok(answerQuestion(decision, decision.options.findIndex(o => o.card === program.uid)).done)
  assert.deepEqual(restored.runner.scored.map(p => p.id), ['sds_drone_deployment'])
  assert.deepEqual(restored.runner.discard.map(p => p.id), ['cleaver'])
  delete cost.progress!.lastAdvance
  assert.throws(() => restorePosition(base, table), /progress/)
})

test('a compound arrow needs exactly one matching printed ability under the actual firing ice', () => {
  const granted = ruleIndex().subroutine(['stick_and_poke', 'granted'])!
  for (const [id, ordinal] of [
    ['tyr', 2], ['tributary', 1], ['empiricist', 2], ['karuna', 1], ['diviner', 1],
    ['saisentan', 1], ['vicsek', 1], ['knowledge_seeker', 2], ['stick_and_poke', 1],
  ] as const) {
    const game = deal(table)
    const ice = live(game, 'palisade', 'rd')
    const origin = id === 'stick_and_poke' ? undefined : live(game, id, 'hq')
    install(game, 'cleaver')
    live(game, 'prana_condenser')
    game.runner.tags = 1
    game.active = 'runner'
    game.run = createRun('rd', { ice, phase: 'encounter-ice', position: 1 })
    const sub = origin ? game.subs(origin)[ordinal - 1] : granted
    const offer = game.fireSub(ice, sub).next()
    assert.ok(!offer.done, id)
    Reflect.set(game, 'current', offer.value)
    game.transcript.endStep()
    const base = opening(game)
    const active = base.state.engine!.resolution.active!
    assert.ok('card' in active[1] && active[1].card === id)
    assert.deepEqual(restorePosition(base, table).menu(), game.menu())
    for (const mutate of [
      (items: typeof active) => items.splice(0, 1),
      (items: typeof active) => items.splice(1, 1),
      (items: typeof active) => items.splice(1, 0, structuredClone(items[1])),
      (items: typeof active) => { items[1] = { ...items[1], card: id === 'karuna' ? 'empiricist' : 'karuna' } },
      (items: typeof active) => { items[0].control!.source = { $source: game.runner.identity.uid } },
    ]) {
      const wrong = structuredClone(base)
      mutate(wrong.state.engine!.resolution.active!)
      assert.throws(() => restorePosition(wrong, table), /subroutine|progress|interruption|ownership link/i, id)
    }
    if (id !== 'tyr' && id !== 'tributary') continue
    const changed = structuredClone(base)
    changed.state.engine!.root.cascades.open[0].rows[0].instruction = { $subroutine: [id, ordinal === 1 ? 2 : 1] }
    assert.throws(() => restorePosition(changed, table), /subroutine/, id)
    const restored = restorePosition(base, table)
    const decision: Decision = Reflect.get(restored, 'current')
    const credits = restored.corp.credits
    const answer = answerQuestion(decision, id === 'tyr' ? 0 : 1)
    if (id === 'tyr') {
      assert.equal(restored.corp.credits, credits + 3)
      assert.equal(restored.runner.discard.filter(q => q.id === 'cleaver').length, 1)
    } else {
      assert.ok(!answer.done)
      Reflect.set(restored, 'current', answer.value)
      restored.transcript.endStep()
      assert.equal(resume(restored).decisionState().choice.choose, 'install-ice-from-hq')
    }
    game.decisionState().active.splice(1, 1)
    assert.throws(() => opening(game), /subroutine/, id)
  }
})

test('a copied Týr arrow cannot acquire a different trash choice or turn optional', t => {
  const g = deal(table)
  const ice = live(g, 'palisade', 'rd')
  const origin = live(g, 'tyr', 'hq')
  const breaker = install(g, 'cleaver')
  g.active = 'runner'
  g.run = createRun('rd', { ice, phase: 'encounter-ice', position: 1 })
  const arrow = g.subs(origin)[1]
  const target = g.fireSub(ice, arrow).next()
  assert.ok(!target.done)
  Reflect.set(g, 'current', target.value)
  g.transcript.endStep()
  const base = opening(g)
  const { choice, selection } = base.state.engine!.resolution
  assert.deepEqual(choice, { mechanic: 'ice', choose: 'trash-runner-card', cardType: 'any' })
  assert.deepEqual(Object.keys(selection!), ['subject'])
  // All of these choices can pick Cleaver. A matching menu alone cannot
  // tell us whether an old offer can safely finish this arrow.
  for (const replacement of [
    { card: 'ballista', choose: 'trash-runner-card' },
    { ...choice, cardType: 'program' },
  ]) {
    const wrong = structuredClone(base)
    wrong.state.engine!.resolution.choice = replacement
    assert.throws(() => restorePosition(wrong, table), /tyr progress/)
    const game = restorePosition(base, table)
    game.decisionState().choice = replacement
    assert.throws(() => opening(game), /tyr progress/)
  }
  const optional = structuredClone(base)
  optional.state.engine!.resolution.selection!.optional = true
  assert.throws(() => restorePosition(optional, table), /Invalid/)
  Object.assign(g.decisionState().selection, { optional: true })
  assert.throws(() => opening(g), /Invalid/)

  t.mock.method(arrow, 'effect', () => assert.fail('restarted the copied subroutine'))
  const restored = restorePosition(base, table)
  const before = restored.corp.credits
  const decision: Decision = Reflect.get(restored, 'current')
  assert.deepEqual(decision.options.map(o => o.card), [breaker.uid])
  assert.ok(answerQuestion(decision, 0).done)
  assert.equal(restored.runner.discard.at(-1)?.uid, breaker.uid)
  assert.equal(restored.corp.credits, before + 3)
  assert.equal(restored.cascades.project()![0].ice.id, ice.id)
})

test('Mycoweb can fire Týr during its own subroutine, with both rows settling once', () => {
  const game = deal(table)
  const ice = live(game, 'mycoweb', 'rd')
  const tyr = live(game, 'tyr', 'hq')
  install(game, 'cleaver')
  game.active = 'runner'
  game.run = createRun('rd', { ice, phase: 'encounter-ice', position: 1 })
  const target = game.fireSub(ice, game.subs(ice)[2]).next()
  assert.ok(!target.done)
  const arrow = answerQuestion(target.value, target.value.options.findIndex(a => a.card === tyr.uid))
  assert.ok(!arrow.done)
  const trash = answerQuestion(arrow.value, 1)
  assert.ok(!trash.done)
  Reflect.set(game, 'current', trash.value)
  game.transcript.endStep()
  const base = opening(game)
  const wrong = structuredClone(base)
  wrong.state.engine!.resolution.active!.shift()
  assert.throws(() => restorePosition(wrong, table), /subroutine/)
  const restored = restorePosition(base, table)
  const credits = restored.corp.credits
  const open = game.cascades.project('runner')!
  assert.ok(open[0].owner && open[1].owner && open[0].owner < open[1].owner)
  assert.ok(answerQuestion(Reflect.get(restored, 'current'), 0).done)
  assert.equal(restored.corp.credits, credits + 3)
  assert.deepEqual(restored.cascades.project('runner')?.map(c => c.owner), [open[1].owner, open[0].owner])
  assert.deepEqual(restored.cascades.project()?.map(c => [c.ice.id, c.rows[0].status, c.complete]),
    [['tyr', 'fired', true], ['mycoweb', 'fired', true]])
})

test('an interrupted Saisentan bonus hit can never grant itself another hit', () => {
  const game = deal(table)
  const ice = live(game, 'saisentan', 'rd')
  live(game, 'prana_condenser')
  game.active = 'runner'
  game.run = createRun('rd', { ice, phase: 'encounter-ice', position: 1 })
  game.run.boosts['cardType:' + ice.uid + ':event'] = 1
  for (const card of [...game.runner.hand]) game.move(card, 'deck')
  for (let i = 0; i < 4; i++) add(game, 'sure_gamble')
  const initial = game.fireSub(ice, game.subs(ice)[0]).next()
  assert.ok(!initial.done)
  Reflect.set(game, 'current', initial.value)
  game.transcript.endStep()
  const first = resume(game)
  const second = answerQuestion(Reflect.get(first, 'current'), 1)
  assert.ok(!second.done)
  assert.equal(first.runner.hand.length, 3)
  Reflect.set(first, 'current', second.value)
  first.transcript.endStep()
  for (const prevent of [true, false]) {
    const restored = resume(first)
    assert.ok(answerQuestion(Reflect.get(restored, 'current'), prevent ? 0 : 1).done)
    assert.equal(restored.runner.hand.length, prevent ? 3 : 2)
  }
})

test('an arrow without a public cascade keeps its print through the private interruption', () => {
  const game = deal(table)
  const source = add(game, 'tyr')
  install(game, 'cleaver')
  game.active = 'runner'
  const offer = game.fireSub(source, game.subs(source)[1]).next()
  assert.ok(!offer.done)
  Reflect.set(game, 'current', offer.value)
  game.transcript.endStep()
  const base = opening(game)
  const { progress } = base.state.engine!.resolution.active![0]
  assert.deepEqual(progress!.instruction, { $subroutine: ['tyr', 2] })
  assert.equal(game.cascades.project(), undefined)
  const restored = restorePosition(base, table)
  const credits = restored.corp.credits
  assert.ok(answerQuestion(Reflect.get(restored, 'current'), 0).done)
  assert.equal(restored.corp.credits, credits + 3)
  delete progress!.instruction
  assert.throws(() => restorePosition(base, table), /subroutine/)
})

test('Flywheel cannot refire a completed or already resolving credit gain after a cold draw choice', () => {
  const game = deal(table)
  const ice = live(game, 'flywheel', 'rd')
  game.active = 'runner'
  game.run = createRun('rd', { ice, phase: 'approach-ice', position: 1 })
  const credits = game.corp.credits
  const encounter = game.encounterIce(ice)
  let first = encounter.next()
  while (!first.done && first.value.options.some(o => o.kind === 'continue'))
    first = encounter.next(first.value.options.findIndex(o => o.kind === 'continue'))
  assert.ok(!first.done)
  const second = answerQuestion(first.value, 1)
  assert.ok(!second.done)
  Reflect.set(game, 'current', second.value)
  game.transcript.endStep()
  assert.equal(game.corp.credits, credits + 2)
  const base = opening(game)
  for (const index of [0, 1]) {
    const corrupt = structuredClone(base)
    delete corrupt.state.engine!.root.run!.subs[index].status
    assert.throws(() => restorePosition(corrupt, table), /subroutine/)
  }
  const restored = restorePosition(base, table)
  assert.ok(answerQuestion(Reflect.get(restored, 'current'), 1).done)
  assert.equal(restored.corp.credits, credits + 2)
})
