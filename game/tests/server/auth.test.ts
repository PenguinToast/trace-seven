import test from 'node:test'
import assert from 'node:assert/strict'
import { once } from 'node:events'
import { scryptSync } from 'node:crypto'
import pg from 'pg'
import { decks } from '../../catalog.ts'
import { digest } from '../../server/accounts/credentials.ts'
import { serializeProfile } from '../../server/accounts/profile.ts'
import { readTiming, saveTiming } from '../../server/accounts/timing.ts'
import { localServer, nextPush, peerSeat, testDB, verifiedSignup } from './testServer.ts'
import { accountNodes } from './publicServer.ts'

const username = 'medic'
const email = 'medic@example.org'
const password = 'station nineteen'
const token = 'a'.repeat(64)

test('Saved deck names allow complete emoji at the workshop length limit and reject split characters', () => {
  const save = (name: string) => serializeProfile({ custom: { [token]: { ...decks['starter-runner'], name } } })
  assert.doesNotThrow(() => save('a'.repeat(111) + '🌱 (copy)'))
  assert.throws(() => save('a'.repeat(112) + '🌱'[0] + ' (copy)'), /invalid/i)
})

test('Profile writes preserve earned styles while allowing a return to the original printing', () => {
  const id = 'overdrive_switchboard'
  const initial = serializeProfile({ cardStyles: { unlocked: [id], equipped: [id] } }, undefined, [id])
  assert.equal(serializeProfile({}, initial), initial)
  const back = serializeProfile({ cardStyles: { unlocked: [], equipped: [] } }, initial)
  assert.deepEqual(JSON.parse(back).cardStyles, { unlocked: [id], equipped: [] })
  for (const cardStyles of [
    { unlocked: [], equipped: [id] }, { unlocked: ['/custom.webp'], equipped: [] },
    { unlocked: [id], equipped: [id], art: 'https://example.org/a' }, { unlocked: [id, id], equipped: [] }, null,
  ]) assert.throws(() => serializeProfile({ cardStyles }, initial), /Invalid card styles/)
})

test('A printing belongs to one card, grants no rewards and can be reset independently of earned styles', () => {
  const id = 'overdrive_switchboard'
  const cardStyles = { unlocked: [id], equipped: [id] }
  const art = { sure_gamble: '01050', matryoshka: '33094/5' }
  const initial = serializeProfile({ cardStyles, printings: art }, undefined, [id])
  assert.deepEqual(JSON.parse(initial).printings, art)
  assert.deepEqual(JSON.parse(serializeProfile({ printings: {} }, initial)), { cardStyles, printings: {} })
  for (const printings of [
    null, [], { hedge_fund: '01050' }, { sure_gamble: id }, { sure_gamble: '/custom.webp' },
    { sure_gamble: 1050 }, { sure_gamble: null }, { matryoshka: '33094/6' }, JSON.parse('{"__proto__":"01050"}'),
  ]) assert.throws(() => serializeProfile({ printings }, initial), /Unknown profile artwork/)
  assert.throws(() => serializeProfile({ printings: { sure_gamble: '01050' }, cardStyles }), /Invalid card styles/)
})

const data = {
  custom: { ['d'.repeat(64)]: { ...decks['starter-runner'], cards: { cleaver: 1 } } },
  campaign: { id: 'shift', number: 3, phase: 'opening', line: 1, flags: { contact: 'iara' } },
}

function api(origin: () => string) {
  return async (op: string, body?: object, cookie = '', from = origin()) => {
    const res = await fetch(origin() + '/api/' + op, {
      method: body ? 'POST' : 'GET',
      headers: { origin: from, cookie, 'Content-Type': 'application/json' },
      body: body && JSON.stringify(body),
    })
    const session = res.headers.get('set-cookie')
    if (session) {
      assert.match(session, /HttpOnly/i)
      assert.match(session, /SameSite=Strict/i)
    }
    return {
      status: res.status,
      value: await res.json(),
      cookie: session?.split(';')[0] ?? '',
    }
  }
}
const timeout = 20000

