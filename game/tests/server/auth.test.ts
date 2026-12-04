import test, { type TestContext } from 'node:test'
import assert from 'node:assert/strict'
import { once } from 'node:events'
import { createHash, generateKeyPairSync, scryptSync, sign } from 'node:crypto'
import { createServer } from 'node:http'
import type { AddressInfo } from 'node:net'
import { decks } from '../../catalog.ts'
import { serializeProfile } from '../../server/accounts/profile.ts'
import { localServer, verifiedSignup } from './testServer.ts'
import { accountNodes, proxy, publicOrigin } from './publicServer.ts'
import { googleTestConfig, googleTestProof } from './googleFixture.ts'
import { legacyGuestSeats } from './legacyGuest.ts'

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
  const initial = serializeProfile({ cardStyles: { unlocked: [id], equipped: [id] } })
  assert.equal(serializeProfile({}, initial), initial)
  const back = serializeProfile({ cardStyles: { unlocked: [], equipped: [] } }, initial)
  assert.deepEqual(JSON.parse(back).cardStyles, { unlocked: [id], equipped: [] })
  for (const cardStyles of [
    { unlocked: [], equipped: [id] }, { unlocked: ['/custom.webp'], equipped: [] },
    { unlocked: [id], equipped: [id], art: 'https://example.org/a' }, { unlocked: [id, id], equipped: [] }, null,
  ]) assert.throws(() => serializeProfile({ cardStyles }, initial), /Invalid card styles/)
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
    const match = await guest.send('solo', { side: 'corp', runId: 'lessons', level: 0 })
    const before = await guest.send('watch', { match })

    const closed = once(guest.ws, 'close')
    const claimed = { ...data, cardBack: 'Koi', cardStyles: { unlocked: ['overdrive_probe'], equipped: ['overdrive_probe'] } }
    const account = await call('register', { ...await verifiedSignup(db, username), password, token, data: claimed })
    assert.equal(account.status, 200)
    assert.equal((await closed)[0], 4001)
    const returning = await browserGuest('', 'a')
    assert.equal((await once(returning.ws, 'close'))[0], 4001)
    assert.equal((await call('register', { ...await verifiedSignup(db, 'other'), password, token, data })).status, 409)

    await restart()
    const owner = await signed(username, account.cookie)
    assert.deepEqual((await owner.send('watch', { match })).view, before.view)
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
    const updates = ['Koi', 'Orbit'].map((cardBack, i) => ({ ...data, cardBack, campaign: { ...data.campaign, line: 2 + i } }))
    const save = (cookie: string, version: number, data: object) =>
      call('profile', { user: username, version, data }, cookie)
    const results = await Promise.all([save(one.cookie, 1, updates[0]), save(two.cookie, 1, updates[1])])
    assert.deepEqual(results.map((r) => r.status).sort(), [200, 409])
    const accepted = updates[results.findIndex((r) => r.status === 200)]
    const conflict = results.find((r) => r.status === 409)!.value
    assert.deepEqual(conflict.data, accepted)
    assert.equal(conflict.version, 2)
    assert.equal((await save(one.cookie, 2, accepted)).value.version, 2)
    // A tab without a card back picker cannot erase the other device's choice.
    assert.equal((await save(one.cookie, 2, { ...accepted, cardBack: undefined })).value.version, 2)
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

test('a Google-only player can sign out every device across replicas without losing a seat', { timeout }, async t => {
  const config = googleTestConfig(publicOrigin)
  const { a, b, left, right } = await accountNodes(t, {
    GOOGLE_CLIENT_ID: config.clientId, GOOGLE_CLIENT_SECRET: config.clientSecret, GOOGLE_COOKIE_SECRET: config.cookieSecret,
  })
  const proof = () => googleTestProof(publicOrigin, 'medic-id', 'medic@gmail.com')
  const first = await a('email', { username }, await proof())
  const second = await b('email', {}, await proof())
  const other = await b('email', { username: 'other' }, await googleTestProof(publicOrigin, 'other-id', 'other@gmail.com'))
  const local = await left.signed(username, first.cookie)
  const room = await local.send('room', { side: 'corp', format: 'starter' })
  const remote = await right.signed(username, second.cookie)
  await remote.send('inspect', { room })
  const closed = Promise.all([once(local.ws, 'close'), once(remote.ws, 'close')])
  const body = { user: username, accountId: first.value.accountId }
  assert.equal((await a('logout-all', body, other.cookie)).status, 401)
  assert.equal((await a('logout-all', body, first.cookie)).status, 200)
  for (const [code] of await closed) assert.equal(code, 4001)
  assert.equal((await b('account', undefined, first.cookie)).value.user, null)
  assert.equal((await a('account', undefined, second.cookie)).value.user, null)
  assert.equal((await a('account', undefined, other.cookie)).value.user, 'other')
  const returning = await b('email', {}, await proof())
  const resumed = await right.signed(username, returning.cookie)
  assert.equal((await resumed.send('inspect', { room })).side, 'corp')
})

