import { createHash, createHmac } from 'node:crypto'
import type { IncomingMessage, ServerResponse } from 'node:http'
import { createRemoteJWKSet, customFetch, jwtVerify, SignJWT, type JWTPayload } from 'jose'
import { annotateStep, traceStep } from '../tracing.ts'
import { publicOrigins } from '../network.ts'
import { secret } from './credentials.ts'
import { emailAddress } from './email.ts'

const authorizeUrl = 'https://accounts.google.com/o/oauth2/v2/auth'
const tokenUrl = 'https://oauth2.googleapis.com/token'
const keysUrl = 'https://www.googleapis.com/oauth2/v3/certs'
const flowCookie = '__Host-trace7-google-flow'
const proofCookie = '__Host-trace7-google-proof'
const flowSeconds = 600
const proofSeconds = 300
const randomValue = /^[A-Za-z0-9_-]{43}$/
type GoogleRequest = Pick<IncomingMessage, 'url' | 'headers'>
type GoogleResponse = Pick<ServerResponse, 'statusCode' | 'getHeader' | 'setHeader'>

export type GoogleIdentity = { subject: string; email: string; authoritative: boolean; proofId: string }

function readCookie(req: GoogleRequest, name: string) {
  const values = req.headers.cookie?.split(';').map(value => value.trim()).filter(value => value.startsWith(name + '='))
  if (values?.length === 1 && values[0].length < 4096) return values[0].slice(name.length + 1)
}

function writeCookie(res: GoogleResponse, name: string, value: string, seconds: number) {
  const existing = res.getHeader('Set-Cookie') ?? []
  const sameSite = name === flowCookie ? 'Lax' : 'Strict'
  res.setHeader('Set-Cookie', [...(Array.isArray(existing) ? existing : [String(existing)]),
    name + '=' + value + '; Path=/; HttpOnly; Secure; SameSite=' + sameSite + '; Max-Age=' + seconds])
}

function redirect(res: GoogleResponse, destination: string) {
  // OAuth failures and cancellations return the same redirect status as success.
  if (destination.startsWith('/?signin='))
    annotateStep({ outcome: destination === '/?signin=google' ? 'ok' : destination === '/?signin=google-cancelled' ? 'cancelled' : 'error' })
  res.statusCode = 303
  res.setHeader('Location', destination)
  res.setHeader('Cache-Control', 'no-store')
  res.setHeader('Referrer-Policy', 'no-referrer')
}

