import test from 'node:test'
import assert from 'node:assert/strict'
import { decks } from '../../catalog.ts'
import { Match as Game } from '../../engine.ts'
import { brief, lessonStep, rewindContext, seatView, snapshot, type Match } from '../../server/model.ts'
import { archiveStep, expandArchive, offerFingerprint, readStored } from '../../server/boardStorage.ts'
import { playedMove } from '../../engine/playbackMove.ts'
import { english, labeled, msg } from '../../engine/messages.ts'
import { matchStore } from '../../server/matchStore.ts'
import { gameSchema } from '../../server/schema.ts'
import { deal, restoreOffer, restorePosition } from '../../server/recording.ts'
import { version } from '../../version.ts'
import { assertFreshOffer, earlierOffer } from './savedPosition.ts'
import { localServer, nextRevision, optOutOfReplaySharing, session, testDB, type Peer } from './testServer.ts'

async function starterTable(corp: Peer, runner: Peer) {
  const room = await corp.send('room', { format: 'starter', side: 'corp', private: true })
  await runner.send('join', { room, side: 'runner' })
  for (const [seat, deck] of [[corp, 'starter-corp'], [runner, 'starter-runner']] as const) {
    await seat.send('deck', { room, deck: decks[deck] })
    await seat.send('ready', { room, ready: true })
  }
  const { match } = await corp.send('inspect', { room })
  return match
}

test('saved identity actions resume with a fresh shortcut after a display change', () => {
  const seat = (s: 'corp' | 'runner') => ({ owner: s, name: s, ready: true, deck: { ...decks['starter-' + s] } })
  const corp = seat('corp'), runner = seat('runner')
  corp.deck.identity = 'hyoubu_institute_absolute_clarity'
  const m: Match = {
    id: 'replay-identity', title: 'Table', at: 0, revision: 2, branch: 0, head: 2, seats: { corp, runner },
    shares: [], votes: [], version: 'previous', memory: {}, seed: 'identity',
  }
  const g = deal(m)
  for (const side of ['corp', 'runner'] as const)
    g.apply(side, g.project(side).actions.find(a => a.kind === 'keep')!.key)
  const frame = g.frame()
  delete frame.corp.corp.identityAbility
  const { bytes } = archiveStep({ frame, menu: g.menu(), build: m.version }, { kind: 'opening' }, 0, undefined, g)
  const resumed = restorePosition(expandArchive(readStored(bytes), 0), m)
  const view = resumed.project('corp')
  assert.equal(view.corp.identityAbility?.clickCost, 1)
  const reveal = view.actions.find(a => a.kind === 'ability' && a.card === view.corp.identity.uid)
  assert.ok(reveal)
  resumed.apply('corp', reveal.key)
  assert.equal(resumed.corp.clicks, view.corp.clicks - 1)
})

test('a cold restore and playback keep the same choice through menu and language changes', () => {
  const seat = (s: 'corp' | 'runner') => ({ owner: s, name: s, ready: true, deck: decks['starter-' + s] })
  const table: Match = {
    id: 'menu-restore', title: 'Table', at: 0, revision: 0, branch: 0, head: 0,
    seats: { corp: seat('corp'), runner: seat('runner') }, shares: [], votes: [], version, memory: {}, seed: 'offer',
  }
  const game = deal(table)
  for (const s of ['corp', 'runner'] as const) game.apply(s, game.project(s).actions.find(a => a.kind === 'keep')!.key)
  const frame = game.frame(false), view = frame.corp
  const play = view.actions.find(a => a.kind === 'play')!
  const record = playedMove(view, play.key)
  const original = offerFingerprint(view, game.menu())
  const menu = game.menu().reverse()
  view.actions.reverse()
  view.prompt = 'Que faire ?'
  for (const a of view.actions) {
    a.label = 'Choisir'
    a.terms = { effect: msg('Choose') }
    a.pickByTitle = true
    a.poolAfter = 12
  }
  assert.equal(offerFingerprint(view, menu), original)
  assert.deepEqual(playedMove(view, play.key), record)
  const saved = readStored(archiveStep({ frame, menu, build: version }, { kind: 'opening' }, 0, undefined, game).bytes)
  const restored = restoreOffer(expandArchive(saved, 0), table, saved)
  assert.equal(restored.reissuedMenu, false)
  restored.apply('corp', play.key)
})

