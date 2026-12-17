import { createECDH, ECDH } from 'node:crypto'
import type pg from 'pg'
import { generateRequestDetails, generateVAPIDKeys } from 'web-push'
import { publicOrigin } from './network.ts'
import { check, Invalid, isRecord } from './validation.ts'

export type PushDevice = { endpoint: string; keys: { p256dh: string; auth: string } }

// The browser supplies the destination. Only send to known push services,
// never to an arbitrary URL, even if a provider returns a redirect.
export function parsePushDevice(value: unknown): PushDevice {
  check(isRecord(value) && typeof value.endpoint === 'string' && value.endpoint.length <= 2048 && isRecord(value.keys))
  const { endpoint, keys: { p256dh, auth } } = value
  const url = URL.parse(endpoint)
  check(url && url.href === endpoint && url.protocol === 'https:' && !url.port && !url.username && !url.password &&
    !url.hash && url.pathname.length > 1)
  check((url.hostname === 'fcm.googleapis.com' && /^\/(fcm\/send|wp)\/.+/.test(url.pathname)) ||
    url.hostname === 'web.push.apple.com' ||
    (url.hostname === 'updates.push.services.mozilla.com' && url.pathname.startsWith('/wpush/')))
  check(typeof p256dh === 'string' && /^[\w-]{87}$/.test(p256dh) &&
    typeof auth === 'string' && /^[\w-]{22}$/.test(auth))
  const key = Buffer.from(p256dh, 'base64url')
  check(key[0] === 4 && key.toString('base64url') === p256dh && Buffer.from(auth, 'base64url').toString('base64url') === auth)
  try { ECDH.convertKey(key, 'prime256v1') }
  catch { throw new Invalid('Invalid request') }
  return { endpoint, keys: { p256dh, auth } }
}

// Subscriptions are bound to this application key. Replicas and restarts
// must use the same key, including when several servers first boot together.
export async function loadWebPush(db: pg.Client) {
  const read = async () => (await db.query<{ private_key: string }>(
    'SELECT private_key FROM join_push_keys WHERE id')).rows[0]?.private_key
  let privateKey = await read()
  if (!privateKey) {
    await db.query('INSERT INTO join_push_keys (id, private_key) VALUES (true, $1) ON CONFLICT DO NOTHING',
      [generateVAPIDKeys().privateKey])
    privateKey = await read()
  }
  const key = createECDH('prime256v1')
  key.setPrivateKey(Buffer.from(privateKey, 'base64url'))
  const publicKey = key.getPublicKey().toString('base64url')
  const vapidDetails = { publicKey, privateKey, subject: publicOrigin ?? 'https://traceseven.net' }
  return {
    publicKey,
    async send(subscription: PushDevice, payload: { token: string; body: string }) {
      const { endpoint, headers, body } = generateRequestDetails(parsePushDevice(subscription),
        JSON.stringify(payload), { vapidDetails, TTL: 600, urgency: 'high', contentEncoding: 'aes128gcm' })
      const response = await fetch(endpoint, {
        method: 'POST', headers, body: new Uint8Array(body!), redirect: 'manual', signal: AbortSignal.timeout(10_000),
      })
      await response.body?.cancel()
      return response.status
    },
  }
}