test('distinct tips in one match stay learned across devices and older profile saves', async t => {
  const { url, db, signed } = await localServer(t)
  const call = api(url)
  const { cookie } = await call('register', { ...await verifiedSignup(db, username), password, token, data })
  const device = (await call('login', { email, password })).cookie
  const player = await signed(username, cookie)
  const claim = (claimTip: string, match?: string, learned = false, session = cookie) =>
    call('profile', { user: username, claimTip, match, learned }, session)
  const lesson = await player.send('solo', { side: 'runner', runId: 'lessons', level: 0 })
  for (const learned of [true, false]) assert.equal((await claim('card-menu', lesson, learned)).value.claimed, false)
  const match = await player.send('solo', { puzzle: 'pocket-change' })
  assert.equal((await claim('unknown', match)).status, 400)
  assert.equal((await claim('card-menu', match, true)).value.claimed, true)
  // Resume a match on a profile saved while there was a one-tip limit.
  await db.query('UPDATE accounts SET profile=$1 WHERE username=$2', [
    JSON.stringify({ ...data, seenTips: ['card-menu'], tipMatches: [match] }), username,
  ])
  const claims = await Promise.all([claim('program-install', match), claim('program-install', match, false, device)])
  assert.deepEqual(claims.map(r => r.value.claimed).sort(), [false, true])
  assert.equal((await claim('board-jumps', match, false, device)).value.claimed, true)
  const saved = (await call('account', undefined, device)).value
  assert.deepEqual(saved.data, { ...data, seenTips: ['board-jumps', 'card-menu', 'program-install'] })
  assert.equal(saved.version, 4)
  assert.equal((await call('profile', { user: username, version: 4, data: {} }, cookie)).status, 200)
  const next = await player.send('solo', { puzzle: 'low-tide' })
  for (const id of saved.data.seenTips) assert.equal((await claim(id, next)).value.claimed, false)
  assert.equal((await claim('run-drag', match, false, device)).value.claimed, true)
  // Lessons have their own pace. Two devices in different AI games
  // still get just one chance to introduce the shared setting.
  assert.equal((await claim('opponent-moves', lesson)).value.claimed, false)
  const pace = await Promise.all([claim('opponent-moves', match), claim('opponent-moves', next, false, device)])
  assert.deepEqual(pace.map(r => r.value.claimed).sort(), [false, true])
  // The Multiplayer spotlight can appear before a player has taken a seat.
  assert.equal((await claim('keyboard-hints')).value.claimed, false)
  assert.equal((await claim('discord', lesson)).value.claimed, false)
  const invitations = await Promise.all([claim('discord'), claim('discord', undefined, false, device)])
  assert.deepEqual(invitations.map(r => r.value.claimed).sort(), [false, true])
  assert.equal((await claim('discord')).value.claimed, false)
})

test('Timing defaults merge per setting and side without conflicting with older profile saves', async t => {
  const database = await testDB(t)
  const { db, peer, url } = await localServer(t, {}, database)
  const { cookie } = await peer(username)
  const { owner } = peerSeat(username)
  const other = new pg.Client({ connectionString: database.url })
  await other.connect()
  try {
    const call = api(url)
    const initial = (await call('account', undefined, cookie)).value
    await Promise.all([
      saveTiming(db, owner, 'runner', { name: 'program-install', mode: 'always' }),
      saveTiming(other, owner, 'runner', { name: 'response', mode: 'able' }),
    ])
    await saveTiming(db, owner, 'corp', { manualWindows: true })
    await assert.rejects(saveTiming(db, owner, 'corp', { name: 'program-install', mode: 'always' }))
    await assert.rejects(saveTiming(db, owner, 'runner', { name: 'program-install', mode: 'pass' }))
    assert.equal((await call('profile', { user: username, version: initial.version, data }, cookie)).status, 200)
    assert.deepEqual((await call('account', undefined, cookie)).value.data, data)
    assert.deepEqual(await readTiming(db, owner, 'corp'), { manualWindows: true, stops: {} })
    assert.deepEqual(await readTiming(db, owner, 'runner'),
      { manualWindows: false, stops: { 'program-install': 'always', response: 'able' } })
    await saveTiming(db, owner, 'runner', { name: 'response', mode: 'smart' })
    assert.deepEqual((await readTiming(db, owner, 'runner'))?.stops, { 'program-install': 'always' })
    await saveTiming(db, owner, 'corp', { manualWindows: false })
    assert.equal(await readTiming(db, owner, 'corp'), undefined)
  } finally {
    await other.end()
  }
})

