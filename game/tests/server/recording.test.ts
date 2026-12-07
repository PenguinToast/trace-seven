import test, { type TestContext } from 'node:test'
import { deflateSync } from 'node:zlib'
import assert from 'node:assert/strict'
import { decks } from '../../catalog.ts'
import { Match as Game } from '../../engine.ts'
import { playbackBoard } from '../../engine/playback.ts'
import { brief, lessonStep, seatView, snapshot, type Match } from '../../server/model.ts'
import { backfillPlayback } from '../../server/backfillPlayback.ts'
import { readStored } from '../../server/boardStorage.ts'
import { prunedCaption } from '../../server/decisionCaptions.ts'
import { matchStore } from '../../server/matchStore.ts'
import { gameSchema } from '../../server/schema.ts'
import { deal, decode, restoreGame, type Step } from '../../server/recording.ts'
import { encode, legacyOffer, legacyWriter, storeV2Head } from './legacyRecording.ts'
import { localServer, nextRevision, optOutOfReplaySharing, session, testDB, type Peer } from './testServer.ts'

const solo = { side: 'corp', deck: decks['starter-corp'], enemy: 'starter-runner', level: 1 }

// A standalone server owns the schema lease exclusively. Give it a real
// v2 opening before any moves, then let it continue writing that format.
async function legacyTable(t: TestContext, optOut = false) {
  const server = await localServer(t)
  const { db, peer } = server
  const a = await peer('a'), b = await peer('b')
  if (optOut) await optOutOfReplaySharing(db, a)
  const match = await starterTable(a, b)
  await storeV2Head(db, match, 0)
  await server.restart()
  return { ...server, match, corp: await peer('a'), runner: await peer('b') }
}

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