test('central access reveals a title without a trackable handle or its draw position', () => {
  for (const server of ['hq', 'rd']) {
    const g = new Game('central access', decks['starter-corp'], decks['starter-runner'])
    const act = (kind: string, target?: string) => {
      const v = seatView(g.frame(), g.actingSeat)
      const a = v.actions.find((a) => a.kind === kind && (!target || a.server === target))
      assert.ok(a)
      g.apply(v.side, a.key)
    }
    for (const kind of ['keep', 'keep', 'credit', 'credit', 'credit', 'end-turn']) act(kind)
    if (g.actingSeat === 'corp') act('select')
    act('run', server)
    act('continue')
    const frame = g.frame()
    const v = seatView(frame, 'runner')
    assert.equal(v.phase, 'access')
    assert.ok(v.focus?.id)
    assert.equal(v.focus.id, frame.runner.focus?.id)
    assert.ok(!JSON.stringify(v).includes(frame.runner.focus!.uid))
    const archived = structuredClone(frame)
    archived.runner.focus!.id = 'retired-corp-printing'
    assert.ok(!JSON.stringify(seatView(archived, 'runner')).includes(frame.runner.focus!.uid))
    if (server === 'hq') {
      assert.equal(v.focus.uid, v.corp.hand[0].uid)
      assert.ok(v.corp.hand.slice(1).every((f) => !f.id))
      frame.runner.corp.hand.reverse()
      assert.deepEqual(seatView(frame, 'runner'), v)
    } else {
      assert.ok(v.corp.hand.every((f) => !f.id))
      assert.equal(seatView(frame, 'corp').focus, undefined)
    }
    g.apply('runner', v.actions[0].key)
    assert.ok(seatView(g.frame(), 'runner').corp.hand.every((f) => !f.id))
  }
})

test('recorded seats keep their own decisions private until each side shares', () => {
  const seat = (owner: string) => ({ owner, name: owner, ready: true, deck: decks['starter-' + owner] })
  const m: Match = {
    id: 'm', room: 'r', title: 'Table', at: 0, revision: 1, branch: 0, head: 0,
    seats: { corp: seat('corp'), runner: seat('runner') },
    shares: [], votes: [], version: 'test', memory: {}, seed: 'private',
    rewind: {
      by: 'corp', proposal: 'request', to: 0, count: 1, ...rewindContext(1, undefined, 5, 5),
      point: { rev: 0, turn: 1, phase: 'action', side: 'corp', ...labeled(msg('Install ice')), event: 'Private log entry' },
    },
  }
  const frame = deal(m).frame()
  const head = { rev: 0, parent: -1, frame }
  assert.equal(english(snapshot(m, 'corp', head).rewind!.point.labelMessage), 'Install ice')
  const runner = snapshot(m, 'runner', head)
  assert.equal(english(runner.rewind!.point.labelMessage), 'Corp decision')
  assert.deepEqual(runner.rewind?.point.labelMessage, msg('Corp decision'))
  assert.doesNotMatch(JSON.stringify(runner.rewind!.point), /Private log entry|event/)
  assert.equal(runner.view.corp.deckOrder, undefined)
  assert.equal(runner.view.actions.length, 0)
  // An imported or mislabeled frame must never yield a privileged view.
  assert.throws(() => snapshot(m, 'corp', { ...head, frame: { ...frame, corp: frame.omni! } }))
  assert.throws(() => snapshot(m, 'runner', { ...head, frame: { ...frame, runner: frame.corp } }))
  m.winner = 'corp'
  m.shares = ['corp', 'corp']
  assert.equal(brief(m, 'corp').shared, false)
  m.shares = ['corp', 'runner']
  assert.equal(brief(m, 'runner').shared, true)
})