test('peers serialize profile revisions and one-time recovery, then revoke remote sockets', { timeout: 45000 }, async t => {
  const { a, b, right, db } = await accountNodes(t)
  const account = await a('register', { ...await verifiedSignup(db, username), password })
  assert.equal(account.status, 200)
  const device = await right.signed(username, account.cookie)
  await device.send('room', { side: 'runner', format: 'starter' })
  const changed = new Promise<number>(resolve => {
    device.ws.on('message', raw => {
      const msg = JSON.parse(raw.toString())
      if (msg.profileVersion) resolve(msg.profileVersion)
    })
  })
  const save = (line: number) => ({ user: username, version: 1, data: { campaign: { ...data.campaign, line } } })
  const versions = await Promise.all([a('profile', save(5), account.cookie), b('profile', save(6), account.cookie)])
  assert.deepEqual(versions.map(r => r.status).sort(), [200, 409])
  assert.equal(await changed, 2)
  // A save accepted on the opposite pod must notify an idle socket here.
  const remoteSave = new Promise<number>(resolve => {
    device.ws.on('message', raw => {
      const msg = JSON.parse(raw.toString())
      if (msg.profileVersion === 3) resolve(msg.profileVersion)
    })
  })
  assert.equal((await a('profile', { ...save(7), version: 2 }, account.cookie)).status, 200)
  assert.equal(await remoteSave, 3)
  const closed = once(device.ws, 'close')
  const proof = { email, code: account.value.code, newPassword: 'another station lantern' }
  const results = await Promise.all([a('recover', proof), b('recover', proof)])
  assert.deepEqual(results.map(r => r.status).sort(), [200, 401])
  assert.equal((await closed)[0], 4001)
  assert.equal((await b('account', undefined, account.cookie)).value.user, null)
})

test('concurrent sign-ins preserve the global session cap and share the recovery attempt budget', { timeout: 45000 }, async t => {
  const { a, b, db, right } = await accountNodes(t)
  const original = await a('register', { ...await verifiedSignup(db, username), password })
  const player = await right.signed(username, original.cookie)
  await player.send('room', { side: 'runner', format: 'starter' })
  await db.query(`INSERT INTO sessions SELECT 'seed-' || n, owner, expires + n * interval '1 microsecond'
    FROM sessions CROSS JOIN generate_series(1, 7) n`)
  const closed = once(player.ws, 'close')
  const results = await Promise.all([a('login', { email, password }), b('login', { email, password })])
  assert.deepEqual(results.map(r => r.status), [200, 200])
  assert.equal((await closed)[0], 4001)
  assert.equal((await db.query('SELECT count(*)::integer AS n FROM sessions')).rows[0].n, 8)
  for (let i = 0; i < 12; i++) {
    const node = i % 2 ? a : b
    assert.equal((await node('recover', { email, code: '' })).status, 401)
  }
  assert.equal((await b('recover', { email, code: '' })).status, 429)
})

