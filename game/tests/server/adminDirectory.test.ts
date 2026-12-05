import assert from 'node:assert/strict'
import test, { type TestContext } from 'node:test'
import { adminPageSize, type AdminPage, type AdminRequest } from '../../admin.ts'
import { matchStore } from '../../server/matchStore.ts'
import { localServer, session } from './testServer.ts'

async function directory(t: TestContext) {
  const { db, peer } = await localServer(t)
  const admin = await peer('Moderator'), corp = await peer('Alice'), runner = await peer('Bob')
  await db.query("INSERT INTO admin_accounts SELECT owner FROM accounts WHERE username='Moderator'")
  const room = await corp.send('room', { format: 'starter', side: 'corp', private: true, title: 'Hidden 100% room' })
  await runner.send('join', { room, side: 'runner' })
  for (const player of [corp, runner]) await player.send('ready', { room, ready: true })
  const { match } = await corp.send('inspect', { room })
  const browse = (section: AdminRequest['section'], fields: Partial<AdminRequest> = {}): Promise<AdminPage> =>
    admin.send('adminDirectory', { section, query: '', page: 0, ...fields })
  return { admin, corp, db, match, browse }
}

test('admin history uses stable account links and keeps expired results separate from retained recordings', async t => {
  const { db, match, browse } = await directory(t)
  const store = matchStore(db)
  const live = await store.get('matches', match)
  const { corp } = live.seats
  const solo = {
    ...live, room: undefined, title: 'Training', at: 1,
    seats: { corp, runner: { owner: 'AI', name: 'Apprentice', ready: true } },
  }
  const ids = Array.from({ length: adminPageSize }, (_, i) => 'game-' + String(i).padStart(3, '0'))
  for (const id of ids) await store.save({ ...solo, id, winner: 'corp' })
  await store.save({ ...solo, id: 'pruned', winner: 'corp', replayExpired: true })
  await store.save({ ...solo, id: 'due', winner: 'corp', replayExpiresAt: 2 })
  const guest = { ...solo, seats: { ...solo.seats, corp: { ...corp, owner: 'anonymous', name: 'Guest', account: false } } }
  await store.save({ ...guest, id: 'current' })
  await store.save({ ...guest, id: 'gone', guestExpiresAt: 2 })

  const users = (await browse('users')).users
  assert.equal(users.find(u => u.name === 'Moderator')?.role, 'admin')
  const alice = users.find(u => u.name === 'Alice')!
  assert.equal(alice.role, 'player')
  assert.equal(alice.games, ids.length + 3)
  const { games, total } = await browse('live')
  assert.equal(total, 2)
  assert.deepEqual(games.map(g => g.id), [match, 'current'])
  assert.equal(games[0].private, true)
  assert.equal(games[0].corpId, alice.id)
  assert.equal(games[1].solo, true)
  assert.equal(games[1].corpId, undefined)
  assert.equal((await browse('replays', { query: '%' })).games.length, 1)
  assert.equal((await browse('replays', { query: '@bOB' })).games[0].id, match)
  for (const secret of [live.seed, live.room!, corp.owner, 'offworld_office'])
    assert.ok(!JSON.stringify({ users, games }).includes(secret))

  const first = await browse('replays'), next = await browse('replays', { page: 1 })
  assert.equal(first.total, adminPageSize + 2)
  assert.equal(first.more, true)
  assert.equal(next.more, false)
  assert.deepEqual([...first.games, ...next.games].map(g => g.id), [match, ...ids.toReversed(), 'current'])
  await db.query("UPDATE accounts SET username='Alicia' WHERE username='Alice'")
  const history = await browse('replays', { user: alice.id, query: 'training', page: 1 })
  assert.equal(history.account?.name, 'Alicia')
  assert.equal(history.account?.id, alice.id)
  assert.equal(history.total, ids.length + 2)
  assert.equal(history.account?.games, alice.games)
  assert.equal(history.games.length, 2)
  assert.ok(history.games.every(g => g.corpId === alice.id && g.corp === 'Alice'))
  assert.deepEqual((await browse('replays', { user: alice.id, query: 'pruned' })).games.map(g => g.expired), [true])
  const missing = await browse('replays', { user: alice.id, query: 'unknown', page: 99 })
  assert.equal(missing.account?.games, alice.games)
  assert.deepEqual([missing.total, missing.page, missing.more, missing.games], [0, 0, false, []])
  await assert.rejects(browse('replays', { user: '0'.repeat(64) }), /unavailable/)

  // The creation cutoff excludes a later insert, but must not bring an
  // expired guest or recording back to life as of that earlier date.
  const before = await browse('replays', { asOf: 1 })
  await store.save({ ...solo, id: 'later', at: 2 })
  const after = await browse('replays', { asOf: before.asOf, page: 99999999 })
  assert.deepEqual([after.total, after.page, after.more], [adminPageSize + 1, 1, false])
  assert.deepEqual([...before.games, ...after.games].map(g => g.id), [...ids.toReversed(), 'current'])
  assert.equal((await browse('replays')).total, first.total + 1)
})