test('only the acting seat can freely rewind its safe sequence, including after a restart or a fork', { timeout: 20000 }, async t => {
  const { peer, restart } = await localServer(t)
  let corp = await peer('a'), runner = await peer('b')
  const match = await starterTable(corp, runner)
  const { watch, stamp, move, history } = session(match)
  await move(corp, 'keep')
  await move(runner, 'keep')
  const start = await watch(corp)
  await move(corp, 'credit')
  const one = await watch(corp)
  await move(corp, 'credit')
  const old = await watch(corp)
  assert.deepEqual((await history(corp)).filter(p => p.free).map(p => p.rev), [start.step, one.step])
  assert.ok(!(await history(runner)).some(p => p.free))
  await assert.rejects(move(runner, 'undo'), /locked/)
  const delivered = nextRevision(runner.ws, match, old.brief.revision + 1)
  await move(corp, 'undo')
  const undo = await delivered
  assert.deepEqual(undo.lastRewind, { by: 'corp', count: 1, branch: 1, turn: one.view.turn })
  assert.equal(undo.step, one.step)
  assert.equal((await watch(corp)).undo, true)
  await move(corp, 'credit')
  await restart()
  corp = await peer('a')
  runner = await peer('b')
  const current = await watch(corp)
  assert.deepEqual((await watch(runner)).lastRewind, undo.lastRewind)
  await assert.rejects(corp.send('rewind', { ...stamp(current), to: old.step }), /timeline/)
  const notice = nextRevision(runner.ws, match, current.brief.revision + 1)
  await corp.send('rewind', { ...stamp(current), to: start.step })
  const sent = await notice
  assert.equal(sent.rewind, undefined)
  assert.deepEqual(sent.lastRewind, { by: 'corp', count: 2, branch: 2, turn: start.view.turn })
  const back = await watch(corp)
  assertFreshOffer(back.view, start.view)
  assert.equal(back.undo, false)
  await assert.rejects(corp.send('rewind', { ...stamp(current), to: start.step }), /board changed/)
  await move(corp, 'draw')
  const drawn = await watch(corp)
  await move(corp, 'credit')
  assert.deepEqual((await history(corp)).filter(p => p.free).map(p => p.rev), [drawn.step])
  await corp.send('rewind', { ...stamp(await watch(corp)), to: start.step, free: true })
  const vote = await watch(runner)
  assert.equal(vote.rewind?.by, 'corp')
  assert.equal(english(vote.rewind!.point.labelMessage), 'Corp decision')
  assert.deepEqual(vote.lastRewind, sent.lastRewind)
  assert.equal(vote.view.corp.hand.length, drawn.view.corp.hand.length)
  assert.ok(vote.view.corp.hand.every(f => !f.id))
})

test('undoing a response cannot reopen the other seat’s earlier free rewind window', async t => {
  const { peer } = await localServer(t)
  const corp = await peer('a'), runner = await peer('b')
  const match = await starterTable(corp, runner)
  const { watch, stamp, move, history } = session(match)
  await move(corp, 'keep')
  await move(runner, 'keep')
  for (const kind of ['credit', 'credit', 'credit', 'end-turn', 'select']) await move(corp, kind)
  const handoff = await watch(corp)
  assert.equal(handoff.undo, true)
  await move(runner, 'credit')
  await move(runner, 'undo')
  const returned = await watch(corp)
  assertFreshOffer(returned.view, handoff.view)
  assert.equal(returned.undo, false)
  assert.equal(returned.lastRewind?.by, 'runner')
  await assert.rejects(move(corp, 'undo'), /locked/)
  await corp.send('rewind', { ...stamp(returned), to: (await history(corp)).at(-1)!.rev })
  assert.equal((await watch(runner)).rewind?.by, 'corp')
})