async function emailServer(t: TestContext) {
  const issuer = 'https://test-team.cloudflareaccess.com'
  const audience = 'a'.repeat(64)
  const { publicKey, privateKey } = generateKeyPairSync('rsa', { modulusLength: 2048 })
  const kid = 'test-key'
  const jwks = { keys: [{ ...publicKey.export({ format: 'jwk' }), kid, alg: 'RS256', use: 'sig' }] }
  const relay = createServer((_req, res) => res.writeHead(200, { 'Content-Type': 'application/json' }).end(JSON.stringify(jwks)))
  relay.listen(0, '127.0.0.1')
  await once(relay, 'listening')
  t.after(() => relay.close())
  const { url, db, gateway } = await localServer(t, {
    PUBLIC_ORIGIN: publicOrigin, PUBLIC_REGISTRATION: '1',
    CLOUDFLARE_ACCESS_ORIGIN: 'https://gateway.example.org',
    CLOUDFLARE_ACCESS_ISSUER: issuer, CLOUDFLARE_ACCESS_AUDIENCE: audience,
    CLOUDFLARE_ACCESS_JWKS_URL: `http://127.0.0.1:${(relay.address() as AddressInfo).port}/jwks.json`,
  })
  const header = { alg: 'RS256', kid, typ: 'JWT' }
  function assertion(email: string, seconds = 300) {
    const now = Math.floor(Date.now() / 1000)
    const claims = { iss: issuer, aud: [audience], sub: email, email, type: 'app', iat: now, nbf: now - 5, exp: now + seconds }
    const signingInput = [header, claims].map(value => Buffer.from(JSON.stringify(value)).toString('base64url')).join('.')
    return signingInput + '.' + sign('RSA-SHA256', Buffer.from(signingInput), privateKey).toString('base64url')
  }
  const gatewayClient = (email: string) => proxy(url, assertion(email))
  return { gatewayClient, tailnet: proxy(url), db, assertion, gateway, url }
}

test('Access expiry disconnects guests and signed players', { timeout }, async t => {
  const { assertion, gateway, gatewayClient, url } = await emailServer(t)
  const call = gatewayClient(email)
  const account = await call('email', { username })
  const guestCookie = (await call('account')).guestCookie
  const short = assertion(email, 3)
  const guest = await gateway(short, guestCookie)
  const guestClosed = once(guest.ws, 'close')
  await guest.send('playSpeed', {})
  const player = await gateway(short, account.cookie, username)
  const closed = once(player.ws, 'close')
  const room = await player.send('room', { side: 'corp', format: 'starter' })
  const [code, reason] = await closed
  assert.equal(code, 4001)
  assert.equal(reason.toString(), 'Session expired')
  assert.equal((await guestClosed)[0], 4001)
  assert.equal((await proxy(url, short)('account', undefined, account.cookie)).status, 401)
  const fresh = await gateway(assertion(email), account.cookie, username)
  assert.equal((await fresh.send('inspect', { room })).side, 'corp')
})

test('password signup and Google sign-in share one verified email and one player', { timeout }, async (t) => {
  const { gatewayClient, tailnet, db } = await emailServer(t)
  const email = 'first@example.org'
  const gateway = gatewayClient('First@Example.org')
  assert.equal((await tailnet('account')).value.emailSignupOrigin, 'https://gateway.example.org')
  const unverified = await tailnet('register', { username: 'claimed', password, email })
  assert.ok(unverified.status >= 400 && unverified.status < 500)
  const registered = await gateway('register', { username: 'first', password, email })
  assert.equal(registered.status, 200)
  assert.equal(registered.value.email, email)
  assert.equal((await gateway('profile', { user: 'first', version: 1, data }, registered.cookie)).status, 200)
  assert.equal((await gateway('logout', { user: 'first' }, registered.cookie)).status, 200)
  assert.equal((await gateway('account')).value.emailRegistered, true)
  const signed = await gateway('email', {})
  assert.equal(signed.value.user, 'first')
  assert.deepEqual(signed.value.data, data)
  assert.equal((await gateway('password', { user: 'first', newPassword: 'new station lights' }, signed.cookie)).status, 401)
  assert.equal((await gateway('code', { user: 'first' }, signed.cookie)).status, 401)
  assert.equal((await gateway('code', { user: 'first', password }, signed.cookie)).status, 200)
  assert.equal((await gateway('register', { username: 'second', password, email })).status, 409)
  assert.equal((await gateway('email', { username: 'third' })).status, 409)
  assert.equal((await db.query('SELECT count(*)::int AS total FROM accounts')).rows[0].total, 1)
})

