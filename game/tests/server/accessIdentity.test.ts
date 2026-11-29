import test from 'node:test'
import assert from 'node:assert/strict'
import { createServer } from 'node:http'
import { once } from 'node:events'
import type { AddressInfo } from 'node:net'
import { exportJWK, generateKeyPair, SignJWT, type JWTPayload } from 'jose'
import { accessIdentityVerifier } from '../../server/accessIdentity.ts'

test('only a signed user assertion from the configured Access application supplies an email', async (t) => {
  const issuer = 'https://example.cloudflareaccess.com'
  const audience = 'our-game'
  const { privateKey, publicKey } = await generateKeyPair('RS256')
  const jwk = { ...await exportJWK(publicKey), kid: 'test', alg: 'RS256', use: 'sig' }
  let lookups = 0
  const relay = createServer((_req, res) => {
    lookups++
    res.writeHead(200, { 'Content-Type': 'application/json' }).end(JSON.stringify({ keys: [jwk] }))
  })
  relay.listen(0, '127.0.0.1')
  await once(relay, 'listening')
  t.after(() => { relay.closeAllConnections(); relay.close() })
  const jwksUrl = 'http://127.0.0.1:' + (relay.address() as AddressInfo).port
  const verify = accessIdentityVerifier({ issuer, audience, jwksUrl })
  const request = (assertion: string) => ({ headersDistinct: { 'cf-access-jwt-assertion': [assertion] } })
  const now = Math.floor(Date.now() / 1000)
  const claims = { type: 'app', sub: 'player', aud: [audience], iss: issuer, email: 'Pilot@Example.org', nbf: now - 5, exp: now + 60 }
  const token = (payload: JWTPayload, key = privateKey, kid: string | undefined = 'test') =>
    new SignJWT(payload).setProtectedHeader({ alg: 'RS256', kid }).sign(key)

  assert.equal(await verify({ headersDistinct: { 'cf-access-authenticated-user-email': ['unverified@example.org'] } }), undefined)
  const valid = await token(claims)
  assert.deepEqual(await verify(request(valid)), { email: 'pilot@example.org', expiresAt: claims.exp * 1000 })
  await assert.rejects(verify({ headersDistinct: { 'cf-access-jwt-assertion': [valid, valid] } }))
  for (const change of [
    { iss: 'https://other.cloudflareaccess.com' }, { aud: ['different-app'] },
    { exp: now - 5 }, { exp: undefined }, { nbf: now + 60 },
    { type: 'org' }, { sub: '' }, { email: undefined }, { email: 'invalid' },
  ]) {
    await assert.rejects(verify(request(await token({ ...claims, ...change }))))
  }
  const other = await generateKeyPair('RS256')
  await assert.rejects(verify(request(await token(claims, other.privateKey))))
  await assert.rejects(verify(request(await token(claims, privateKey, 'missing'))))
  assert.equal(lookups, 1)
  await assert.rejects(accessIdentityVerifier({})(request(valid)))
  assert.throws(() => accessIdentityVerifier({ issuer }))
})
