// From game/ after building trace7-server and browser assets:
// ./postgres run node rust/nativeTest.mjs [--debug]
// The child has no Bun or Node dependencies. Keep its entire environment
// explicit, including the checkout's Unix socket and one disposable schema.
import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { createHash, randomBytes, randomUUID } from 'node:crypto'
import { once } from 'node:events'
import { lstatSync, readFileSync } from 'node:fs'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { deflateSync } from 'node:zlib'
import pg from 'pg'
import WebSocket from 'ws'

const game = fileURLToPath(new URL('../', import.meta.url))
const socket = game + '.postgres'
const local = 'postgresql://nr_game@localhost:55431/netrunner?host=' + Buffer.from(socket).toString('hex').replace(/../g, '%$&')
if (process.env.DATABASE_URL !== local || !lstatSync(socket).isDirectory())
  throw Error('Run ./postgres run node rust/nativeTest.mjs with DATABASE_URL unset. Only this checkout’s PostgreSQL socket is allowed.')
if (process.argv.length > 3 || (process.argv[2] && process.argv[2] !== '--debug'))
  throw Error('Usage: node rust/nativeTest.mjs [--debug]')
const binary = game + 'rust/target/' + (process.argv[2] ? 'debug' : 'release') + '/trace7-server'
const digest = value => createHash('sha256').update(value).digest('hex')
const token = () => randomBytes(32).toString('hex')
const sides = ['corp', 'runner']
const options = { format: 'starter', side: 'corp', private: true, spectators: 'off' }

async function within(task, label) {
  let timer
  const expired = new Promise((_, reject) => {
    timer = setTimeout(() => reject(Error('Timed out waiting for ' + label)), 10_000)
  })
  try { return await Promise.race([task, expired]) } finally { clearTimeout(timer) }
}

async function boot(url) {
  const proc = spawn(binary, [], {
    cwd: game, stdio: ['ignore', 'pipe', 'inherit'],
    env: { PATH: '/usr/bin:/bin', HOST: '127.0.0.1', PORT: '0', DATABASE_URL: url },
  })
  const sockets = new Set()
  const exit = once(proc, 'exit')
  async function stop() {
    for (const ws of sockets) ws.terminate()
    if (proc.exitCode === null && !proc.signalCode) proc.kill('SIGTERM')
    try {
      const [code] = await within(exit, 'clean shutdown')
      assert.equal(code, 0)
    } finally {
      if (proc.exitCode === null && !proc.signalCode) proc.kill('SIGKILL')
    }
  }
  try {
    const [line] = await within(Promise.race([
      once(proc.stdout, 'data'),
      exit.then(() => { throw Error('Rust server exited before listening') }),
    ]), 'server ready')
    const origin = String(line).match(/http:\/\/127\.0\.0\.1:\d+/)?.[0]
    assert(origin, 'server must listen on loopback')
    return { stop, connect: auth => connect(origin, sockets, auth) }
  } catch (e) {
    if (proc.pid && proc.exitCode === null) await stop()
    throw e
  }
}

class Rejected extends Error {}

async function connect(origin, sockets, { user, cookie, token }) {
  const ws = new WebSocket(origin.replace('http:', 'ws:'), { origin, headers: cookie ? { cookie } : {} })
  sockets.add(ws)
  const pending = new Set()
  function next(accept, label) {
    let listener
    const task = new Promise((resolve, reject) => {
      listener = { accept, resolve, reject }
      pending.add(listener)
    })
    return within(task, label).finally(() => pending.delete(listener))
  }
  ws.on('message', raw => {
    const msg = JSON.parse(raw.toString())
    for (const item of pending) if (item.accept(msg)) item.resolve(msg)
  })
  ws.on('close', code => {
    sockets.delete(ws)
    for (const item of pending) item.reject(Error('Unexpected WebSocket close ' + code))
  })
  await within(once(ws, 'open'), 'WebSocket')
  const hello = next(m => !!m.hello, 'hello')
  ws.send(JSON.stringify({ op: 'hello', protocol: 1, user, token }))
  const { connectionId } = await hello
  assert(connectionId)
  return {
    connectionId,
    async request(op, payload = {}, id = randomUUID()) {
      const result = next(m => m.id === id, op)
      ws.send(JSON.stringify({ op, ...payload, id }))
      const reply = await result
      if (reply.error) throw new Rejected(reply.error)
      return reply.value
    },
    async watchSettled(match) {
      // A watch can arrive before the AI keeps its opening hand or finishes
      // a visible play. Listen before subscribing so neither update is lost.
      const settled = board => board?.brief.id === match && (
        board.brief.winner || board.opponentSteps === 'paused' || board.view.decision === board.brief.side
      )
      const id = randomUUID()
      const result = next(m => m.id === id ? m.error || settled(m.value) : settled(m.snapshot),
        'opponent pause or human decision')
      ws.send(JSON.stringify({ op: 'watch', match, id }))
      const reply = await result
      if (reply.error) throw new Rejected(reply.error)
      return reply.snapshot ?? reply.value
    },
    async revision(match, revision) {
      const event = await next(m => m.snapshot?.brief.id === match && m.snapshot.brief.revision === revision,
        'unsolicited board revision ' + revision)
      return event.snapshot
    },
  }
}