test('admin paging includes tied creation timestamps, excludes newer inserts and clamps after a last-row closure', async t => {
  const { db, admin, browse } = await directory(t)
  const asOf = Date.now() - 60_000
  const stamp = new Date(asOf)
  const count = adminPageSize + 1
  // pg timestamps retain fractions of a millisecond beyond Date precision.
  await db.query(`
    INSERT INTO accounts(owner, username, recovery, profile, created)
    SELECT 'test-' || i, 'Visitor' || i, 'unused', '{}', $1::timestamptz + interval '999 microseconds'
    FROM generate_series(1, $2::int) i`, [stamp, count])
  const users = await browse('users', { query: 'visitor', asOf })
  assert.equal(users.asOf, asOf)
  assert.equal(users.total, count)
  assert.equal(users.users.length, adminPageSize)
  const next = await browse('users', { query: 'visitor', page: 1, asOf: users.asOf })
  assert.equal(next.users.length, 1)
  assert.equal(new Set([...users.users, ...next.users].map(u => u.id)).size, count)
  await assert.rejects(browse('users', { asOf: -1 }), /Invalid request/)

  await db.query(`
    INSERT INTO bug_reports(id, reporter, description, context, created_at)
    SELECT 'TS-' || lpad(i::text, 3, '0'), 'old', 'Sample', '{"page":"home"}',
      $1::timestamptz + interval '999 microseconds' FROM generate_series(1, $2::int) i`, [stamp, count])
  const first = await browse('reports', { asOf })
  assert.equal(first.total, count)
  assert.equal(first.more, true)
  await db.query(`
    INSERT INTO bug_reports(id, reporter, description, context, created_at)
    VALUES ('TS-later', 'new', 'Sample', '{"page":"home"}', $1)`, [new Date(asOf + 1)])
  const last = await browse('reports', { asOf: first.asOf, page: 1 })
  assert.deepEqual(last.reports.map(r => r.id), ['TS-001'])
  assert.equal((await browse('reports')).total, count + 1)
  await admin.send('adminCloseReport', { report: last.reports[0].id })
  const clamped = await browse('reports', { asOf, page: 1 })
  assert.deepEqual([clamped.page, clamped.total, clamped.more], [0, adminPageSize, false])
  assert.deepEqual(clamped.reports, first.reports)
  // An older submission can join Closed between requests. It should
  // leave Open immediately and enter Closed on the next fresh search.
  assert.equal((await browse('reports', { asOf, closed: true })).total, 0)
  const closed = await browse('reports', { closed: true, query: 'sample', page: 99 })
  assert.deepEqual([closed.page, closed.total, closed.reports[0].id], [0, 1, 'TS-001'])
})

test('an admin can locate the reported position after a rewind and close a report without changing its contents', async t => {
  const { db, match, admin, corp, browse } = await directory(t)
  const { watch, move } = session(match)
  await move(corp, 'concede')
  const end = await watch(corp)
  const report = await corp.send('reportBug', {
    page: 'replay', width: 320, height: 568, description: 'Error at the opening deal.',
    position: { match, branch: end.brief.branch, step: end.step, move: 0, perspective: 'corp' },
  })
  await assert.rejects(corp.send('adminCloseReport', { report }), /Admin access required/)
  // Simulate a previously compacted head with a retained opening deal.
  await db.query("UPDATE steps SET frame=''::bytea WHERE id=$1 AND rev=$2", [match, end.step])
  await db.query("UPDATE accounts SET username='Alicia' WHERE username='Alice'")
  const opened = (await browse('reports', { query: '@alicia' })).reports[0]
  assert.equal(opened.id, report)
  assert.equal(opened.user, (await browse('users', { query: 'Alicia' })).users[0].id)
  assert.equal(opened.context.position?.revision, 0)
  assert.equal(opened.context.position?.recorded, true)
  assert.equal(opened.context.position?.status, 'finished')
  const closed = await admin.send('adminCloseReport', { report })
  assert.equal(await admin.send('adminCloseReport', { report }), closed)
  assert.equal((await browse('reports')).reports.length, 0)
  assert.deepEqual((await browse('reports', { closed: true, query: match })).reports, [{ ...opened, closed }])
  await db.query("UPDATE steps SET frame=''::bytea WHERE id=$1", [match])
  assert.equal((await browse('reports', { closed: true })).reports[0].context.position?.recorded, false)
  await db.query('DELETE FROM matches WHERE id=$1', [match])
  assert.equal((await browse('reports', { closed: true })).reports[0].context.position?.status, 'expired')
})