test('a replay opt-out survives a profile rewrite by an older client or server', async t => {
  const { url, db } = await localServer(t)
  const call = api(url)
  const { cookie } = await call('register', { ...await verifiedSignup(db, username), password, token, data: {} })
  const save = (version: number, data: object) => call('profile', { user: username, version, data }, cookie)
  assert.equal((await save(1, { autoShareReplay: 'false' })).status, 400)
  assert.deepEqual((await save(1, { autoShareReplay: false })).value, { version: 2, autoShareReplay: false })
  assert.deepEqual((await save(2, data)).value, { version: 3, autoShareReplay: false })
  await db.query("UPDATE accounts SET profile='{}',version=version+1")
  assert.equal((await call('account', undefined, cookie)).value.data.autoShareReplay, false)
  assert.deepEqual((await save(4, { autoShareReplay: true })).value, { version: 5, autoShareReplay: true })
})

test(
  'registration claims a guest’s matches and retires open and returning guest seats',
  { timeout },
  async (t) => {
    const { url, browserGuest, signed, restart, db } = await localServer(t)
    const call = api(url)
    const guest = await browserGuest('', 'a')
    const cardAnimations = { hedge_fund: 'Vault lock', sure_gamble: 'High cards' }
    await db.query("INSERT INTO player_rewards VALUES ($1,'full_house'),($1,'triple_lock')", [digest(token)])
    const match = await guest.send('solo', { side: 'corp', runId: 'lessons', level: 0, cardAnimations })
    const before = await guest.send('watch', { match })

    const closed = once(guest.ws, 'close')
    const claimed = { ...data, cardBack: 'Koi', cardAnimations, cardStyles: { unlocked: ['overdrive_probe'], equipped: ['overdrive_probe'] } }
    const account = await call('register', { ...await verifiedSignup(db, username), password, token, data: claimed })
    assert.equal(account.status, 200)
    assert.equal((await closed)[0], 4001)
    const returning = await browserGuest('', 'a')
    assert.equal((await once(returning.ws, 'close'))[0], 4001)
    assert.equal((await call('register', { ...await verifiedSignup(db, 'other'), password, token, data })).status, 409)

    await restart()
    const owner = await signed(username, account.cookie)
    const restored = await owner.send('watch', { match })
    assert.deepEqual(restored.view, before.view)
    assert.equal(restored.cardAnimations, undefined)
    assert.deepEqual((await call('account', undefined, account.cookie)).value, {
      user: username, email, hasPassword: true, accountId: account.value.accountId,
      version: 1,
      data: claimed,
    })

    const other = await call('register', { ...await verifiedSignup(db, 'other'), password, token: 'b'.repeat(64), data: {} })
    const stranger = await signed('other', other.cookie)
    await assert.rejects(stranger.send('watch', { match }))
    const staleTab = await signed(username, other.cookie)
    assert.equal((await once(staleTab.ws, 'close'))[0], 4001)
    assert.equal((await call('profile', { user: username, version: 1, data }, other.cookie)).status, 401)
    assert.deepEqual((await call('account', undefined, other.cookie)).value.data, {})
  },
)

