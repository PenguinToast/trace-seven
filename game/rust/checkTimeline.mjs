// From game/ after building the native server and browser assets:
// ./postgres run node --experimental-strip-types rust/checkTimeline.mjs [--debug]
import assert from 'node:assert/strict'
import { lstatSync } from 'node:fs'
import test from 'node:test'
import { fileURLToPath } from 'node:url'
import { cards } from '../catalog.ts'
import { playbackBoard } from '../engine/playback.ts'
import { validMessageData } from '../engine/messages.ts'
import { structured } from './rules/structured.mjs'
import { compactReplayVersion, playbackVersion } from '../protocol.ts'
import { localServer, optOutOfReplaySharing, session, testDB } from '../tests/server/testServer.ts'
import { openReplay } from '../ui/table/replayFile.ts'

const game = fileURLToPath(new URL('../', import.meta.url))
const socket = game + '.postgres'
const local = 'postgresql://nr_game@localhost:55431/netrunner?host=' + Buffer.from(socket).toString('hex').replace(/../g, '%$&')
if (process.env.TEST_DATABASE_URL || process.env.DATABASE_URL !== local || !lstatSync(socket).isDirectory())
  throw Error('Run ./postgres run with DATABASE_URL and TEST_DATABASE_URL unset on this checkout.')
if (process.argv.length > 3 || (process.argv[2] && process.argv[2] !== '--debug'))
  throw Error('Usage: node rust/checkTimeline.mjs [--debug]')
process.env.TRACE7_SERVER = game + 'rust/target/' + (process.argv[2] ? 'debug' : 'release') + '/trace7-server'

const sides = ['corp', 'runner']
const other = side => side === 'corp' ? 'runner' : 'corp'
const both = async read => Object.fromEntries(await Promise.all(sides.map(async side => [side, await read(side)])))

const board = view => structured(playbackBoard(view))
const snapshot = ({ view, ...state }) => ({ ...state, view: structured(view) })

function recordingData({ views, decisions, ...tape }) {
  assert.equal(tape.decisionMessages.length, views.length)
  if (decisions) assert.equal(tape.decisionMessages.length, decisions.length)
  assert(tape.decisionMessages.every(validMessageData))
  return { ...tape, views: views.map(structured) }
}

// Reassemble each seat's rolling window by its own caption count. Equal
// adjacent entries are distinct and a silent event consumes no caption.
function transcript(views) {
  const rows = []
  for (const { logCount, logMessages } of views) {
    const added = logCount - rows.length
    assert(added >= 0 && added <= logMessages.length)
    if (added) rows.push(...logMessages.slice(-added))
  }
  return structured({ logMessages: rows })
}

function checkPrivate(views, side) {
  for (const v of views) {
    assert.equal(v.side, side)
    assert(v[other(side)].hand.every(card => !card.id))
    assert(!v.corp.deckOrder && !v.runner.deckOrder)
    if (v.decision !== side) assert.deepEqual(v.actions, [])
    assert(v.logMessages.every(line => validMessageData(line.message)))
    if (v.log) assert.equal(v.log.length, v.logMessages.length)
  }
  const accesses = views.filter(v => v.phase === 'access')
  assert(accesses.length > 0)
  for (const view of accesses) {
    if (side === 'runner') {
      assert(view.focus?.id)
      assert.equal(view.accessing?.id, view.focus.id)
    } else {
      assert.equal(view.focus, undefined)
      assert.equal(view.accessing, undefined)
    }
  }
  const disclosures = views.flatMap(view => (view.events ?? []).filter(e => e.kind === 'run' && e.access))
  if (side === 'corp') assert.deepEqual(disclosures, [])
  else for (const view of accesses) {
    const disclosure = view.events.find(e => e.kind === 'run' && e.access?.id === view.focus.id)
    assert(disclosure)
    const index = disclosure.at - (view.logCount - view.logMessages.length) - 1
    assert.equal(view.logMessages[index]?.kind, 'run')
  }
}

async function recordings(peer, match, side, views) {
  const replay = (perspective, extras) => peer.send('replay', { match, perspective, ...extras })
  await assert.rejects(replay(other(side)), /shared/)
  await assert.rejects(replay('omni'), /share/)
  const original = await replay(side)
  const compressed = await replay(side, { formatVersion: compactReplayVersion, compression: 'gzip' })
  assert.equal(compressed.encoding, 'gzip')
  assert.deepEqual(recordingData((await openReplay(compressed)).tape), recordingData(original))
  const current = await replay(side, { formatVersion: playbackVersion, compression: 'gzip' })
  assert.equal(current.encoding, 'gzip')
  const { tape } = await openReplay(current)
  assert.equal(tape.perspective, side)
  assert(tape.moves.some(m => m.kind === 'private' && m.actor === other(side)))
  for (const recording of [original, tape]) {
    checkPrivate(recording.views, side)
    assert.equal(recording.views.length, views.length)
    for (const [i, recorded] of recording.views.entries()) {
      assert.deepEqual(recorded.actions, [])
      assert.deepEqual(board(recorded), board(views[i]), side + ' board at position ' + i)
    }
  }
  return { original: recordingData(original), tape: recordingData(tape) }
}