// Like tests/server/testServer.ts, provision real session hashes in this
// schema. Multiplayer requires an account, never a guest-provided name.
async function account(db, user) {
  const owner = digest(token()), secret = randomBytes(32).toString('base64url')
  await db.query("INSERT INTO accounts(owner,username,recovery,profile,auto_share_replay) VALUES($1,$2,$3,'{}',false)",
    [owner, user, digest(token())])
  await db.query("INSERT INTO sessions(token,owner,expires) VALUES($1,$2,now()+interval '1 hour')",
    [digest(secret), owner])
  return { user, cookie: 'netrunner=' + secret }
}

function privateBoards(boards) {
  for (const [i, member] of sides.entries()) {
    const { view } = boards[i]
    assert.equal(view.side, member)
    assert(view[member].hand.length > 0 && view[member].hand.every(card => card.id))
    assert(view[sides[1 - i]].hand.every(card => !card.id), 'opposing hand disclosed')
    if (view.decision !== member) assert.equal(view.actions.length, 0)
  }
}

function stamp({ brief: { id: match, branch, revision } }) {
  return { match, branch, revision }
}

function openingMove(board, kind = 'keep') {
  const key = board.view.actions.find(action => action.kind === kind)?.key
  assert.match(key, /^\d+\.[\w-]{43}$/)
  return { ...stamp(board), key }
}

async function solo([guest, outsider]) {
  const deck = JSON.parse(readFileSync(game + 'data/decks.json', 'utf8'))['starter-runner']
  const match = await guest.request('solo', {
    side: 'runner', deck, enemy: 'starter-corp', level: 1, opponentSteps: true,
  })
  const watch = () => guest.request('watch', { match })
  const first = await guest.watchSettled(match)
  assert.equal(first.brief.side, 'runner')
  await assert.rejects(outsider.request('watch', { match }), Rejected)
  await guest.request('move', openingMove(first))
  const paused = await guest.watchSettled(match)
  assert.equal(paused.opponentSteps, 'paused')
  assert.equal(paused.view.decision, 'corp')
  assert.equal(paused.view.actions.length, 0)
  await guest.request('opponentNext', stamp(paused))
  const next = await watch()
  assert.equal(next.brief.revision, paused.brief.revision + 1)
  assert.equal(next.brief.at, first.brief.at)
  assert.equal(next.undo, false)
  await assert.rejects(guest.request('move', { ...stamp(next), key: 'undo' }), Rejected)
  await assert.rejects(guest.request('opponentNext', stamp(paused)), Rejected)
}

async function rewind(corp, runner, board, original) {
  const { match } = stamp(board)
  await corp.request('rewind', { ...stamp(board), to: original.step })
  const pending = await runner.request('watch', { match })
  assert.equal(pending.step, board.step)
  assert.equal(pending.rewind.by, 'corp')
  const answer = { ...stamp(pending), proposal: pending.rewind.proposal, agree: true }
  await assert.rejects(corp.request('answer', answer), Rejected)
  await assert.rejects(runner.request('move', openingMove(pending)), Rejected)
  await runner.request('answer', answer)
  await assert.rejects(runner.request('answer', answer), Rejected)
  const restored = await corp.request('watch', { match })
  assert.equal(restored.step, original.step)
  assert.equal(restored.brief.branch, original.brief.branch + 1)
  assert.deepEqual(restored.view.corp.hand, original.view.corp.hand)
  assert.notEqual(openingMove(original).key, openingMove(restored).key)
  await assert.rejects(corp.request('move', { ...stamp(restored), key: openingMove(original).key }), Rejected)
  const revision = await corp.request('move', openingMove(restored))
  return { ...stamp(restored), revision }
}

