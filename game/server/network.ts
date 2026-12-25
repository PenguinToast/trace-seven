// The asset test server uses the configured origin for canonical URLs.
export const publicOrigin = process.env.PUBLIC_ORIGIN || undefined
const aliases = process.env.PUBLIC_ORIGIN_ALIASES
if (aliases && !publicOrigin) throw Error('PUBLIC_ORIGIN_ALIASES requires PUBLIC_ORIGIN')
const publicOrigins: readonly string[] = publicOrigin
  ? [publicOrigin, ...(aliases ? aliases.split(',').map(value => value.trim()) : [])]
  : []
for (const value of publicOrigins) {
  const url = new URL(value)
  if (url.origin !== value || url.protocol !== 'https:' || !/^[a-z0-9.-]+$/.test(url.hostname))
    throw Error('Public origins must be exact HTTPS origins with no trailing slash')
}
const host = process.env.HOST || '127.0.0.1'
if (!['127.0.0.1', '::1'].includes(host))
  throw Error('Bind HOST to loopback. For remote play configure PUBLIC_ORIGIN and a local HTTPS proxy.')
if (publicOrigin && process.geteuid?.() === 0)
  throw Error('Run the public game under a dedicated unprivileged account.')