test('replay grants use each profile at the finish and keep an opted-out view private until shared', async t => {
  const { peer, db, restart } = await localServer(t)
  let corp = await peer('a'), runner = await peer('b')
  const match = await starterTable(corp, runner)
  const { watch, move, stamp } = session(match)
  const replay = (p: Peer, perspective: string) => p.send('replay', { match, perspective, compression: 'gzip' })
  await assert.rejects(replay(corp, 'runner'), /Complete the match/)
  await optOutOfReplaySharing(db, corp)
  await move(runner, 'concede')
  const result = await watch(corp)
  assert.equal(result.brief.shared, false)
  assert.equal(result.brief.grantedView, 'runner')
  assert.deepEqual(await replay(corp, 'runner'), await replay(runner, 'runner'))
  await assert.rejects(replay(runner, 'corp'), /shared/)
  for (const p of [corp, runner]) {
    await assert.rejects(replay(p, 'omni'), /Both seats/)
    await assert.rejects(p.send('rewind', { ...stamp(result), to: 0 }), /shared/)
    await assert.rejects(p.send('dismissOffer', { ...stamp(result), offer: 'share', by: 'runner' }), /shared/)
  }
  const position = { match, branch: result.brief.branch, step: result.step, move: 0, perspective: 'runner' }
  const report = { description: 'Move at the opening deal', width: 900, height: 600, page: 'replay', position }
  assert.ok(await corp.send('reportBug', report))
  await assert.rejects(runner.send('reportBug', { ...report, position: { ...position, perspective: 'corp' } }), /unavailable/)
  // Changing the defaults later must neither revoke nor grant access to this result.
  await db.query('UPDATE accounts SET auto_share_replay=true')
  await optOutOfReplaySharing(db, runner)
  await restart()
  corp = await peer('a')
  runner = await peer('b')
  assert.deepEqual(await replay(corp, 'runner'), await replay(runner, 'runner'))
  await assert.rejects(replay(runner, 'corp'), /shared/)
  await corp.send('share', { ...stamp(result), grant: true, accept: true })
  assert.ok((await watch(runner)).brief.shared)
  assert.ok(await replay(runner, 'omni'))
})

test('both seats must approve reopening a result and consent to sharing the new ending separately', async t => {
  const { peer, db } = await localServer(t)
  const corp = await peer('a'), runner = await peer('b')
  await optOutOfReplaySharing(db, corp, runner)
  const match = await starterTable(corp, runner)
  const { watch, stamp, move, history } = session(match)
  await move(corp, 'keep')
  await move(runner, 'keep')
  const before = await watch(corp)
  await move(corp, 'concede')
  const result = await watch(runner)
  const last = (await history(runner)).at(-1)!
  assert.equal(last.label, 'Corp decision')
  assert.equal(last.rev, before.brief.revision)
  await corp.send('share', stamp(result))
  await runner.send('rematch', stamp(await watch(runner)))

  async function propose(by: Peer) {
    await by.send('rewind', { ...stamp(await watch(by)), to: last.rev })
    const pending = await watch(runner)
    assert.equal(pending.brief.winner, 'runner')
    assert.deepEqual(pending.rewind!.point.labelMessage, last.labelMessage)
    return { ...stamp(pending), proposal: pending.rewind!.proposal }
  }
  const request = await propose(corp)
  const { rows: [row] } = await db.query(`SELECT m.data::json->'rewind' AS proposal, s.key, s.frame, d.label
    FROM matches m JOIN steps s USING(id) JOIN decisions d USING(id,rev)
    WHERE m.id=$1 AND s.rev=$2`, [match, result.step])
  assert.equal(row.label, null)
  assert.equal(row.key, null)
  const saved = readStored(row.frame)
  assert.deepEqual(saved.playback, { kind: 'concede', actor: 'corp' })
  assert.equal(saved.caption, undefined)
  assert.equal(row.proposal.point.label, undefined)
  assert.equal(row.proposal.context, undefined)
  const own = (await watch(corp)).rewind!
  assert.equal(english(own.point.labelMessage), 'Concede')
  assert.match(own.context!, /^1 decision back/)
  await assert.rejects(corp.send('answer', { ...request, agree: true }))
  await assert.rejects(runner.send('share', request), /pending rewind/)
  await assert.rejects(corp.send('rematch', request), /pending rewind/)
  await runner.send('chat', { match, text: 'Only the concession?' })
  await runner.send('answer', { ...request, agree: false })
  assert.deepEqual((await watch(runner)).view, result.view)
  assert.ok((await watch(corp)).brief.share)

  await corp.send('answer', { ...await propose(runner), agree: true })
  const { rows: [pruned] } = await db.query(`SELECT s.key, s.frame, d.label
    FROM steps s JOIN decisions d USING(id,rev) WHERE s.id=$1 AND s.rev=$2`, [match, result.step])
  assert.equal(pruned.key, null)
  assert.equal(pruned.frame.length, 0)
  assert.equal(pruned.label, 'message:{"key":"Concede"}')
  const resumed = await watch(corp)
  assertFreshOffer(resumed.view, before.view)
  assert.equal(resumed.brief.winner, undefined)
  assert.equal(resumed.brief.share, false)
  assert.equal((await watch(runner)).brief.rematch, false)
  assert.equal(resumed.chat!.at(-1)!.text, 'Only the concession?')
  await move(corp, 'credit')
  await move(runner, 'concede')
  await assert.rejects(corp.send('share', stamp(result)), /board changed/)
  await assert.rejects(runner.send('rematch', stamp(result)), /board changed/)
  await runner.send('share', { ...stamp(await watch(runner)), grant: true, accept: false })
  assert.equal((await corp.send('replay', { match, perspective: 'runner' })).perspective, 'runner')
  await assert.rejects(runner.send('replay', { match, perspective: 'omni' }))
  for (const player of [corp, runner]) await player.send('rematch', stamp(await watch(player)))
  await assert.rejects(corp.send('rewind', { ...stamp(await watch(corp)), to: 0 }), /rematch/)
})

