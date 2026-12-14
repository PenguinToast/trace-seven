import test, { type TestContext } from 'node:test'
import assert from 'node:assert/strict'
import { once } from 'node:events'
import { createHash, generateKeyPairSync, sign } from 'node:crypto'
import { createServer } from 'node:http'
import type { AddressInfo } from 'node:net'
import { localServer, verifiedSignup } from './testServer.ts'
import { accountNodes, proxy, publicOrigin } from './publicServer.ts'
import { googleTestConfig, googleTestProof } from './googleFixture.ts'
import { legacyGuestSeats } from './legacyGuest.ts'

const username = 'medic'
const email = 'medic@example.org'
const password = 'station nineteen'
const token = 'a'.repeat(64)
const data = { cardBack: 'Koi' }
const timeout = 20000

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

test('Access expiry disconnects guests and signed players even after login renewal', { timeout }, async t => {
  const { assertion, gateway, gatewayClient, url, db } = await emailServer(t)
  const call = gatewayClient(email)
  const account = await call('email', { username })
  const guestCookie = (await call('account')).guestCookie
  await db.query("UPDATE sessions SET expires=expires-interval '48 hours', signed_in_at=signed_in_at-interval '48 hours'")
  const short = assertion(email, 3)
  const guest = await gateway(short, guestCookie)
  const guestClosed = once(guest.ws, 'close')
  await guest.send('playSpeed', {})
  const player = await gateway(short, account.cookie, username)
  const closed = once(player.ws, 'close')
  const room = await player.send('room', { side: 'corp', format: 'starter' })
  assert.equal((await call('account', undefined, account.cookie)).cookie, account.cookie)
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
  // An existing 30-day login has no separate sign-in time. Upgrading it
  // must preserve the five-minute limit on adding credentials.
  const { rows: [legacy] } = await db.query(`UPDATE sessions SET signed_in_at=NULL,
    expires=now()+interval '720 hours'-interval '6 minutes'
    RETURNING token, now()-interval '6 minutes' AS signed_in_at`)
  const fresh = await call('email', {}, await proof())
  assert.equal(fresh.status, 200)
  const returning = await call('account', undefined, first.cookie)
  assert.equal(returning.value.user, user)
  assert.equal(returning.cookie, first.cookie)
  const renewed = await db.query('SELECT signed_in_at FROM sessions WHERE token=$1', [legacy.token])
  assert.deepEqual(renewed.rows[0].signed_in_at, legacy.signed_in_at)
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
  for (const op of ['room', 'roomDefaults', 'inspect', 'join', 'spectate', 'chat', 'reportBug']) {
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