test(
  'concurrent saves preserve one revision and notify only the account’s devices',
  { timeout },
  async (t) => {
    const { url, peer, signed, db } = await localServer(t)
    const call = api(url)
    const one = await call('register', { ...await verifiedSignup(db, username), password, token, data })
    const two = await call('login', { email, password })
    const devices = [await signed(username, one.cookie), await signed(username, two.cookie), await peer('b')]
    const room = await devices[0].send('room', { side: 'corp', format: 'starter' })
    const notifications = devices.map(({ ws }) => {
      const versions: number[] = []
      ws.on('message', (raw) => {
        const msg = JSON.parse(String(raw))
        if (msg.profileVersion) versions.push(msg.profileVersion)
      })
      return versions
    })
    const ready = () => Promise.all(devices.map((d) => d.send('inspect', { room })))
    await ready()
    await db.query("INSERT INTO player_rewards VALUES ($1,'bull_run'),($1,'triple_lock')", [digest(token)])
    const updates = ['Koi', 'Orbit'].map((cardBack, i) => ({
      ...data, cardBack, cardAnimations: { hedge_fund: i ? 'Bull market' : 'Vault lock' },
      printings: { sure_gamble: i ? '01050' : '30030' },
      campaign: { ...data.campaign, line: 2 + i },
    }))
    const save = (cookie: string, version: number, data: object) =>
      call('profile', { user: username, version, data }, cookie)
    const results = await Promise.all([save(one.cookie, 1, updates[0]), save(two.cookie, 1, updates[1])])
    assert.deepEqual(results.map((r) => r.status).sort(), [200, 409])
    assert.equal(results.find(r => r.status === 200)!.value.cardAnimationsSaved, true)
    assert.equal(results.find(r => r.status === 200)!.value.printingsSaved, true)
    const accepted = updates[results.findIndex((r) => r.status === 200)]
    const conflict = results.find((r) => r.status === 409)!.value
    assert.deepEqual(conflict.data, accepted)
    assert.equal(conflict.version, 2)
    assert.equal((await save(one.cookie, 2, accepted)).value.version, 2)
    // A tab without a card back picker cannot erase the other device's choice.
    assert.equal((await save(one.cookie, 2, { ...accepted, cardBack: undefined, cardAnimations: undefined, printings: undefined })).value.version, 2)
    assert.equal((await save(one.cookie, 2, { ...accepted, cardBack: '/custom.webp' })).status, 400)
    assert.equal((await save(one.cookie, 2, { campaign: { ...data.campaign, number: 0 } })).status, 400)
    const custom = { ['d'.repeat(64)]: { ...decks['starter-runner'], identity: 'cleaver' } }
    assert.equal((await save(one.cookie, 2, { custom })).status, 400)
    const foreign = await call(
      'profile',
      { user: username, version: 2, data },
      one.cookie,
      'https://example.org',
    )
    assert.equal(foreign.status, 403)
    assert.deepEqual((await call('account', undefined, two.cookie)).value.data, accepted)
    await ready()
    assert.deepEqual(notifications, [[2], [2], []])
  },
)

test(
  'logout revokes one session and password changes or recovery revoke all sessions',
  { timeout },
  async (t) => {
    const { url, signed, db } = await localServer(t)
    const call = api(url)
    const one = await call('register', { ...await verifiedSignup(db, username), password, token, data })
    const two = await call('login', { email, password })
    const first = await signed(username, one.cookie)
    const second = await signed(username, two.cookie)
    const room = await first.send('room', { side: 'runner', format: 'starter' })
    await second.send('inspect', { room })
    const revoked = once(first.ws, 'close')
    assert.equal((await call('logout', { user: username }, one.cookie)).status, 200)
    assert.equal((await revoked)[0], 4001)
    assert.equal((await call('account', undefined, one.cookie)).value.user, null)
    assert.equal((await second.send('inspect', { room })).side, 'runner')

    const renewed = await call('code', { user: username, password }, two.cookie)
    const recover = (code: string) =>
      call('recover', { email, code, newPassword: 'new station passphrase' })
    assert.equal((await recover(one.value.code)).status, 401)
    const closed = once(second.ws, 'close')
    const newPassword = 'night shift nineteen'
    const change = await call('password', { user: username, password, newPassword }, two.cookie)
    assert.equal(change.status, 200)
    assert.equal((await closed)[0], 4001)
    assert.equal((await call('account', undefined, two.cookie)).value.user, null)
    assert.equal((await call('login', { email, password })).status, 401)
    const another = await call('login', { email, password: newPassword })
    assert.equal(another.status, 200)
    assert.equal((await recover(renewed.value.code)).status, 401)
    const reset = await recover(change.value.code)
    assert.equal(reset.status, 200)
    assert.ok(reset.value.code)
    assert.equal((await recover(change.value.code)).status, 401)
    for (const session of [change, another])
      assert.equal((await call('account', undefined, session.cookie)).value.user, null)
    assert.deepEqual((await call('account', undefined, reset.cookie)).value.data, data)
  },
)