test('saved identity actions resume with a fresh shortcut after a display change', async () => {
  const seat = (s: 'corp' | 'runner') => ({ owner: s, name: s, ready: true, deck: { ...decks['starter-' + s] } })
  const corp = seat('corp'), runner = seat('runner')
  corp.deck.identity = 'hyoubu_institute_absolute_clarity'
  const m: Match = {
    id: 'replay-identity', title: 'Table', at: 0, revision: 2, branch: 0, head: 2, seats: { corp, runner },
    shares: [], votes: [], version: 'previous', memory: {}, seed: 'identity',
  }
  const g = deal(m)
  const path: Omit<Step, 'frame'>[] = [{ rev: 0, parent: -1, side: 'corp', key: '' }]
  for (const side of ['corp', 'runner'] as const) {
    const { key } = g.project(side).actions.find(a => a.kind === 'keep')!
    const parentDigest = g.recoveryDigest()
    const input = g.record(side, key)
    path.push({ rev: path.length, parent: path.length - 1, side, key: JSON.stringify({ key, input, parentDigest }) })
  }
  const frame = g.frame()
  delete frame.corp.corp.identityAbility
  const head = { ...path.at(-1)!, frame: encode(frame, g.menu(), g.recoveryDigest(), m.version) }
  const resumed = await restoreGame(m, path, async () => new Map([[head.rev, head]]))
  const view = resumed.project('corp')
  assert.equal(view.corp.identityAbility?.clickCost, 1)
  const reveal = view.actions.find(a => a.kind === 'ability' && a.card === view.corp.identity.uid)
  assert.ok(reveal)
  resumed.apply('corp', reveal.key)
  assert.equal(resumed.corp.clicks, view.corp.clicks - 1)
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
      by: 'corp', proposal: 'request', to: 0,
      point: { rev: 0, turn: 1, phase: 'action', side: 'corp', label: 'Install ice', event: 'Private log entry' },
    },
  }
  const frame = deal(m).frame()
  const head = { rev: 0, parent: -1, frame }
  assert.equal(snapshot(m, 'corp', head).rewind?.point.label, 'Install ice')
  const runner = snapshot(m, 'runner', head)
  assert.equal(runner.rewind?.point.label, 'Corp decision')
  assert.equal(runner.rewind?.point.event, undefined)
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
  assert.deepEqual(back.view, start.view)
  assert.equal(back.undo, false)
  await assert.rejects(corp.send('rewind', { ...stamp(current), to: start.step }), /board changed/)
  await move(corp, 'draw')
  const drawn = await watch(corp)
  await move(corp, 'credit')
  assert.deepEqual((await history(corp)).filter(p => p.free).map(p => p.rev), [drawn.step])
  await corp.send('rewind', { ...stamp(await watch(corp)), to: start.step, free: true })
  const vote = await watch(runner)
  assert.equal(vote.rewind?.by, 'corp')
  assert.equal(vote.rewind?.point.label, 'Corp decision')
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
  assert.deepEqual(returned.view, handoff.view)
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
    assert.equal(pending.rewind!.point.label, last.label)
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
  assert.equal(own.point.label, 'Concede')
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
  assert.deepEqual(prunedCaption(pruned.label), { key: 'Concede' })
  const resumed = await watch(corp)
  assert.deepEqual(resumed.view, before.view)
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
  const { db, url } = await testDB(t)
  await db.query(gameSchema)
  const drain = await legacyWriter(t, db, url)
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
  // The pending decision predates install plans and install timing hints.
  const { frame, menu, digest } = await legacyOffer(db, m.id, to)
  for (const v of [frame.corp, frame.omni!]) for (const a of v.actions) delete a.serverInstall
  delete frame.corp.servers.find(s => s.id === 'hq')!.ice[0].installedThisTurn
  await db.query('UPDATE steps SET frame=$3 WHERE id=$1 AND rev=$2', [m.id, to, encode(frame, menu, digest, 'earlier-engine')])
  m.version = 'earlier-engine'
  await store.save(m)
  // Older matches can lack rewind metadata. The same live reader
  // must survive the in-place migration, even before another move.
  await db.query('UPDATE decisions SET turn=NULL, phase=NULL WHERE id=$1 AND rev=1', [m.id])
  const before = (await store.history(m, 'corp')).history
  await drain()
  const migrated = await backfillPlayback(db, { apply: true })
  assert.equal(migrated.updated, to + 1)
  store.release(m.id)
  m = await store.get('matches', m.id)
  const after = (await store.history(m, 'corp')).history
  assert.equal(after.length, before.length)
  assert.deepEqual(after[0], {
    rev: 0, turn: 0, phase: 'mulligan', side: 'corp', label: 'Keep hand', labelMessage: { key: 'Keep hand' },
  })
  const offer = async () => (await store.displayHead(m)).frame.corp.actions.find((a) => a.serverInstall)!
  const ice = async () => (await store.head(m)).frame.corp.servers.find((s) => s.id === 'hq')!.ice
  const second = await offer()
  assert.equal((await store.displayHead(m)).frame.corp.servers.find(s => s.id === 'hq')!.ice[0].installedThisTurn, true)
  assert.equal(m.version, 'earlier-engine')
  assert.equal(second.serverInstall!.cost, 1)
  await store.move(m, 'corp', second.key, { trashInstalled: [] })
  assert.equal((await ice()).length, 2)
  assert.match((await store.history(m, 'corp')).history.at(-1)!.label, /Keep all ice/)
  await store.requestRewind(m, 'corp', to)
  assert.deepEqual(await offer(), second)
  await store.move(m, 'corp', second.key, { trashInstalled: [(await ice())[0].uid] })
  assert.deepEqual((await ice()).map((f) => f.id), [second.id])
  assert.match((await store.history(m, 'corp')).history.at(-1)!.label, /Trash #1 Whitespace/)
  assert.equal((await store.history(m, 'runner')).history.at(-1)!.label, 'Corp decision')
  store.release(m.id)
  await store.move(m, 'corp', 'concede') // Restores the replacement from storage.
  assert.match((await store.replay(m, 'corp', 'corp')).decisions.at(-2)!, /Trash #1 Whitespace/)
  assert.equal((await store.replay(m, 'runner', 'runner')).decisions.at(-2), 'corp decision')
})

test('a lesson saved during access still teaches the next move after the original choice', async t => {
  const { db, url } = await testDB(t)
  await db.query(gameSchema)
  await legacyWriter(t, db, url)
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
  const saved = await legacyOffer(db, m.id, m.head)
  for (const v of [saved.frame.runner, saved.frame.omni!]) {
    for (const a of v.actions) {
      delete a.access
      delete a.creditCost
    }
  }
  await db.query('UPDATE steps SET frame=$3 WHERE id=$1 AND rev=$2', [m.id, m.head, encode(saved.frame, saved.menu, saved.digest, 'earlier-engine')])
  m.version = 'earlier-engine'
  await store.save(m)
  m = await store.get('matches', m.id)
  const resumed = snapshot(m, 'runner', await store.displayHead(m))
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
  await storeV2Head(db, match, 0)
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
  const { frame, menu, digest } = await legacyOffer(db, match, to)
  for (const v of [frame.runner, frame.omni!]) for (const a of v.actions) delete a.breakQuote
  await db.query('UPDATE steps SET frame=$3 WHERE id=$1 AND rev=$2', [match, to, encode(frame, menu, digest, 'earlier-engine')])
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
  // Advancing the engine, rather than just reading a stored frame, replays the plan.
  await move(runner, 'concede')
  const replay = async (perspective: string) => (await runner.send('replay', { match, perspective })).decisions
  assert.match((await replay('runner')).at(-2), selected)
  assert.equal((await replay('corp')).at(-2), 'runner decision')
  await runner.send('rewind', { ...stamp(await watch(runner)), to })
  const restored = await watch(runner)
  assert.deepEqual(restored.view, before.view)
  await assert.rejects(decide({ ice, subs: [1, 2] }), /board changed/)
  await runner.send('move', { ...stamp(restored), key, breakPlan: { ice, subs: [0, 2] } })
  assert.deepEqual(await broken(), [true, false, true])
})

