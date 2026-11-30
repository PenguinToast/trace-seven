import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import test from 'node:test'
import { generateKeyPair } from 'jose'
import { createGoogleOAuth } from '../../server/accounts/google.ts'
import { googleTestConfig, googleTestProvider, googleCookie, googleResponse } from './googleFixture.ts'

const origin = 'https://traceseven.example'
const config = googleTestConfig(origin)

test('a Google code is redeemed only by the initiating browser with PKCE and nonce, then exchanged for a host-only proof', async () => {
  const { google, provider, begin, callback } = await googleTestProvider(origin)
  const now = Math.floor(Date.now() / 1000)
  const first = await begin(), second = await begin()
  assert.equal(first.res.statusCode, 303)
  assert.equal(first.url.origin + first.url.pathname, 'https://accounts.google.com/o/oauth2/v2/auth')
  assert.equal(first.url.searchParams.get('scope'), 'openid email')
  assert.equal(first.url.searchParams.get('code_challenge_method'), 'S256')
  assert.equal(first.url.searchParams.get('redirect_uri'), origin + '/api/account/google/callback')
  assert.match(String(first.res.getHeader('Set-Cookie')), /HttpOnly; Secure; SameSite=Lax/)
  const query = 'state=' + first.state + '&code=code-from-google'
  for (const [flow, params] of [['', query], [second.cookie, query], [first.cookie, query + '&state=' + first.state],
    [first.cookie, query + '&code=another'], [first.cookie + '; ' + first.cookie, query]]) {
    assert.equal((await callback(flow, params)).getHeader('Location'), '/?signin=google-error')
  }
  assert.equal((await callback(first.cookie, 'state=' + first.state + '&error=access_denied')).getHeader('Location'), '/?signin=google-cancelled')
  assert.equal(provider.exchanges.length, 0)

  const claims = { sub: 'stable-subject', email: 'Player@Gmail.com', nonce: first.nonce }
  provider.claims = claims
  const valid = await callback(first.cookie, query)
  assert.equal(valid.getHeader('Location'), '/?signin=google')
  assert.equal(valid.getHeader('Cache-Control'), 'no-store')
  assert.equal(valid.getHeader('Referrer-Policy'), 'no-referrer')
  assert.equal(createHash('sha256').update(provider.exchanges[0].get('code_verifier')!).digest('base64url'), first.challenge)
  assert.match(String(valid.getHeader('Set-Cookie')), /HttpOnly; Secure; SameSite=Strict; Max-Age=300/)
  const proof = googleCookie(valid, 'proof')
  const identity = (await google.identity({ headers: { cookie: proof } }))!
  assert.deepEqual(identity, { subject: 'stable-subject', email: 'player@gmail.com', authoritative: true, proofId: identity.proofId })
  assert.match(identity.proofId, /^[A-Za-z0-9_-]{43}$/)
  assert.equal(await google.identity({ headers: { cookie: proof + '; ' + proof } }), undefined)
  const rotated = createGoogleOAuth({ ...config, cookieSecret: Buffer.alloc(32, 23).toString('base64url') })!.get(origin)!
  assert.equal(await rotated.identity({ headers: { cookie: proof } }), undefined)
  const cleared = googleResponse()
  cleared.setHeader('Set-Cookie', 'existing-session=valid')
  google.clear(cleared)
  assert.deepEqual((cleared.getHeader('Set-Cookie') as string[])[0], 'existing-session=valid')
  assert.match(String(cleared.getHeader('Set-Cookie')), /Max-Age=0/)

  for (const change of [{ nonce: second.nonce }, { sub: '' }, { aud: 'other-client' }, { azp: 'other-client' },
    { iss: 'https://other.example' }, { email: 'bad' }, { email_verified: false }, { exp: now - 1 },
    { iat: undefined }, { nbf: now + 3600 }]) {
    provider.claims = { ...claims, ...change }
    const result = await callback(first.cookie, query)
    assert.equal(result.getHeader('Location'), '/?signin=google-error')
    assert.ok(!(result.getHeader('Set-Cookie') as string[]).some(value => value.includes('-proof=')))
  }
  for (const hd of [undefined, 'work.example']) {
    provider.claims = { ...claims, email: 'player@work.example', hd }
    const res = await callback(first.cookie, query)
    assert.equal((await google.identity({ headers: { cookie: googleCookie(res, 'proof') } }))?.authoritative, !!hd)
  }
  provider.key = (await generateKeyPair('RS256')).privateKey
  assert.equal((await callback(first.cookie, query)).getHeader('Location'), '/?signin=google-error')
})

test('Google uses the initiating host for both redirects and isolates each host’s flow and proof cookies', async () => {
  const alias = 'https://netrunner.example'
  const { providers, provider, begin, callback } = await googleTestProvider(origin, alias)
  assert.equal(providers.get('https://unknown.example'), undefined)
  for (const [host, other] of [[alias, origin], [origin, alias]]) {
    const flow = await begin(host)
    const uri = host + '/api/account/google/callback'
    assert.equal(flow.url.searchParams.get('redirect_uri'), uri)
    const query = 'code=code-from-google&state=' + flow.state
    const before = provider.exchanges.length
    assert.equal((await callback(flow.cookie, query, other)).getHeader('Location'), '/?signin=google-error')
    assert.equal(provider.exchanges.length, before)
    provider.claims = { sub: 'same-account', email: 'one@gmail.com', nonce: flow.nonce }
    const completed = await callback(flow.cookie, query, host)
    assert.equal(completed.getHeader('Location'), '/?signin=google')
    assert.equal(provider.exchanges.at(-1)?.get('redirect_uri'), uri)
    assert.doesNotMatch(String(completed.getHeader('Set-Cookie')), /;\s*Domain=/i)
    const req = { headers: { cookie: googleCookie(completed, 'proof') } }
    assert.equal((await providers.get(host)!.identity(req))?.subject, 'same-account')
    assert.equal(await providers.get(other)!.identity(req), undefined)
  }
})

test('Google credentials require a canonical HTTPS origin and are optional on other deployments', () => {
  assert.equal(createGoogleOAuth({}), undefined)
  assert.throws(() => createGoogleOAuth({ ...config, origins: [] }))
  assert.throws(() => createGoogleOAuth({ ...config, origins: [origin, 'http://traceseven.example'] }))
  assert.throws(() => createGoogleOAuth({ ...config, origins: [origin + '/subpath'] }))
  assert.throws(() => createGoogleOAuth({ ...config, clientSecret: undefined }))
  assert.throws(() => createGoogleOAuth({ ...config, cookieSecret: undefined }))
  assert.throws(() => createGoogleOAuth({ ...config, cookieSecret: config.clientSecret }))
})