test('a resumed Corp can layer ice, rewind and replace it without exposing either private choice', async (t) => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  const seat = (owner: string) => ({ owner, name: owner, ready: true, deck: decks['starter-' + owner] })
  let m = await store.create({ corp: seat('corp'), runner: seat('runner') }, 'Install', { seed: 'layers' })
  for (const s of ['corp', 'runner'] as const) {
    const keep = (await store.head(m)).frame[s].actions.find((a) => a.kind === 'keep')!
    await store.move(m, s, keep.key)
  }
  const first = (await store.head(m)).frame.corp.actions.find((a) => a.server === 'hq')!
  await store.move(m, 'corp', first.key)
  const to = m.head
  await earlierOffer(db, m, frame => {
    for (const a of frame.corp.actions) delete a.serverInstall
  })
  m.version = 'earlier-engine'
  await store.save(m)
  // Early saves can lack indexed rewind metadata.
  await db.query('UPDATE decisions SET turn=NULL, phase=NULL WHERE id=$1 AND rev=1', [m.id])
  store.release(m.id)
  m = await store.get('matches', m.id)
  const after = (await store.history(m, 'corp')).history
  assert.deepEqual(after[0], {
    rev: 0, turn: 0, phase: 'mulligan', side: 'corp', label: 'Keep hand', labelMessage: { key: 'Keep hand' },
  })
  const offer = async () => (await store.head(m)).frame.corp.actions.find((a) => a.serverInstall)!
  const ice = async () => (await store.head(m)).frame.corp.servers.find((s) => s.id === 'hq')!.ice
  const second = await offer()
  assert.equal((await store.head(m)).frame.corp.servers.find(s => s.id === 'hq')!.ice[0].installedThisTurn, true)
  assert.equal(m.version, 'earlier-engine')
  assert.equal(second.serverInstall!.cost, 1)
  await store.move(m, 'corp', second.key, { trashInstalled: [] })
  assert.equal((await ice()).length, 2)
  assert.match((await store.history(m, 'corp')).history.at(-1)!.label, /Keep all ice/)
  await store.requestRewind(m, 'corp', to)
  const fork = await offer()
  assert.notEqual(fork.key, second.key)
  assert.deepEqual(fork, { ...second, key: fork.key })
  await store.move(m, 'corp', fork.key, { trashInstalled: [(await ice())[0].uid] })
  assert.deepEqual((await ice()).map((f) => f.id), [second.id])
  assert.match((await store.history(m, 'corp')).history.at(-1)!.label, /Trash #1 Whitespace/)
  assert.equal((await store.history(m, 'runner')).history.at(-1)!.label, 'Corp decision')
  store.release(m.id)
  await store.move(m, 'corp', 'concede') // Restores the replacement from storage.
  assert.match((await store.replay(m, 'corp', 'corp')).decisions.at(-2)!, /Trash #1 Whitespace/)
  assert.equal((await store.replay(m, 'runner', 'runner')).decisions.at(-2), 'corp decision')
})

test('a lesson saved during access still teaches the next move after the original choice', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  let m = await store.create({
    corp: { owner: 'AI', name: 'Corp', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'runner', name: 'Runner', ready: true, deck: decks['starter-runner'] },
  }, 'Lesson', { runId: 'lessons', lesson: 'runnerGame' })
  let frame = (await store.head(m)).frame
  while (frame.runner.phase !== 'access') {
    const side = frame.runner.decision
    await store.move(m, side, lessonStep(m, frame[side])!.key)
    frame = (await store.head(m)).frame
  }
  const trash = frame.runner.actions.find(a => a.access === 'trash')!
  await earlierOffer(db, m, frame => {
    for (const a of frame.runner.actions) {
      delete a.access
      delete a.creditCost
    }
  })
  store.release(m.id)
  m.version = 'earlier-engine'
  await store.save(m)
  m = await store.get('matches', m.id)
  const resumed = snapshot(m, 'runner', await store.head(m))
  const refreshed = resumed.view.actions.find(a => a.access === 'trash')!
  assert.notEqual(refreshed.key, trash.key)
  assert.equal(resumed.instruction?.key, refreshed.key)
  await store.move(m, 'runner', refreshed.key)
  const next = snapshot(m, 'runner', await store.head(m))
  assert.ok(next.view.corp.discard.some(f => f.id === 'nico_campaign'))
  assert.equal(next.instruction?.number, resumed.instruction!.number + 1)
})