test('verified email creates a player without a password and can set one for tailnet sign-in', { timeout }, async (t) => {
  const { gatewayClient, tailnet, db } = await emailServer(t)
  const email = 'pilot@example.org'
  const gateway = gatewayClient(email)
  const otherGateway = gatewayClient('second@example.org')
  assert.equal((await tailnet('register', { ...await verifiedSignup(db, 'existing'), password })).status, 200)
  await db.query("UPDATE accounts SET email=NULL WHERE username='existing'")
  assert.equal((await gateway('account')).value.emailRegistered, false)
  assert.equal((await gateway('email', { username: 'existing' })).status, 409)
  const created = await gateway('email', { username: 'pilot' })
  assert.equal(created.status, 200)
  assert.equal(created.value.user, 'pilot')
  assert.equal(created.value.email, email)
  assert.equal(created.value.hasPassword, false)
  assert.equal((await tailnet('account', undefined, created.cookie)).value.user, null)
  assert.equal((await otherGateway('account', undefined, created.cookie)).value.user, null)
  assert.equal((await db.query('SELECT password FROM accounts WHERE username=$1', ['pilot'])).rows[0].password, null)
  assert.equal((await gateway('logout', { user: 'pilot' }, created.cookie)).status, 200)
  assert.equal((await gateway('account')).value.emailRegistered, true)
  const returning = await gateway('email', {})
  assert.equal(returning.status, 200)
  assert.equal(returning.value.user, 'pilot')
  const updated = await gateway('password', { user: 'pilot', newPassword: password }, returning.cookie)
  assert.equal(updated.status, 200)
  assert.equal((await tailnet('login', { email: 'pilot@example.org', password })).status, 200)
  assert.equal((await gateway('login', { username: 'existing', password })).status, 401)
  assert.equal((await otherGateway('recover', { username: 'existing', code: 'unused' })).status, 401)
  assert.equal((await otherGateway('link-email', { user: 'existing', password })).status, 404)
  assert.equal((await db.query('SELECT count(*)::int AS total FROM accounts')).rows[0].total, 2)
})

test('only a recent Google sign-in on this device can add credentials to a passwordless account', { timeout }, async t => {
  const config = googleTestConfig(publicOrigin)
  const { db, url } = await localServer(t, {
    PUBLIC_ORIGIN: publicOrigin, PUBLIC_REGISTRATION: '1',
    GOOGLE_CLIENT_ID: config.clientId, GOOGLE_CLIENT_SECRET: config.clientSecret, GOOGLE_COOKIE_SECRET: config.cookieSecret,
  })
  const call = proxy(url)
  const user = 'Navigator'
  const proof = () => googleTestProof(publicOrigin, 'navigator-subject', 'navigator@gmail.com')
  const first = await call('email', { username: user }, await proof())
  assert.equal(first.status, 200)
  await db.query("UPDATE sessions SET expires=expires-interval '6 minutes'")
  const fresh = await call('email', {}, await proof())
  assert.equal(fresh.status, 200)
  assert.equal((await call('account', undefined, first.cookie)).value.user, user)
  assert.equal((await call('code', { user }, first.cookie)).status, 403)
  assert.equal((await call('password', { user, newPassword: password }, first.cookie)).status, 403)
  assert.equal((await call('code', { user }, fresh.cookie)).status, 200)
  assert.equal((await call('password', { user, newPassword: password }, fresh.cookie)).status, 200)
  assert.equal((await call('account', undefined, first.cookie)).value.user, null)
})