test('peers serialize profile revisions and one-time recovery, then revoke remote sockets', { timeout: 45000 }, async t => {
  const { a, b, right, db } = await accountNodes(t)
  const account = await a('register', { ...await verifiedSignup(db, username), password })
  assert.equal(account.status, 200)
  const device = await right.signed(username, account.cookie)
  await device.send('room', { side: 'runner', format: 'starter' })
  const changed = nextPush(device.ws, e => e.profileVersion)
  const save = (line: number) => ({ user: username, version: 1, data: { campaign: { ...data.campaign, line } } })
  const versions = await Promise.all([a('profile', save(5), account.cookie), b('profile', save(6), account.cookie)])
  assert.deepEqual(versions.map(r => r.status).sort(), [200, 409])
  assert.equal(await changed, 2)
  // A save accepted on the opposite pod must notify an idle socket here.
  const remoteSave = nextPush(device.ws, e => e.profileVersion === 3 ? e.profileVersion : undefined)
  assert.equal((await a('profile', { ...save(7), version: 2 }, account.cookie)).status, 200)
  assert.equal(await remoteSave, 3)
  const closed = once(device.ws, 'close')
  const proof = { email, code: account.value.code, newPassword: 'another station lantern' }
  const results = await Promise.all([a('recover', proof), b('recover', proof)])
  assert.deepEqual(results.map(r => r.status).sort(), [200, 401])
  assert.equal((await closed)[0], 4001)
  assert.equal((await b('account', undefined, account.cookie)).value.user, null)
})

test('concurrent sign-ins still work after the shared recovery limit and revoke the oldest session', { timeout: 45000 }, async t => {
  const { a, b, db, left, right } = await accountNodes(t)
  const original = await a('register', { ...await verifiedSignup(db, username), password })
  const tabs = [await left.signed(username, original.cookie), await right.signed(username, original.cookie)]
  const room = await tabs[0].send('room', { side: 'runner', format: 'starter' })
  await tabs[1].send('inspect', { room })
  for (let i = 0; i < 12; i++) {
    const node = i % 2 ? a : b
    assert.equal((await node('recover', { email, code: '' })).status, 401)
  }
  assert.equal((await b('recover', { email: 'Medic@Example.org', code: '' }, '', '192.0.2.2')).status, 429)

  // Both replicas race for the eighth slot. Only the original session should expire.
  await db.query(`INSERT INTO sessions SELECT 'seed-' || n, owner, expires + n * interval '1 microsecond'
    FROM sessions CROSS JOIN generate_series(1, 6) n`)
  const closed = Promise.all(tabs.map(tab => once(tab.ws, 'close')))
  const results = await Promise.all([a('login', { email, password }), b('login', { email, password })])
  assert.deepEqual(results.map(r => r.status), [200, 200])
  for (const [code] of await closed) assert.equal(code, 4001)
  assert.equal((await db.query('SELECT count(*)::integer AS n FROM sessions')).rows[0].n, 8)
  assert.equal((await a('account', undefined, original.cookie)).value.user, null)
  for (const { cookie } of results) assert.equal((await b('account', undefined, cookie)).value.user, username)
})

test('new passphrases use Unicode character counts while legacy credentials retain their original bytes', { timeout }, async (t) => {
  const { url, db } = await localServer(t)
  const call = api(url)
  const register = async (password: string) => call('register', { ...await verifiedSignup(db, username), token, password })
  // Seven Unicode code points, eight UTF-16 code units.
  assert.equal((await register('soleil🐈')).status, 400)
  assert.equal((await register('Netrunner1234567')).status, 400)
  const phrase = 'rêvebleu'
  assert.equal((await register(phrase.normalize('NFD'))).status, 200)
  assert.equal((await call('login', { email, password: phrase })).status, 200)

  const old = 'rêves oubliés'.normalize('NFD')
  const hash = scryptSync(old, 'salt', 64, { N: 131072, r: 8, p: 1, maxmem: 160 * 1024 * 1024 })
  await db.query('UPDATE accounts SET password=$1 WHERE username=$2', ['s1.salt.' + hash.toString('hex'), username])
  assert.equal((await call('login', { email, password: old })).status, 200)
  assert.equal((await call('login', { email, password: old.normalize('NFC') })).status, 401)
})