test('a saved encounter supports selective breaks, private replay and a different line after rewind', async (t) => {
  const { peer, db, restart } = await localServer(t)
  let runner = await peer('a')
  const match = await runner.send('solo', { puzzle: 'pressure-test' })
  await restart()
  runner = await peer('a')
  const { watch, stamp, move, history } = session(match)
  async function choose(label: string) {
    const state = await watch(runner)
    const action = state.view.actions.find((a) => a.label === label || a.id === label)
    assert.ok(action, label)
    await runner.send('move', { ...stamp(state), key: action.key })
  }
  await choose('red_team')
  await choose('Archives')
  await move(runner, 'continue')
  await choose('overclock')
  await choose('HQ')

  // Resume an encounter saved before the quote was part of a displayed menu.
  const encounter = await watch(runner)
  const to = encounter.brief.revision
  const saved = await matchStore(db).get('matches', match)
  await earlierOffer(db, saved, frame => {
    for (const action of frame.runner.actions) delete action.breakQuote
  })
  await db.query(`UPDATE matches SET data=jsonb_set(data::jsonb, '{version}', '"earlier-engine"')::text WHERE id=$1`, [match])
  await restart()
  runner = await peer('a')
  const before = await watch(runner)
  const choice = before.view.actions.find((a) => a.id === 'cleaver' && a.breakQuote)
  assert.ok(choice?.breakQuote)
  const { ice } = choice.breakQuote
  const key = 'break/' + choice.key
  const decide = (breakPlan: unknown) => runner.send('move', { ...stamp(before), key, breakPlan })
  for (const plan of [undefined, null, { ice, subs: [1, 1] }, { ice, subs: [3] }, { ice: 'other', subs: [1] }]) {
    await assert.rejects(decide(plan), /subroutine|break/i)
  }
  await assert.rejects(runner.send('move', { ...stamp(before), key: choice.key, breakPlan: { ice, subs: [1] } }), /subroutine/)
  assert.deepEqual(await watch(runner), before)
  await decide({ ice, subs: [1, 2] })
  const broken = async () => (await watch(runner)).view.servers.flatMap((s) => s.ice)
    .find((p) => p.uid === ice)?.subs?.map((s) => s.broken)
  assert.deepEqual(await broken(), [false, true, true])
  const selected = /Cleaver.*Pharos.*#2, #3.*5₡/
  assert.match((await history(runner)).at(-1)!.label, selected)

  await restart()
  runner = await peer('a')
  // The accepted break plan must survive a cold resume.
  await move(runner, 'concede')
  const replay = async (perspective: string) => (await runner.send('replay', { match, perspective })).decisions
  assert.match((await replay('runner')).at(-2), selected)
  assert.equal((await replay('corp')).at(-2), 'runner decision')
  await runner.send('rewind', { ...stamp(await watch(runner)), to })
  const restored = await watch(runner)
  assertFreshOffer(restored.view, before.view)
  await assert.rejects(decide({ ice, subs: [1, 2] }), /board changed/)
  const fork = restored.view.actions.find(a => a.id === 'cleaver' && a.breakQuote)!
  await runner.send('move', { ...stamp(restored), key: 'break/' + fork.key, breakPlan: { ice, subs: [0, 2] } })
  assert.deepEqual(await broken(), [true, false, true])
})