async function privacy(member, visitor) {
  const own = await member.request('playerCard')
  assert.equal(own.privacy.audience, 'private')
  assert.equal(own.multi.both.wins, 1)
  const update = { revision: own.revision, privacy: { ...own.privacy, audience: 'link', multi: true } }
  await member.request('setPlayerPrivacy', update)
  await assert.rejects(member.request('setPlayerPrivacy', update), Rejected)
  const { key, revision } = await member.request('playerCard')
  assert(key)
  const summary = await visitor.request('visitPlayerCard', { key })
  assert.equal(summary.multi.both.wins, 1)
  assert(!summary.multi.both.gamesRecent && !summary.key && !summary.privacy)
  await member.request('setPlayerPrivacy', { revision, privacy: own.privacy })
  assert.equal(await visitor.request('visitPlayerCard', { key }), null)
}

async function reports(db, north, south, result, outsider) {
  const request = { description: '  Seat\r\nissue  ', width: 390, height: 844, page: 'replay' }
  const position = { match: result.brief.id, branch: result.brief.branch, step: result.step,
    perspective: 'corp', move: 1, formatVersion: 3 }
  const payload = { ...request, fullKey: 'private', position: { ...position, hidden: 'private' } }
  const browse = { section: 'reports', query: '@north', page: 90, kind: 'match' }
  await assert.rejects(south.request('adminDirectory', browse), /Admin access/)
  await assert.rejects(outsider.request('reportBug', payload), /unavailable/)
  await assert.rejects(south.request('reportBug', payload), /unavailable/)
  await assert.rejects(north.request('reportBug', { ...request, description: '🌱'.repeat(1501) }), /3000/)
  await assert.rejects(north.request('reportBug', { ...request, description: 'a\u202eb' }), /unsupported/)
  const id = randomUUID()
  const report = await north.request('reportBug', payload, id)
  assert.match(report, /^TS-[A-F0-9]{16}$/)
  assert.equal(await north.request('reportBug', payload, id), report)
  await db.query("INSERT INTO admin_accounts SELECT owner FROM accounts WHERE username='South'")
  const inbox = await south.request('adminDirectory', browse)
  assert.equal(inbox.total, 1)
  assert.equal(inbox.page, 0)
  const [row] = inbox.reports
  assert.equal(row.id, report)
  assert.equal(row.description, 'Seat\nissue')
  assert.equal(row.reporter, 'North')
  assert.equal(JSON.stringify(row).includes('private'), false)
  assert.deepEqual(row.context.position, { ...position, side: 'corp', recorded: true, status: 'finished',
    revision: result.step - 1 })
  const close = randomUUID()
  const closed = await south.request('adminCloseReport', { report }, close)
  assert.equal((await south.request('adminDirectory', { ...browse, closed: true })).reports[0].closed, closed)
  await db.query('DELETE FROM admin_accounts')
  await assert.rejects(south.request('adminCloseReport', { report }, close), /Admin access/)
  await assert.rejects(south.request('adminDirectory', browse), /Admin access/)

  // A portable legacy replay skips timing controls, preserving the actual
  // revision and pinning only the ancestry of the captured branch.
  const { rows: [player] } = await db.query("SELECT owner FROM accounts WHERE username='North'")
  const legacy = { id: 'prior', title: 'Test', version: 'old', at: 10, branch: 0, revision: 4, head: 4,
    shares: [], votes: [], seats: { corp: { name: 'North', owner: player.owner }, runner: { name: 'AI', owner: 'AI' } },
    winner: 'corp' }
  await db.query("INSERT INTO matches(id,c,r,data) VALUES('prior',$1,'AI',$2)", [player.owner, legacy])
  for (const [rev, parent, kind] of [[0, -1, 'opening'], [1, 0, 'preference'], [2, 1, 'draw'], [3, 1, 'keep'], [4, 3, 'concede']]) {
    const frame = Buffer.concat([Buffer.from('T7\x03'), deflateSync(JSON.stringify({ formatVersion: 3, playback: { kind } }))])
    await db.query("INSERT INTO steps(id,rev,parent,frame) VALUES('prior',$1,$2,$3)", [rev, parent, frame])
  }
  const earlier = { ...request, position: { ...position, match: 'prior', branch: 0, step: 4 } }
  await assert.rejects(outsider.request('reportBug', earlier), /unavailable/)
  const prior = await north.request('reportBug', earlier)
  assert.equal((await db.query('SELECT context FROM bug_reports WHERE id=$1', [prior])).rows[0].context.position.revision, 3)
  const pinned = await db.query("SELECT rev FROM steps WHERE id='prior' AND reported ORDER BY rev")
  assert.deepEqual(pinned.rows.map(r => r.rev), [0, 1, 3, 4])
  await db.query("UPDATE matches SET data=$1 WHERE id='prior'", [{ ...legacy, replayExpiresAt: 1 }])
  await assert.rejects(north.request('reportBug', earlier), /unavailable/)
  await db.query("INSERT INTO admin_accounts SELECT owner FROM accounts WHERE username='South'")
  const expired = await south.request('adminDirectory', { ...browse, sort: 'oldest', query: 'prior' })
  assert.equal(expired.reports[0].context.position.status, 'expired')
  assert.equal(expired.reports[0].context.position.recorded, false)
  await db.query(`INSERT INTO bug_reports(id,reporter,description,context)
    SELECT n::text,reporter,'limit','{}' FROM bug_reports CROSS JOIN generate_series(1,8) n WHERE id=$1`, [prior])
  await assert.rejects(north.request('reportBug', request), /24 hours/)
  assert.equal(await north.request('reportBug', payload, id), report)
  assert.equal((await db.query('SELECT 1 FROM bug_report_mail')).rowCount, 0)
}

