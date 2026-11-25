import type { IncomingMessage } from 'node:http'
import { createRemoteJWKSet, jwtVerify } from 'jose'

type AccessConfig = {
  issuer?: string
  audience?: string
  jwksUrl?: string
}

export function accessEmailVerifier({ issuer, audience, jwksUrl }: AccessConfig) {
  if ((issuer || audience || jwksUrl) && (!issuer || !audience || !/^https:\/\/[a-z0-9-]+\.cloudflareaccess\.com$/.test(issuer)))
    throw Error('Configure the Cloudflare Access team HTTPS origin and application audience together.')

  // The optional cluster relay serves only this team's public signing keys.
  // The configured issuer and audience remain the authority for every check.
  const keys = issuer && createRemoteJWKSet(new URL(jwksUrl || issuer + '/cdn-cgi/access/certs'))
  return async (req: Pick<IncomingMessage, 'headersDistinct'>): Promise<string | undefined> => {
    const assertions = req.headersDistinct['cf-access-jwt-assertion']
    if (!assertions) return undefined
    const denied = new Error('Could not verify your Cloudflare Access identity.')
    if (!keys || !audience || assertions.length !== 1) throw denied
    try {
      const { payload, protectedHeader } = await jwtVerify(assertions[0], keys, {
        algorithms: ['RS256'],
        issuer,
        audience,
        requiredClaims: ['exp', 'sub', 'email', 'type'],
      })
      if (typeof protectedHeader.kid !== 'string' || !protectedHeader.kid ||
          payload.type !== 'app' || typeof payload.sub !== 'string' || !payload.sub ||
          typeof payload.email !== 'string' || payload.email.length > 254 || !/^[^\s@\p{C}]+@[^\s@\p{C}]+$/u.test(payload.email))
        throw denied
      return payload.email.toLowerCase()
    } catch {
      throw denied
    }
  }
}

export const verifiedEmail = accessEmailVerifier({
  issuer: process.env.CLOUDFLARE_ACCESS_ISSUER,
  audience: process.env.CLOUDFLARE_ACCESS_AUDIENCE,
  jwksUrl: process.env.CLOUDFLARE_ACCESS_JWKS_URL,
})