async function openStarter(t) {
  const isolated = await testDB(t)
  const { db } = isolated
  const schema = (await db.query('SELECT current_schema() AS name')).rows[0].name
  assert.match(schema, /^nr_test_[0-9a-f]{32}$/)
  const server = await localServer(t, { PATH: '/usr/bin:/bin', DATABASE_URL: isolated.url }, isolated)
  const connect = () => both(side => server.peer(side === 'corp' ? 'north' : 'south'))
  const peers = await connect()
  await optOutOfReplaySharing(db, peers.corp, peers.runner)
  const room = await peers.corp.send('room', { format: 'starter', side: 'corp', private: true, spectators: 'off' })
  await peers.runner.send('join', { room, side: 'runner' })
  await both(side => peers[side].send('ready', { room, ready: true }))
  const { match } = await peers.corp.send('inspect', { room })
  assert(match)
  return { db, server, connect, peers, match }
}

test('seat-private native timelines survive restart, branch from the selected parent and reject tampering',
  { timeout: 60000 }, async t => {
    const { db, server, connect, match, peers: initial } = await openStarter(t)
    let peers = initial
    const { stamp, watch, history } = session(match)
    const read = () => both(side => watch(peers[side]))
    const seen = [await read()]
    const last = () => seen.at(-1)
    const offer = (side, kind, server) => {
      const action = last()[side].view.actions.find(a => a.kind === kind && (!server || a.server === server))
      assert(action, 'missing ' + side + ' ' + kind)
      return action.key
    }
    const play = async (side, key) => {
      const rev = await peers[side].send('move', { ...stamp(last()[side]), key })
      const next = await read()
      for (const seat of sides) assert.equal(next[seat].step, rev)
      seen.push(next)
    }
    const move = (side, kind, server) => play(side, offer(side, kind, server))
    const archive = () => both(async side => {
      const peer = peers[side], views = seen.map(pair => pair[side].view)
      checkPrivate(views, side)
      const lines = await peer.send('log', { ...stamp(last()[side]), structured: true })
      const log = structured({ logMessages: lines })
      const decisions = (await history(peer)).map(({ label, event, ...point }) => {
        assert(validMessageData(point.labelMessage))
        if (event !== undefined) assert(point.eventMessage)
        if (point.eventMessage) {
          const [line] = structured({ logMessages: [point.eventMessage] }).logMessages
          assert(validMessageData(line.message), JSON.stringify({ rev: point.rev, line }))
          point.eventMessage = line
        }
        return point
      })
      assert.deepEqual(log, transcript(views))
      assert.deepEqual(decisions.map(d => d.rev), seen.slice(0, -1).map(pair => pair[side].step))
      const replays = last()[side].brief.winner && await recordings(peer, match, side, views)
      return { log, decisions, replays }
    })
    const resume = async () => {
      const before = await archive()
      await server.restart()
      peers = await connect()
      const resumed = await read()
      for (const side of sides) assert.deepEqual(snapshot(resumed[side]), snapshot(last()[side]))
      assert.deepEqual(await archive(), before)
    }

    await move('corp', 'keep')
    await move('runner', 'keep')
    for (let i = 0; i < 3; ++i) await move('corp', 'credit')
    await move('corp', 'end-turn')
    if (last().corp.view.actions.length) await play('corp', last().corp.view.actions[0].key)
    const fork = last(), oldKey = offer('runner', 'run', 'rd')
    await play('runner', oldKey)
    await move('runner', 'continue')
    const abandoned = last()
    await resume()

    await peers.corp.send('rewind', { ...stamp(abandoned.corp), to: fork.corp.step })
    const pending = await watch(peers.runner)
    await peers.runner.send('answer', { ...stamp(pending), proposal: pending.rewind.proposal, agree: true })
    const rewound = await read()
    for (const side of sides) {
      assert.equal(rewound[side].step, fork[side].step)
      assert.equal(rewound[side].brief.branch, fork[side].brief.branch + 1)
      assert.deepEqual(board(rewound[side].view), board(fork[side].view))
    }
    await assert.rejects(peers.runner.send('log', stamp(abandoned.runner)), /rewound/)
    await assert.rejects(peers.runner.send('move', { ...stamp(rewound.runner), key: oldKey }))
    seen.splice(seen.indexOf(fork), Infinity, rewound)
    await move('runner', 'credit')
    const child = last().runner.step
    const { rows: [saved] } = await db.query('SELECT parent,frame FROM native_steps WHERE id=$1 AND rev=$2', [match, child])
    assert.equal(saved.parent, fork.runner.step)
    assert(child > abandoned.runner.step && abandoned.runner.step > fork.runner.step)
    await move('runner', 'run', 'rd')
    await move('runner', 'continue')
    const access = last().runner
    assert.equal(access.view.phase, 'access')
    await resume()
    await play('runner', access.view.actions[0].key)
    await play('corp', 'concede')
    await resume()

    // A plausible older revision is still the wrong parent. A damaged child
    // must also fail even when the head and opening are perfectly intact.
    const replace = ({ parent, frame }) => db.query(
      'UPDATE native_steps SET parent=$1,frame=$2 WHERE id=$3 AND rev=$4', [parent, frame, match, child])
    const damaged = Buffer.from(saved.frame)
    damaged[damaged.length - 1] ^= 1
    for (const altered of [{ ...saved, parent: abandoned.runner.step }, { ...saved, frame: damaged }]) {
      try {
        assert.equal((await replace(altered)).rowCount, 1)
        await assert.rejects(history(peers.corp), /recording/)
        await assert.rejects(peers.runner.send('replay', { match, perspective: 'runner' }), /recording/)
      } finally {
        await replace(saved)
      }
    }
    assert.deepEqual((await history(peers.corp)).map(d => d.rev), seen.slice(0, -1).map(pair => pair.corp.step))
  })

