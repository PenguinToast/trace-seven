import assert from 'node:assert/strict'
import { once } from 'node:events'
import { createServer } from 'node:http'
import type { AddressInfo } from 'node:net'
import { test } from 'node:test'
import { digest } from '../../server/accounts/credentials.ts'
import { googleTestConfig, googleTestProof } from './googleFixture.ts'
import { localServer, verifiedSignup } from './testServer.ts'
import { accountNodes, proxy, publicOrigin } from './publicServer.ts'
import { legacyGuestSeats } from './legacyGuest.ts'

test('mailbox verification, Google and renaming preserve account ownership', { timeout: 60000 }, async t => {
  const messages: { to: string[]; text: string }[] = []
  const inbox = createServer(async (req, res) => {
    const chunks: Buffer[] = []
    for await (const chunk of req) chunks.push(chunk)
    messages.push(JSON.parse(Buffer.concat(chunks).toString()))
    res.writeHead(200).end('{}')
  }).listen(0, '127.0.0.1')
  await once(inbox, 'listening')
  t.after(() => inbox.close())
  const config = googleTestConfig(publicOrigin)
  const alias = 'https://netrunner.example.org'
  const { db, url, signed } = await localServer(t, {
    PUBLIC_ORIGIN: publicOrigin, PUBLIC_ORIGIN_ALIASES: alias, PUBLIC_REGISTRATION: '1',
    RESEND_API_KEY: 'dummy-mail-key', EMAIL_FROM: 'Trace Seven <test@example.org>',
    TEST_MAIL_CAPTURE: 'http://127.0.0.1:' + (inbox.address() as AddressInfo).port,
    GOOGLE_CLIENT_ID: config.clientId, GOOGLE_CLIENT_SECRET: config.clientSecret, GOOGLE_COOKIE_SECRET: config.cookieSecret,
  }, undefined, './tests/server/fixtures/captureMail.ts')
  const call = proxy(url)
  const aliasCall = proxy(url, alias)
  function lastToken(kind: string, email: string, origin = publicOrigin) {
    assert.deepEqual(messages.at(-1)!.to, [email])
    const link = messages.at(-1)!.text.split('\n').find(line => line.startsWith(origin + '/#' + kind + '='))!
    const token = new URLSearchParams(new URL(link).hash.slice(1)).get(kind)!
    assert.match(token, /^[\w-]{43}$/)
    return token
  }
  const email = 'player@gmail.com'
  const password = 'North station lights'
  assert.equal((await call('register', { email, username: 'hijacked', password })).status, 400)
  assert.equal((await aliasCall('request-verification', { email: 'Player@Gmail.com', username: 'planted', password })).status, 200)
  const firstToken = lastToken('verify', email, alias)
  const stored = (await db.query('SELECT token FROM email_verifications')).rows
  assert.deepEqual(stored, [{ token: digest(firstToken) }])
  assert.equal((await db.query('SELECT * FROM accounts')).rowCount, 0)
  await db.query("UPDATE email_verifications SET expires=now()-interval '1 second'")
  assert.equal((await aliasCall('register', { emailToken: firstToken, username: 'player', password })).status, 400)
  assert.equal((await call('request-verification', { email })).status, 200)
  const token = lastToken('verify', email)
  assert.deepEqual((await call('verification-details', { emailToken: token, purpose: 'verify' })).value, { email })
  const originalSeat = await legacyGuestSeats(db, publicOrigin)
  const signup = await call('register', { emailToken: token, username: 'Player', password }, originalSeat.cookie)
  assert.equal(signup.status, 200)
  assert.equal(signup.value.user, 'Player')
  assert.equal((await call('register', { emailToken: token, username: 'another', password })).status, 400)
  const [before] = (await db.query('SELECT owner, password, recovery FROM accounts')).rows
  assert.equal(before.owner, originalSeat.owner)
  assert.equal((await call('login', { username: 'Player', password })).status, 401)
  assert.equal((await call('login', { email: 'Player@gmail.com', password })).value.accountId, signup.value.accountId)
  const aliasSession = await aliasCall('login', { email, password })
  assert.equal(aliasSession.value.accountId, signup.value.accountId)
  assert.doesNotMatch(aliasSession.setCookie, /;\s*Domain=/i)
  assert.equal((await aliasCall('account', undefined, aliasSession.cookie)).value.user, 'Player')
  assert.equal((await aliasCall('account', undefined, signup.cookie)).value.user, null)
  assert.equal((await call('account', undefined, aliasSession.cookie)).value.user, null)
  assert.equal((await aliasCall('request-verification', { email })).status, 200)
  assert.equal(messages.length, 3)
  assert.match(messages.at(-1)!.text, /already belongs to a Trace Seven account/)
  assert.ok(messages.at(-1)!.text.includes(alias + '/'))
  assert.doesNotMatch(messages.at(-1)!.text, /#verify=/)
  for (const alias of ['pla.yer@gmail.com', 'player+game@gmail.com']) {
    const other = await googleTestProof(publicOrigin, 'player-identity', alias)
    assert.equal((await call('account', undefined, other)).value.emailRegistered, false)
    assert.equal((await call('email', {}, other)).status, 404)
  }
  assert.equal((await db.query('SELECT google_subject FROM accounts')).rows[0].google_subject, null)
  const google = await googleTestProof(publicOrigin, 'player-identity', 'Player@Gmail.com')
  const { cookie: guestCookie, room: guestRoom } = await legacyGuestSeats(db, publicOrigin)
  assert.equal((await call('account', undefined, google)).value.needsGoogleLink, undefined)
  const signIn = await call('email', {}, google + '; ' + guestCookie)
  assert.equal(signIn.status, 200)
  assert.equal(signIn.value.accountId, signup.value.accountId)
  const aliasGoogle = await googleTestProof(alias, 'player-identity', email)
  assert.equal((await call('email', {}, aliasGoogle)).status, 401)
  assert.equal((await aliasCall('email', {}, aliasGoogle)).value.accountId, signup.value.accountId)
  assert.equal((await call('email', {}, google)).status, 401)
  assert.equal((await call('email', {}, await googleTestProof(publicOrigin, 'different-identity', email))).status, 409)
  // A pinned subject can sign in even after its Google mailbox changes.
  const samePlayer = await googleTestProof(publicOrigin, 'player-identity', 'newaddress@gmail.com')
  assert.equal((await call('email', {}, samePlayer)).value.accountId, signup.value.accountId)
  assert.deepEqual((await db.query('SELECT owner,password,recovery,google_subject FROM accounts')).rows,
    [{ ...before, google_subject: 'player-identity' }])
  const seat = await signed('Player', signup.cookie)
  const room = await seat.send('room', { side: 'corp', format: 'starter', private: true })
  const disconnected = once(seat.ws, 'close')
  assert.equal((await call('display-name', { user: 'Player', username: 'Seventh', accountId: 'wrong' }, signup.cookie)).status, 401)
  const changed = await call('display-name', { user: 'Player', username: 'Seventh', accountId: signup.value.accountId }, signup.cookie)
  assert.equal(changed.value.user, 'Seventh')
  assert.equal(changed.value.accountId, signup.value.accountId)
  assert.equal((await disconnected)[0], 4001)
  const resumed = await signed('Seventh', signIn.cookie)
  assert.equal((await resumed.send('inspect', { room })).side, 'corp')
  assert.equal((await resumed.send('inspect', { room: originalSeat.room })).side, 'runner')
  assert.equal((await call('account', undefined, signIn.cookie)).value.user, 'Seventh')

  const another = await googleTestProof(publicOrigin, 'third-identity', 'third@gmail.com') + '; ' + guestCookie
  assert.equal((await call('email', { username: 'seventh' }, another, '192.0.2.2')).status, 409)
  const cardStyles = { unlocked: ['overdrive_switchboard'], equipped: [] }
  const third = await call('email', { username: 'Third', data: { cardBack: 'Koi', cardStyles } }, another, '192.0.2.2')
  assert.equal(third.status, 200)
  assert.equal(third.value.data.cardBack, 'Koi')
  assert.deepEqual(third.value.data.cardStyles, cardStyles)
  const thirdPlayer = await signed('Third', third.cookie)
  assert.equal((await thirdPlayer.send('inspect', { room: guestRoom })).side, 'runner')
  assert.equal(third.value.hasPassword, false)
  assert.equal((await call('display-name', { user: 'Third', username: 'SEVENTH' }, third.cookie)).status, 409)
  const set = await call('password', { user: 'Third', newPassword: password }, third.cookie)
  assert.equal(set.status, 200)
  assert.equal((await call('login', { email: 'third@gmail.com', password })).value.accountId, third.value.accountId)
  const conflictingEmail = await googleTestProof(publicOrigin, 'player-identity', 'third@gmail.com')
  assert.equal((await call('email', {}, conflictingEmail)).value.accountId, signup.value.accountId)

  const linkedEmail = 'player@example.org'
  const mailboxAccount = await call('register', { ...await verifiedSignup(db, 'Mailbox', linkedEmail), password })
  assert.equal(mailboxAccount.status, 200)
  const outsideGoogle = await googleTestProof(publicOrigin, 'external-identity', linkedEmail)
  assert.equal((await call('account', undefined, outsideGoogle)).value.needsGoogleEmailVerification, true)
  assert.equal((await call('email', {}, outsideGoogle)).status, 400)
  assert.equal((await call('request-verification', { email: linkedEmail }, outsideGoogle)).status, 200)
  const googleToken = lastToken('google-email', linkedEmail)
  const different = await googleTestProof(publicOrigin, 'external-other', linkedEmail)
  assert.equal((await call('email', { emailToken: googleToken }, different)).status, 403)
  assert.equal((await call('email', { emailToken: googleToken }, outsideGoogle)).status, 401)
  assert.equal((await call('email', { emailToken: googleToken, password }, outsideGoogle)).value.accountId, mailboxAccount.value.accountId)

  // Recovery revokes sessions and the pin. Only a matching Gmail proof
  // can establish a new link without the replacement password.
  const newPassword = 'The waters of Europa'
  const reset = await call('recover', { email, newPassword, code: signup.value.code })
  assert.equal(reset.value.accountId, signup.value.accountId)
  assert.equal((await call('account', undefined, signIn.cookie)).value.user, null)
  const former = await googleTestProof(publicOrigin, 'player-identity', 'newaddress@gmail.com')
  assert.equal((await call('email', {}, former)).status, 404)
  assert.equal((await call('login', { email, password })).status, 401)
  const matching = await googleTestProof(publicOrigin, 'player-identity', email)
  assert.equal((await call('email', {}, matching)).value.accountId, signup.value.accountId)
  assert.equal((await call('login', { email, password: newPassword })).value.accountId, signup.value.accountId)
  assert.equal((await db.query('SELECT recovery FROM accounts WHERE email=$1', [email])).rows[0].recovery, digest(reset.value.code))
})

test('a passwordless Gmail seat can link directly, while Workspace requires recovery and a password', async t => {
  const config = googleTestConfig(publicOrigin)
  const { db, url } = await localServer(t, { PUBLIC_ORIGIN: publicOrigin,
    GOOGLE_CLIENT_ID: config.clientId, GOOGLE_CLIENT_SECRET: config.clientSecret, GOOGLE_COOKIE_SECRET: config.cookieSecret })
  const call = proxy(url)
  const email = 'legacy@example.org'
  const code = 'saved recovery key'
  await db.query(`INSERT INTO accounts(owner, username, recovery, profile, email)
    VALUES ($1,'Original',$2,'{}','legacy@gmail.com')`, [digest('original'), digest(code)])
  const gmail = await googleTestProof(publicOrigin, 'gmail-player', 'legacy@gmail.com')
  assert.equal((await call('account', undefined, gmail)).value.needsGoogleLink, undefined)
  const linked = await call('email', {}, gmail)
  assert.equal(linked.value.user, 'Original')
  assert.equal(linked.value.hasPassword, false)
  assert.deepEqual((await db.query('SELECT owner, recovery, google_subject FROM accounts')).rows,
    [{ owner: digest('original'), recovery: digest(code), google_subject: 'gmail-player' }])

  await db.query(`INSERT INTO accounts(owner, username, recovery, profile, email)
    VALUES ($1,'Legacy',$2,'{}',$3)`, [digest('legacy'), digest(code), email])
  const proof = await googleTestProof(publicOrigin, 'legacy-google', email, 'example.org')
  assert.equal((await call('account', undefined, proof)).value.needsGoogleLink, 'unavailable')
  assert.equal((await call('email', {}, proof)).status, 403)
  const password = 'Night in the station'
  const recovered = await call('recover', { email, code, newPassword: password })
  assert.equal(recovered.value.user, 'Legacy')
  assert.equal((await call('account', undefined, proof)).value.needsGoogleLink, 'password')
  assert.equal((await call('email', {}, proof)).status, 401)
  assert.equal((await call('email', { password: 'wrong' }, proof)).status, 401)
  assert.equal((await call('email', { password }, proof)).value.accountId, recovered.value.accountId)
})

test('granting admin access before the first Gmail link requires the game password', async t => {
  const config = googleTestConfig(publicOrigin)
  const { db, url } = await localServer(t, { PUBLIC_ORIGIN: publicOrigin, PUBLIC_REGISTRATION: '1',
    GOOGLE_CLIENT_ID: config.clientId, GOOGLE_CLIENT_SECRET: config.clientSecret, GOOGLE_COOKIE_SECRET: config.cookieSecret })
  const call = proxy(url)
  const email = 'operator@gmail.com'
  const password = 'North station lights'
  const signup = await call('register', { ...await verifiedSignup(db, 'Operator', email), password })
  assert.equal(signup.status, 200)
  const proof = await googleTestProof(publicOrigin, 'admin-player', email)
  assert.equal((await call('account', undefined, proof)).value.needsGoogleLink, undefined)
  await db.query('INSERT INTO admin_accounts SELECT owner FROM accounts WHERE email=$1', [email])
  assert.equal((await call('email', {}, proof)).status, 401)
  assert.equal((await call('account', undefined, proof)).value.needsGoogleLink, 'password')
  assert.equal((await call('email', { password: 'wrong' }, proof)).status, 401)
  assert.equal((await call('email', { password }, proof)).value.accountId, signup.value.accountId)
})

test('public email and Google signups remain open after the first 500 accounts', async t => {
  const config = googleTestConfig(publicOrigin)
  const { db, url } = await localServer(t, { PUBLIC_ORIGIN: publicOrigin, PUBLIC_REGISTRATION: '1',
    GOOGLE_CLIENT_ID: config.clientId, GOOGLE_CLIENT_SECRET: config.clientSecret, GOOGLE_COOKIE_SECRET: config.cookieSecret })
  const call = proxy(url)
  await db.query(`INSERT INTO accounts(owner, username, recovery, profile)
    SELECT 'owner-' || n, 'player-' || n, '', '{}' FROM generate_series(1, 500) AS n`)

  const email = await call('register', { ...await verifiedSignup(db, 'MailPlayer'), password: 'Night in the station' })
  assert.equal(email.status, 200)
  assert.equal(email.value.user, 'MailPlayer')
  const proof = await googleTestProof(publicOrigin, 'test-player', 'googleplayer@gmail.com')
  const google = await call('email', { username: 'GooglePlayer' }, proof)
  assert.equal(google.status, 200)
  assert.equal(google.value.user, 'GooglePlayer')
  assert.equal((await db.query('SELECT count(*)::int AS players FROM accounts')).rows[0].players, 502)
})

test('replicas accept a mailbox once and enforce one case-insensitive display name', async t => {
  const { db, a, b } = await accountNodes(t)
  const email = 'shared@example.org'
  const password = 'Different station lights'
  const first = await verifiedSignup(db, 'One', email)
  const second = await verifiedSignup(db, 'Two', email)
  const attempts = await Promise.all([a('register', { ...first, password }), b('register', { ...second, password })])
  assert.deepEqual(attempts.map(value => value.status).sort(), [200, 409])
  const row = (await db.query('SELECT owner,username,email FROM accounts')).rows
  assert.equal(row.length, 1)
  assert.equal(row[0].email, email)
  const survivor = attempts.find(value => value.status === 200)!
  const other = await a('register', { ...await verifiedSignup(db, 'Other'), password })
  const names = await Promise.all([
    a('display-name', { user: survivor.value.user, username: 'NewName' }, survivor.cookie),
    b('display-name', { user: other.value.user, username: 'newname' }, other.cookie),
  ])
  assert.deepEqual(names.map(value => value.status).sort(), [200, 409])
  assert.equal((await db.query("SELECT 1 FROM accounts WHERE lower(username)='newname'")).rowCount, 1)
})