test('pending and confirmed HQ discards stay private across restart and replay', async (t) => {
  const { peer, restart } = await localServer(t)
  let corp = await peer('a'), runner = await peer('b')
  const match = await starterTable(corp, runner)
  const { move, watch, stamp, history } = session(match)
  async function reconnect() {
    const seats = [await watch(corp), await watch(runner)]
    await restart()
    corp = await peer('a')
    runner = await peer('b')
    assert.deepEqual([await watch(corp), await watch(runner)], seats)
  }
  await move(corp, 'keep')
  await move(runner, 'keep')
  for (const kind of ['draw', 'credit', 'credit']) await move(corp, kind)
  const before = await watch(corp)
  const action = before.view.actions.find(a => a.discardCount === 2)!
  const cards = before.view.corp.hand.slice(0, 2)
  const picks = cards.map(p => p.uid)
  const submit = (key: string, discards?: string[]) => corp.send('move', { ...stamp(before), key, discards })
  const key = 'discard/' + action.key
  await assert.rejects(submit(action.key, picks), /discard/i)
  await assert.rejects(submit(key), /discard/i)
  await assert.rejects(submit(key, [picks[0], picks[0]]), /discard/i)
  assert.deepEqual(await watch(corp), before)
  // The key and card handles on the still-open board must survive a restart.
  await reconnect()
  await submit(key, picks)
  assert.equal((await watch(corp)).brief.revision, before.brief.revision + 1)
  const archives = (await watch(runner)).view.corp.discard
  assert.equal(archives.length, 2)
  assert.ok(archives.every(p => !p.id && !picks.includes(p.uid)))
  const label = /End turn · Discard .+, .+/
  assert.match((await history(corp)).at(-1)!.label, label)
  assert.equal((await history(runner)).at(-1)!.label, 'Corp decision')
  await reconnect()
  await move(runner, 'credit')
  assert.deepEqual((await watch(corp)).view.corp.discard.map(p => p.id).sort(), cards.map(p => p.id).sort())
  await move(runner, 'concede')
  const replay = (p: typeof corp, perspective: string) => p.send('replay', { match, perspective })
  assert.match((await replay(corp, 'corp')).decisions.at(-3), label)
  assert.equal((await replay(runner, 'runner')).decisions.at(-3), 'corp decision')
})

test('a restarted table preserves resource causes and a rewind vote keeps the same board step', async t => {
  const { peer, restart } = await localServer(t)
  let corp = await peer('a'), runner = await peer('b')
  const match = await starterTable(corp, runner)
  const { watch, move, stamp } = session(match)
  await move(corp, 'keep')
  await move(runner, 'keep')
  await move(corp, 'credit')
  const before = await watch(corp)
  assert.ok(before.view.resources?.length)
  const runnerBefore = await watch(runner)
  assert.ok(before.step !== undefined)
  await restart()
  corp = await peer('a')
  runner = await peer('b')
  assert.deepEqual((await watch(corp)).view.resources, before.view.resources)
  await move(corp, 'credit')
  const next = await watch(runner)
  assert.equal(next.view.corp.credits, before.view.corp.credits + 1)
  assert.deepEqual(before.view.resources[0].cause, { kind: 'event', event: before.view.eventCount })
  assert.equal(next.view.eventCount, runnerBefore.view.eventCount! + 1)
  assert.deepEqual(next.view.resources, runnerBefore.view.resources!.map(r => ({
    ...r, owner: next.view.logCount, cause: { kind: 'event', event: next.view.eventCount },
  })))
  assert.notEqual(next.step, before.step)
  await runner.send('rewind', { ...stamp(next), to: before.step })
  const vote = await watch(runner)
  assert.equal(vote.step, next.step)
  assert.ok(vote.brief.revision > next.brief.revision)
  assert.deepEqual(vote.view.resources, next.view.resources)
})