export function createGoogleOAuth(config: { origins?: readonly string[]; clientId?: string; clientSecret?: string; cookieSecret?: string }, request = fetch) {
  const { origins = [], clientId, clientSecret, cookieSecret } = config
  if (!clientId && !clientSecret && !cookieSecret) return undefined
  if (!origins.length || !clientId || !clientSecret || origins.some(origin => new URL(origin).origin !== origin || !origin.startsWith('https://')))
    throw Error('Google sign-in needs PUBLIC_ORIGIN (canonical HTTPS), GOOGLE_CLIENT_ID and GOOGLE_CLIENT_SECRET.')
  if (!cookieSecret || !randomValue.test(cookieSecret) || Buffer.from(cookieSecret, 'base64url').toString('base64url') !== cookieSecret ||
      cookieSecret === clientSecret)
    throw Error('Set GOOGLE_COOKIE_SECRET to a separate random 32-byte base64url key shared by the game replicas.')
  const keys = createRemoteJWKSet(new URL(keysUrl), { [customFetch]: request, timeoutDuration: 5000 })
  const cookieKey = createHmac('sha256', Buffer.from(cookieSecret, 'base64url')).update('Trace Seven Google login cookies v1\0' + clientId).digest()
  const forOrigin = (origin: string) => {
    const redirectUri = origin + '/api/account/google/callback'
    function seal(claims: JWTPayload, audience: string, duration: number) {
      return new SignJWT(claims).setProtectedHeader({ alg: 'HS256' }).setIssuer(origin)
        .setAudience(audience).setIssuedAt().setExpirationTime(Math.floor(Date.now() / 1000) + duration).sign(cookieKey)
    }
    async function open(req: GoogleRequest, cookie: string) {
      const value = readCookie(req, cookie)
      if (!value) return undefined
      try {
        return (await jwtVerify(value, cookieKey, {
          algorithms: ['HS256'], issuer: origin, audience: cookie, requiredClaims: ['iat', 'exp'],
        })).payload
      } catch {
        return undefined
      }
    }

    return {
      async start(_req: GoogleRequest, res: GoogleResponse) {
        const state = secret(), nonce = secret(), verifier = secret()
        const url = new URL(authorizeUrl)
        url.search = new URLSearchParams({
          client_id: clientId, redirect_uri: redirectUri, response_type: 'code', scope: 'openid email',
          state, nonce, code_challenge: createHash('sha256').update(verifier).digest('base64url'), code_challenge_method: 'S256',
        }).toString()
        writeCookie(res, proofCookie, '', 0)
        writeCookie(res, flowCookie, await seal({ state, nonce, verifier }, flowCookie, flowSeconds), flowSeconds)
        redirect(res, url.href)
      },
      async callback(req: GoogleRequest, res: GoogleResponse) {
        const query = new URL(req.url || '/', origin).searchParams
        const flow = await open(req, flowCookie)
        if (!flow || typeof flow.state !== 'string' || query.getAll('state').length !== 1 || query.get('state') !== flow.state)
          return redirect(res, '/?signin=google-error')
        writeCookie(res, flowCookie, '', 0)
        if (query.has('error')) return redirect(res, query.get('error') === 'access_denied' ? '/?signin=google-cancelled' : '/?signin=google-error')
        const code = query.get('code')
        if (!code || code.length > 2048 || query.getAll('code').length !== 1 || typeof flow.verifier !== 'string')
          return redirect(res, '/?signin=google-error')
        try {
          const verifier = flow.verifier
          const tokens: unknown = await traceStep('auth.google_exchange', async () => {
            const response = await request(tokenUrl, {
              method: 'POST', redirect: 'error', signal: AbortSignal.timeout(6000),
              body: new URLSearchParams({ grant_type: 'authorization_code', code, client_id: clientId,
                client_secret: clientSecret, redirect_uri: redirectUri, code_verifier: verifier }),
            })
            if (!response.ok) return
            return response.json()
          })
          if (!tokens || typeof tokens !== 'object' || !('id_token' in tokens) ||
              typeof tokens.id_token !== 'string' || tokens.id_token.length > 16384)
            return redirect(res, '/?signin=google-error')
          const idToken = tokens.id_token
          const { payload } = await traceStep('auth.google_verify', () => jwtVerify(idToken, keys, {
            algorithms: ['RS256'], issuer: ['https://accounts.google.com', 'accounts.google.com'], audience: clientId,
            requiredClaims: ['exp', 'iat', 'sub', 'nonce', 'email', 'email_verified'], maxTokenAge: '10m',
          }))
          if (payload.aud !== clientId || (payload.azp !== undefined && payload.azp !== clientId) ||
              payload.nonce !== flow.nonce || typeof payload.sub !== 'string' || !/^[!-~]{1,255}$/.test(payload.sub) ||
              payload.email_verified !== true)
            return redirect(res, '/?signin=google-error')
          const email = emailAddress(payload.email)
          // Google can verify a third-party mailbox when the Google account is
          // created without retaining authority over its current mailbox owner.
          const authoritative = email.endsWith('@gmail.com') || (typeof payload.hd === 'string' && !!payload.hd)
          const proof = await seal({ sub: payload.sub, email, authoritative, jti: secret() }, proofCookie, proofSeconds)
          writeCookie(res, proofCookie, proof, proofSeconds)
          redirect(res, '/?signin=google')
        } catch {
          redirect(res, '/?signin=google-error')
        }
      },
      async identity(req: GoogleRequest): Promise<GoogleIdentity | undefined> {
        const proof = await open(req, proofCookie)
        if (proof && typeof proof.sub === 'string' && typeof proof.email === 'string' &&
            typeof proof.authoritative === 'boolean' && typeof proof.jti === 'string' && randomValue.test(proof.jti))
          return { subject: proof.sub, email: proof.email, authoritative: proof.authoritative, proofId: proof.jti }
      },
      clear(res: GoogleResponse) {
        writeCookie(res, proofCookie, '', 0)
      },
    }
  }
  return new Map(origins.map(origin => [origin, forOrigin(origin)]))
}

export const googleProviders = createGoogleOAuth({
  origins: publicOrigins, clientId: process.env.GOOGLE_CLIENT_ID, clientSecret: process.env.GOOGLE_CLIENT_SECRET,
  cookieSecret: process.env.GOOGLE_COOKIE_SECRET,
})