test('native server authorizes and restores both seats without a JS worker', { timeout: 60_000 }, async t => {
  const schema = 'nr_test_' + randomUUID().replaceAll('-', '')
  const url = local + '&options=-csearch_path%3D' + schema
  const db = new pg.Client({ connectionString: url, connectionTimeoutMillis: 3000 })
  await db.connect()
  let server, created = false
  t.after(async () => {
    try { await server?.stop() } finally {
      try { if (created) await db.query('DROP SCHEMA ' + schema + ' CASCADE') }
      finally { await db.end() }
    }
  })
  await db.query('CREATE SCHEMA ' + schema)
  created = true
  assert.equal((await db.query('SELECT current_schema()')).rows[0].current_schema, schema)
  server = await boot(url)
  const guests = await Promise.all(sides.map(() => server.connect({ token: token() })))
  for (const guest of guests) await assert.rejects(guest.request('room', options), /sign in/i)
  await assert.rejects(guests[0].request('reportBug'), /sign in/i)
  await solo(guests)

  const accounts = [await account(db, 'North'), await account(db, 'South')]
  const players = () => Promise.all(accounts.map(auth => server.connect(auth)))
  let [corp, runner] = await players()
  const room = await corp.request('room', options)
  await runner.request('join', { room, side: 'runner' })
  for (const p of [corp, runner]) await p.request('ready', { room, ready: true })
  const { match } = await corp.request('inspect', { room })
  assert(match)
  await assert.rejects(guests[0].request('watch', { match }), Rejected)
  const watch = () => Promise.all([corp, runner].map(p => p.request('watch', { match })))
  const opening = await watch()
  privateBoards(opening)
  // Redrawing discloses new cards, so rewinding it requires the other seat's consent.
  const move = openingMove(opening[0], 'mulligan')
  const { revision, branch, key } = move
  await assert.rejects(runner.request('move', move), Rejected)
  const forged = key.replace(/\.(.)/, (_, first) => first === 'A' ? '.B' : '.A')
  await assert.rejects(corp.request('move', { ...move, key: forged }), Rejected)
  await assert.rejects(corp.request('move', { ...move, branch: branch + 1 }), Rejected)
  await assert.rejects(corp.request('move', { ...move, revision: revision + 1, key: 'concede' }), Rejected)
  const request = { ...move, connectionId: corp.connectionId }
  const id = randomUUID()
  const [ack, ...advanced] = await Promise.all([
    corp.request('move', request, id),
    corp.revision(match, revision + 1),
    runner.revision(match, revision + 1),
  ])
  assert.equal(ack, revision + 1)
  privateBoards(advanced)
  assert.equal(await corp.request('move', request, id), ack)
  await assert.rejects(corp.request('move', { ...request, key: 'concede' }, id), /request id already used/i)
  await assert.rejects(corp.request('move', move), Rejected)
  assert.deepEqual((await watch()).map(b => b.view), advanced.map(b => b.view))

  // Waiting-seat controls must be private and survive a restart without
  // consuming a revision or invalidating the active seat's signed choice.
  const wait = { ...stamp(advanced[0]), key: 'hold' }
  assert.equal(await corp.request('move', wait), ack)
  assert.equal(await corp.request('move', { ...wait, key: 'stop/response/always' }), ack)
  advanced[0].view.holding = true
  advanced[0].view.stops.response = 'always'
  assert.deepEqual((await watch()).map(b => b.view), advanced.map(b => b.view))
  await server.stop()
  server = await boot(url)
  ;[corp, runner] = await players()
  const restored = await watch()
  privateBoards(restored)
  assert.deepEqual(restored.map(b => b.view), advanced.map(b => b.view))
  assert.equal(await corp.request('move', request, id), ack)
  assert.equal((await db.query('SELECT 1 FROM native_steps WHERE id=$1', [match])).rowCount, 2)
  // Random access must authenticate both the selected position and the
  // full checkpoint from which this first delta is reconstructed.
  const frames = (await db.query('SELECT frame FROM native_steps WHERE id=$1 ORDER BY rev', [match])).rows
  assert.deepEqual(frames.map(({ frame }) => frame[3]), [3, 4])
  const setOpening = frame => db.query('UPDATE native_steps SET frame=$1 WHERE id=$2 AND rev=0', [frame, match])
  const altered = Buffer.from(frames[0].frame)
  altered[altered.length - 1] ^= 1
  await setOpening(altered)
  await assert.rejects(corp.request('watch', { match }), Rejected)
  await setOpening(frames[0].frame)
  const replayed = await rewind(corp, runner, restored[0], opening[0])
  const [end,, result] = await Promise.all([
    runner.request('move', { ...replayed, key: 'concede' }),
    runner.revision(match, replayed.revision + 1),
    corp.revision(match, replayed.revision + 1),
  ])
  assert.equal(end, replayed.revision + 1)
  assert.equal(result.brief.winner, 'corp')
  assert.equal(result.view.holding, false, 'rewind must abandon the old private stop')
  // History gives second precision. Expiry uses the authenticated match's
  // full activity timestamp, including the milliseconds within that second.
  const { rows: [finished] } = await db.query('SELECT updated FROM native_matches WHERE id=$1', [match])
  const at = Number(finished.updated)
  assert.equal(result.recordedAt, Math.floor(at / 1000) * 1000)
  assert.equal(result.brief.reopenExpiresAt, at + 30 * 60_000)
  assert.equal(result.brief.replayExpiresAt, at + 90 * 86_400_000)
  for (const [i, p] of [corp, runner].entries()) {
    const { history } = await p.request('history', { match })
    assert.deepEqual(history.map(step => step.side), sides)
    assert.deepEqual(history.map(step => step.rev), [revision, replayed.revision])
    const page = await p.request('matchHistory', { query: '', status: 2, page: 0 })
    assert(page.games.some(g => g.id === match && g.winner === 'corp'))
    await assert.rejects(p.request('replay', { match, perspective: sides[1 - i] }), Rejected)
    const tape = await p.request('replay', { match, perspective: sides[i] })
    assert.equal(tape.views.length, 3)
    for (const view of tape.views) {
      assert.equal(view.side, sides[i])
      assert.equal(view.actions.length, 0)
      assert(view[sides[1 - i]].hand.every(card => !card.id))
    }
  }
  await corp.request('swapRematch', { ...stamp(result), accept: false })
  await assert.rejects(corp.request('inspect', { room }), Rejected)
  await runner.request('swapRematch', { ...stamp(result), accept: true })
  const swapped = await corp.request('inspect', { room })
  assert.equal(swapped.status, 'preparing')
  assert.equal(swapped.side, 'runner')
  assert(!swapped.match && !swapped.seats.runner.ready && !swapped.seats.corp.ready)
  await privacy(corp, runner)
  assert.equal((await db.query('SELECT 1 FROM matches')).rowCount, 0)
  assert.equal((await db.query('SELECT 1 FROM steps')).rowCount, 0)
  await reports(db, corp, runner, result, await server.connect(await account(db, 'Outsider')))
})