test('Semantic saves survive menu edits, including buttons still open on the old board', async (t) => {
  let { peer, db, restart, match, corp, runner } = await legacyTable(t)
  const { watch, move, stamp } = session(match)
  await move(corp, 'keep')
  const original = (await watch(runner)).view.runner.hand
  const record = async () => JSON.parse((await db.query('SELECT data FROM matches WHERE id=$1', [match])).rows[0].data)
  const stored = await record()
  stored.version = 'earlier-engine'
  await db.query('UPDATE matches SET data=$2 WHERE id=$1', [match, JSON.stringify(stored)])

  // Simulate an older UI that numbered Mulligan before Keep, both on
  // the already played Corp decision and on the still pending Runner one.
  let oldKeep = ''
  for (const row of (await db.query('SELECT * FROM steps WHERE id=$1 ORDER BY rev', [match])).rows) {
    const { frame, menu, digest } = decode(row)
    assert.ok(menu && digest)
    const key = row.key && JSON.stringify({ ...JSON.parse(row.key), key: oldKeep })
    const v = frame[frame.corp.decision]
    oldKeep = v.actions.find((a) => a.kind === 'mulligan')!.key
    assert.equal(menu.length, 2)
    menu.reverse()
    for (const view of [v, frame.omni!]) {
      const keys = view.actions.map((a) => a.key)
      view.actions.reverse().forEach((a, i) => {
        a.key = keys[i]
        // This version predates structured captions.
        delete a.labelMessage
        if (!row.rev) a.label = 'Earlier wording: ' + a.kind
      })
      delete view.promptMessage
      if (!row.rev) view.prompt = 'Earlier prompt'
      delete view.logMessages
      view.log.push('Earlier text')
      view.servers[0].label = 'Earlier name'
    }
    await db.query('UPDATE steps SET frame=$3,key=$4 WHERE id=$1 AND rev=$2', [
      match, row.rev, deflateSync(JSON.stringify({ frame, menu, digest, build: stored.version })), key,
    ])
  }
  await restart()
  runner = await peer('b')
  const pending = await watch(runner)
  assert.equal(pending.view.actions.find((a) => a.kind === 'keep')!.key, oldKeep)
  assert.equal((await record()).version, stored.version)
  // A missing semantic answer must never fall back to the wire key, which now means Mulligan.
  const past = (await db.query('SELECT key FROM steps WHERE id=$1 AND rev=1', [match])).rows[0].key
  await db.query('UPDATE steps SET key=$2 WHERE id=$1 AND rev=1', [match, JSON.stringify({ ...JSON.parse(past), input: undefined })])
  await assert.rejects(move(runner, 'keep'), /earlier rules/)
  assert.deepEqual(await record(), stored)
  await db.query('UPDATE steps SET key=$2 WHERE id=$1 AND rev=1', [match, past])
  await runner.send('move', { ...stamp(pending), key: oldKeep })
  assert.deepEqual((await watch(runner)).view.runner.hand, original)
  assert.notEqual((await record()).version, stored.version)
  await restart()
  corp = await peer('a')
  await move(corp, 'concede')
  const replay = await corp.send('replay', { match, perspective: 'corp' })
  assert.deepEqual(replay.decisions.slice(1, 3), ['corp · Earlier wording: keep', 'runner decision'])
  assert.ok(!JSON.stringify(replay).includes('"menu":'))
  assert.ok(!JSON.stringify(replay).includes('"input":'))
})

