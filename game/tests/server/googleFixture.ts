import assert from 'node:assert/strict'
import { IncomingMessage, ServerResponse } from 'node:http'
import { Socket } from 'node:net'
import { generateKeyPair, exportJWK, SignJWT, type JWTPayload } from 'jose'
import { createGoogleOAuth } from '../../server/accounts/google.ts'

export function googleTestConfig(...origins: string[]) {
  return { origins, clientId: 'trace7-client', clientSecret: 'only-for-this-test',
    cookieSecret: Buffer.alloc(32, 15).toString('base64url') }
}

export function googleResponse() { return new ServerResponse(new IncomingMessage(new Socket())) }
export function googleCookie(res: ServerResponse, name: 'flow' | 'proof') {
  const all = res.getHeader('Set-Cookie') as string[]
  return all.find(value => value.startsWith('__Host-trace7-google-' + name + '='))!.split(';')[0]
}

// Exercise the same cookie issuer and signed ID token verification as Google.
// The local provider implements only the two fixed HTTPS endpoints used by the server.
export async function googleTestProvider(origin: string, ...aliases: string[]) {
  const config = googleTestConfig(origin, ...aliases)
  const keys = await generateKeyPair('RS256')
  const jwk = { ...await exportJWK(keys.publicKey), alg: 'RS256', kid: 'test-signing-key', use: 'sig' }
  const now = Math.floor(Date.now() / 1000)
  const provider = { claims: {} as JWTPayload, key: keys.privateKey, exchanges: [] as URLSearchParams[] }
  const providers = createGoogleOAuth(config, async (input, init) => {
    if (String(input) === 'https://www.googleapis.com/oauth2/v3/certs') return Response.json({ keys: [jwk] })
    assert.equal(String(input), 'https://oauth2.googleapis.com/token')
    assert.equal(init?.redirect, 'error')
    assert.equal(init?.method, 'POST')
    const body = init.body as URLSearchParams
    assert.equal(body.get('grant_type'), 'authorization_code')
    assert.equal(body.get('client_id'), config.clientId)
    assert.equal(body.get('client_secret'), config.clientSecret)
    assert.ok(config.origins.some(host => body.get('redirect_uri') === host + '/api/account/google/callback'))
    assert.equal(body.get('code'), 'code-from-google')
    provider.exchanges.push(body)
    const idToken = await new SignJWT({ aud: config.clientId, iss: 'https://accounts.google.com', iat: now,
      exp: now + 3600, email_verified: true, ...provider.claims }).setProtectedHeader({ alg: 'RS256', kid: jwk.kid }).sign(provider.key)
    return Response.json({ id_token: idToken })
  })!
  async function begin(host = origin) {
    const res = googleResponse()
    await providers.get(host)!.start({ headers: {}, url: '/api/account/google/start' }, res)
    const url = new URL(res.getHeader('Location') as string)
    return { res, url, cookie: googleCookie(res, 'flow'), state: url.searchParams.get('state')!,
      nonce: url.searchParams.get('nonce')!, challenge: url.searchParams.get('code_challenge')! }
  }
  async function callback(flow: string, query: string, host = origin) {
    const res = googleResponse()
    await providers.get(host)!.callback({ headers: { cookie: flow }, url: '/api/account/google/callback?' + query }, res)
    return res
  }
  return { google: providers.get(origin)!, providers, provider, begin, callback }
}

export async function googleTestProof(origin: string, subject: string, email: string, hostedDomain?: string): Promise<string> {
  const { provider, begin, callback } = await googleTestProvider(origin)
  const flow = await begin()
  provider.claims = { sub: subject, email, hd: hostedDomain, nonce: flow.nonce }
  const res = await callback(flow.cookie, 'state=' + flow.state + '&code=code-from-google')
  assert.equal(res.getHeader('Location'), '/?signin=google')
  return googleCookie(res, 'proof')
}