test('activity renews a 90-day login across replicas while an idle device expires', { timeout }, async t => {
  const { a, b, left, right, db } = await accountNodes(t)
  const account = await a('register', { ...await verifiedSignup(db, username), password, data })
  const identity = { user: username, accountId: account.value.accountId }
  const seconds = 90 * 86400
  const maxAge = new RegExp(`; Max-Age=${seconds}(?:;|$)`)
  assert.match(account.setCookie, maxAge)
  const lifetime = await db.query('SELECT extract(epoch FROM (expires - signed_in_at))::integer AS seconds FROM sessions')
  assert.equal(lifetime.rows[0].seconds, seconds)
  const first = await left.signed(username, account.cookie)
  const room = await first.send('room', { side: 'runner', format: 'starter' })
  assert.equal((await first.send('inspect', { room })).side, 'runner')
  const disconnected = once(first.ws, 'close')
  first.ws.close()
  await disconnected

  const idle = await b('login', { email, password })
  const { rows: [old] } = await db.query(`UPDATE sessions SET expires=now()+interval '3 seconds',
    signed_in_at=now()-$1*interval '1 second' RETURNING signed_in_at`, [seconds - 3])
  const tabs = await Promise.all([left.signed(username, account.cookie), right.signed(username, account.cookie)])
  const inactive = await right.signed(username, idle.cookie)
  const expires = once(inactive.ws, 'close')
  for (const tab of [...tabs, inactive]) assert.equal((await tab.send('inspect', { room })).side, 'runner')

  const background = await b('account?passive', undefined, idle.cookie)
  assert.equal(background.value.user, username)
  assert.deepEqual(background.value.data, account.value.data)
  assert.equal(background.setCookie, '')
  const visits = await Promise.all([a, b].map(call => call('account?refresh', undefined, account.cookie)))
  for (const visit of visits) assert.deepEqual(visit.value, identity)
  const renewals = visits.filter(visit => visit.setCookie)
  assert.equal(renewals.length, 1)
  assert.equal(renewals[0].cookie, account.cookie)
  assert.match(renewals[0].setCookie, maxAge)
  const reload = await a('account', undefined, account.cookie)
  assert.equal(reload.setCookie, '')
  assert.deepEqual(reload.value.data, account.value.data)
  const renewed = await db.query(`SELECT signed_in_at FROM sessions
    WHERE extract(epoch FROM expires-now()) BETWEEN $1 AND $2`, [seconds - 60, seconds])
  assert.deepEqual(renewed.rows, [old])

  const [code, reason] = await expires
  assert.equal(code, 4001)
  assert.equal(reason.toString(), 'Session expired')
  const expired = await a('account?refresh', undefined, idle.cookie)
  assert.deepEqual(expired.value, { user: null })
  assert.equal(expired.setCookie, '')
  assert.equal(expired.guestCookie, '')
  for (const tab of tabs) assert.equal((await tab.send('inspect', { room })).side, 'runner')
})

test('Profile artwork accepts only catalog choices and survives saves by older clients', () => {
  const fields = { portrait: decks['starter-runner'].identity, banner: 'Dawn', playmat: 'Plain', cardBack: 'Skyhook',
    cardAnimations: { sure_gamble: 'Chip toss' } }
  const saved = serializeProfile(fields, undefined, ['all_in'])
  // An unchanged pre-achievement selection cannot block unrelated edits.
  assert.equal(serializeProfile(fields, saved), saved)
  assert.throws(() => serializeProfile({ cardAnimations: { sure_gamble: 'High cards' } }, saved), /locked/)
  assert.deepEqual(JSON.parse(serializeProfile({}, saved)), fields)
  assert.deepEqual(JSON.parse(serializeProfile({ playmat: 'Default' }, saved)), { ...fields, playmat: 'Default' })
  assert.deepEqual(JSON.parse(serializeProfile({ cardAnimations: {} }, saved)), { ...fields, cardAnimations: {} })
  const illustrated = serializeProfile({ portrait: 'Gabriel Santiago' }, saved)
  assert.deepEqual(JSON.parse(serializeProfile({}, illustrated)), { ...fields, portrait: 'Gabriel Santiago' })
  for (const invalid of [{ portrait: 'cleaver' }, { banner: 'Plain' }, { playmat: 'toString' },
    { playmat: '/custom.webp' }, { portrait: '/portraits/gabriel.webp' }, { portrait: null }, { cardBack: 'Dawn' },
    { cardAnimations: null }, { cardAnimations: [] }, { cardAnimations: { hedge_fund: 'High cards' } },
    { cardAnimations: { sure_gamble: 'Chip toss', other: 'private' } },
    { cardAnimations: JSON.parse('{"__proto__":"Vault lock"}') }])
    assert.throws(() => serializeProfile(invalid, saved), /Unknown/)
})