test('public guests play with their browser cookie while account registration defaults to closed', { timeout }, async (t) => {
  const env = { PUBLIC_ORIGIN: publicOrigin, PUBLIC_REGISTRATION: '' }
  const { url, browserGuest, signed, db, restart } = await localServer(t, env)
  const call = proxy(url)
  const closed = { user: null, registration: false }
  const firstVisit = await call('account')
  assert.deepEqual(firstVisit.value, closed)
  assert.match(firstVisit.guestCookie, /^__Host-trace7-guest=[\w-]{43}$/)
  assert.equal((await call('account', undefined, firstVisit.guestCookie)).guestCookie, firstVisit.guestCookie)
  assert.equal((await call('register', { username, password })).status, 403)
  const noCookie = await browserGuest('', 'a')
  assert.equal((await once(noCookie.ws, 'close'))[0], 4001)
  const guest = await browserGuest(firstVisit.guestCookie, 'a')
  const match = await guest.send('solo', { side: 'corp', runId: 'lessons', level: 0 })
  const anotherVisit = await call('account')
  const stranger = await browserGuest(anotherVisit.guestCookie, 'a')
  await assert.rejects(stranger.send('watch', { match }), /unavailable/i)

  env.PUBLIC_REGISTRATION = '1'
  await restart()
  const open = { ...closed, registration: true }
  assert.deepEqual((await call('account')).value, open)
  assert.equal((await call('register', { username, password, data: { draft: 'a'.repeat(1024 * 1024) } })).status, 413)
  const resumed = await browserGuest(firstVisit.guestCookie, 'b')
  assert.equal((await resumed.send('watch', { match })).view.side, 'corp')
  const guestClosed = once(resumed.ws, 'close')
  const account = await call('register', { ...await verifiedSignup(db, username), password, token, data }, firstVisit.guestCookie)
  assert.equal(account.status, 200)
  assert.deepEqual(account.value.data, data)
  assert.equal((await guestClosed)[0], 4001)
  const replaced = await call('account', undefined, firstVisit.guestCookie)
  assert.notEqual(replaced.guestCookie, firstVisit.guestCookie)
  const owner = (await db.query('SELECT owner FROM accounts WHERE username=$1', [username])).rows[0].owner
  assert.notEqual(owner, createHash('sha256').update(token).digest('hex'))
  const player = await signed(username, account.cookie)
  assert.equal((await player.send('watch', { match })).view.side, 'corp')
  const revoked = once(player.ws, 'close')
  assert.deepEqual((await call('logout', { user: username }, account.cookie)).value, open)
  assert.equal((await revoked)[0], 4001)

  env.PUBLIC_REGISTRATION = ''
  await restart()
  assert.equal((await call('login', { email, password })).status, 200)
})

test('returning to guest play after existing-account login restores the same browser seat across replicas', { timeout }, async t => {
  const { a, b, db, left, right } = await accountNodes(t)
  await a('register', { ...await verifiedSignup(db, username), password })
  const guest = (await a('account')).guestCookie
  const anonymous = await right.browserGuest(guest)
  const match = await anonymous.send('solo', { side: 'corp', runId: 'lessons', level: 0 })
  const before = await anonymous.send('watch', { match })
  const signed = await b('login', { email, password }, guest)
  assert.equal(signed.status, 200)
  assert.equal(signed.guestCookie, '')
  const player = await left.signed(username, signed.cookie)
  await assert.rejects(player.send('watch', { match }), /unavailable|seat/i)
  const loggedOut = await a('logout', { user: username }, signed.cookie + '; ' + guest)
  assert.equal(loggedOut.guestCookie, guest)
  const resumed = await left.browserGuest(guest)
  assert.deepEqual((await resumed.send('watch', { match })).view, before.view)
})

test('a guest sees only solo games, even when an old cookie holds a multiplayer seat', { timeout }, async t => {
  const { db, peer, browserGuest } = await localServer(t, { PUBLIC_ORIGIN: publicOrigin })
  const { match, room, cookie } = await legacyGuestSeats(db, publicOrigin)
  const host = await peer('North')
  const guest = await browserGuest(cookie)
  const notices: unknown[] = []
  guest.ws.on('message', raw => {
    const message = JSON.parse(raw.toString())
    if (message.rooms || message.snapshot?.brief.id === match) notices.push(message)
  })
  const solo = await guest.send('solo', { side: 'corp', runId: 'lessons', level: 0 })
  assert.deepEqual(guest.lobby(), { games: [], rooms: [] })
  for (const op of ['room', 'inspect', 'join', 'spectate', 'chat', 'reportBug']) {
    await assert.rejects(guest.send(op, { room, match }), /Sign in/)
  }
  for (const op of ['watch', 'history', 'replay', 'move']) {
    await assert.rejects(guest.send(op, { match }), /unavailable/i)
  }
  await host.send('room', { side: 'corp', format: 'starter' })
  await host.send('chat', { match, text: 'Private conversation' })
  const page = await guest.send('matchHistory', { query: '', page: 0, status: 0 })
  assert.deepEqual(page.games.map((g: { id: string }) => g.id), [solo])
  assert.deepEqual(notices, [])
})