test('A finished match with an unreadable recovery input still shows the recorded outcome and respects seat privacy', async t => {
  const { db, match, corp, runner } = await legacyTable(t, true)
  const { move } = session(match)
  await move(corp, 'keep')
  await move(runner, 'keep')
  await move(corp, 'credit')
  await move(corp, 'concede')
  const replay = (p: Peer, perspective: string) => p.send('replay', { match, perspective })
  const original = await replay(corp, 'corp')
  const { rows } = await db.query('SELECT rev FROM steps WHERE id=$1 ORDER BY rev', [match])
  const rev = rows[3].rev
  await db.query('UPDATE steps SET key=$3 WHERE id=$1 AND rev=$2', [match, rev, '{"retiredInput":"private"}'])
  await db.query('UPDATE decisions SET label=$3 WHERE id=$1 AND rev=$2', [match, rev, 'Earlier credit action'])
  const restored = await replay(corp, 'corp')
  assert.deepEqual(restored.views, original.views)
  assert.equal(restored.views[3].corp.credits, restored.views[2].corp.credits + 1)
  assert.equal(restored.decisions[3], 'corp · Earlier credit action')
  const limited = await replay(runner, 'runner')
  assert.equal(limited.decisions[3], 'corp decision')
  assert.ok(!JSON.stringify(limited).includes('Earlier credit action'))
  await assert.rejects(replay(runner, 'omni'))
})

test('A divergent legacy intermediate decision cannot be hidden by a matching final board', async (t) => {
  const { peer, db, restart } = await localServer(t)
  let corp = await peer('a')
  const match = await corp.send('solo', solo)
  const alternate = await corp.send('solo', solo)
  await storeV2Head(db, match, 0)
  await storeV2Head(db, alternate, 0)
  await restart()
  corp = await peer('a')
  const { move, watch, history, stamp } = session(match)
  await move(corp, 'hold')
  await move(corp, 'hold')
  const state = await watch(corp)

  // Both pairs of real commands leave the same board after the second
  // toggle. Their first frames differ. Only the active branch must agree.
  await session(alternate).move(corp, 'funding')
  await session(alternate).move(corp, 'funding')
  await db.query('UPDATE steps s SET key=a.key FROM steps a WHERE s.id=$1 AND a.id=$2 AND s.rev=a.rev', [match, alternate])
  const record = async () => JSON.parse((await db.query('SELECT data FROM matches WHERE id=$1', [match])).rows[0].data)
  const stored = await record()
  stored.version = 'earlier-engine'
  await db.query('UPDATE matches SET data=$2 WHERE id=$1', [match, JSON.stringify(stored)])
  await restart()
  corp = await peer('a')
  const keep = state.view.actions.find(a => a.kind === 'keep')!
  await assert.rejects(corp.send('move', { ...stamp(state), key: keep.key }), /earlier rules.*Start a new match/)
  assert.deepEqual(await record(), stored)
  // The original board is still inspectable. Unverified controls cannot
  // be offered to a reconnecting player.
  assert.deepEqual(await watch(corp), {
    ...state, view: { ...playbackBoard(state.view), actions: [], log: state.view.log },
  })
  assert.equal((await history(corp)).length, 2)
  await corp.send('rewind', { ...stamp(state), to: 0 })
  assert.equal((await watch(corp)).brief.branch, 1)
  assert.equal((await history(corp)).length, 0)
  await move(corp, 'keep')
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

test('A table recorded without resource causes resumes and a rewind vote keeps the same board step', async t => {
  let { peer, db, restart, match, corp, runner } = await legacyTable(t)
  const { watch, move, stamp } = session(match)
  await move(corp, 'keep')
  await move(runner, 'keep')
  await move(corp, 'credit')
  const before = await watch(corp)
  assert.ok(before.view.resources?.length)
  assert.ok(before.step !== undefined)
  const { frame, menu, digest } = await legacyOffer(db, match, before.step)
  for (const v of [frame.corp, frame.runner, frame.omni!]) delete v.resources
  await db.query('UPDATE steps SET frame=$3 WHERE id=$1 AND rev=$2', [match, before.step, encode(frame, menu, digest, 'earlier-engine')])
  const record = JSON.parse((await db.query('SELECT data FROM matches WHERE id=$1', [match])).rows[0].data)
  record.version = 'prior-to-resource-changes'
  await db.query('UPDATE matches SET data=$2 WHERE id=$1', [match, JSON.stringify(record)])
  await restart()
  corp = await peer('a')
  runner = await peer('b')
  await move(corp, 'credit')
  const next = await watch(runner)
  assert.equal(next.view.corp.credits, before.view.corp.credits + 1)
  assert.deepEqual(next.view.resources, before.view.resources)
  assert.notEqual(next.step, before.step)
  await runner.send('rewind', { ...stamp(next), to: before.step })
  const vote = await watch(runner)
  assert.equal(vote.step, next.step)
  assert.ok(vote.brief.revision > next.brief.revision)
  assert.deepEqual(vote.view.resources, next.view.resources)
})