test('a private turn pass and its cancellation survive a restart without changing the other seat',
  { timeout: 60000 }, async t => {
    const { server, connect, match, peers: initial } = await openStarter(t)
    let peers = initial
    const { stamp, watch, move } = session(match)
    // Reach a genuine Smart stop by installing one facedown root. Any
    // agenda or asset suffices, without controlling the server's shuffle.
    let installed = false
    for (let i = 0; i < 170; i++) {
      const north = await watch(peers.corp)
      const side = north.view.decision
      const state = side === 'corp' ? north : await watch(peers.runner)
      const menu = state.view.actions
      if (installed && side === 'corp' && state.view.window === 'start-window') break
      const find = kind => menu.find(a => a.kind === kind)
      const root = side === 'corp' && !installed && menu.find(a =>
        a.kind === 'play' && a.server === 'new' && ['agenda', 'asset'].includes(cards[a.id]?.type))
      const choice = root || find('keep') || find('continue') ||
        (side === 'corp' && !installed && find('draw')) || find('credit') || find('end-turn') || menu[0]
      assert(choice, 'Expected a legal move while seeking a concealed installation')
      if (root) installed = true
      await peers[side].send('move', { ...stamp(state), key: choice.key })
    }
    const start = await watch(peers.corp)
    assert(installed)
    const pass = start.view.actions.find(a => a.keepTurnPass)
    assert(pass)
    const plan = { ...stamp(start), key: 'keep-turn/' + pass.key, keepTurnPass: true }
    await assert.rejects(peers.corp.send('move', { ...plan, key: pass.key }))
    await assert.rejects(peers.corp.send('move', { ...plan, keepTurnPass: undefined }))
    await peers.corp.send('move', plan)
    const kept = await watch(peers.corp)
    assert.deepEqual(kept.view.turnPasses, ['corp'])
    const waiting = await watch(peers.runner)
    assert(!waiting.view.turnPasses)
    await server.restart()
    peers = await connect()
    assert.deepEqual((await watch(peers.corp)).view.turnPasses, ['corp'])
    await assert.rejects(move(peers.runner, 'forget-turn/corp'))
    await move(peers.corp, 'forget-turn/corp')
    await assert.rejects(move(peers.corp, 'forget-turn/corp'))
    assert.deepEqual(structured((await watch(peers.runner)).view), structured(waiting.view))
    await server.restart()
    peers = await connect()
    const cancelled = await watch(peers.corp)
    assert.equal(cancelled.brief.revision, kept.brief.revision)
    // The owner's pending cancellation masks the pass on the saved frame.
    // The next committed move clears the override (server/model.ts).
    assert.deepEqual(cancelled.view.turnPasses, [])
    await move(peers.corp, 'credit')
    assert.equal((await watch(peers.corp)).view.turnPasses, undefined)
    assert.equal((await watch(peers.runner)).view.turnPasses, undefined)
    await move(peers.corp, 'concede')
    const tape = await peers.corp.send('replay', { match, perspective: 'corp' })
    assert.doesNotMatch(JSON.stringify(tape), /keepTurnPass|turnPasses|forget-turn/)
  })