test('the recovery attempt budget follows the email address without blocking password sign-in', { timeout }, async (t) => {
  const { url, db } = await localServer(t, { PUBLIC_ORIGIN: publicOrigin, PUBLIC_REGISTRATION: '1' })
  const call = proxy(url)
  const account = await call('register', { ...await verifiedSignup(db, username), password })
  assert.equal(account.status, 200)
  for (let i = 0; i < 12; i++) {
    const reply = await call('recover', { email, code: '' })
    assert.equal(reply.status, 401)
  }
  const limited = await call('recover', { email: 'Medic@Example.org', code: '' }, '', '192.0.2.2')
  assert.equal(limited.status, 429)
  assert.equal((await call('login', { email, password })).status, 200)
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

test('a ninth session revokes the oldest browser and its open socket', { timeout }, async (t) => {
  const { url, db, signed } = await localServer(t)
  const call = api(url)
  const oldest = await call('register', { ...await verifiedSignup(db, username), token, password })
  const player = await signed(username, oldest.cookie)
  await player.send('room', { side: 'runner', format: 'starter' })
  await db.query(`INSERT INTO sessions SELECT 'other-' || i, owner, expires + i * interval '1 microsecond'
    FROM sessions CROSS JOIN generate_series(1, 7) AS i`)
  const revoked = once(player.ws, 'close')
  const latest = await call('login', { email, password })
  assert.equal((await revoked)[0], 4001)
  assert.equal((await db.query('SELECT token FROM sessions')).rowCount, 8)
  assert.equal((await call('account', undefined, oldest.cookie)).value.user, null)
  assert.equal((await call('account', undefined, latest.cookie)).value.user, username)
})

test('30-day sign-in keeps its socket open and a returning socket closes at the stored expiry', { timeout }, async t => {
  const { url, signed, db } = await localServer(t, { PUBLIC_ORIGIN: publicOrigin, PUBLIC_REGISTRATION: '1' })
  const call = proxy(url)
  const account = await call('register', { ...await verifiedSignup(db, username), password })
  assert.match(account.setCookie, /; Max-Age=2592000(?:;|$)/)
  const lifetime = await db.query('SELECT extract(epoch FROM (expires - created))::integer AS seconds FROM sessions JOIN accounts USING (owner)')
  assert.equal(lifetime.rows[0].seconds, 30 * 86400)
  const first = await signed(username, account.cookie)
  const room = await first.send('room', { side: 'runner', format: 'starter' })
  assert.equal((await first.send('inspect', { room })).side, 'runner')
  const disconnected = once(first.ws, 'close')
  first.ws.close()
  await disconnected

  await db.query("UPDATE sessions SET expires=clock_timestamp() + interval '3 seconds'")
  const returning = await signed(username, account.cookie)
  const expires = once(returning.ws, 'close')
  assert.equal((await returning.send('inspect', { room })).side, 'runner')
  const [code, reason] = await expires
  assert.equal(code, 4001)
  assert.equal(reason.toString(), 'Session expired')
  assert.equal((await call('account', undefined, account.cookie)).value.user, null)
})

test('public registration and profile saves work above a legacy storage limit', { timeout }, async t => {
  const { url, db } = await localServer(t, { PUBLIC_ORIGIN: publicOrigin, PUBLIC_REGISTRATION: '1', GAME_STORAGE_MIB: '1' })
  const size = await db.query('SELECT pg_database_size(current_database()) AS bytes')
  assert.ok(Number(size.rows[0].bytes) > 1024 * 1024)
  const call = proxy(url)
  const account = await call('register', { ...await verifiedSignup(db, username), password })
  assert.equal(account.status, 200)
  assert.equal((await call('profile', { user: username, data, version: 1 }, account.cookie)).status, 200)
  assert.deepEqual((await call('account', undefined, account.cookie)).value.data, data)
})
