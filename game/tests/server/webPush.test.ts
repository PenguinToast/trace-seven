import assert from 'node:assert/strict'
import { createECDH, randomBytes } from 'node:crypto'
import test from 'node:test'
import { parsePushDevice } from '../../server/webPush.ts'

test('join alert registrations accept only browser push services and valid encryption keys', () => {
  const keys = { p256dh: createECDH('prime256v1').generateKeys().toString('base64url'),
    auth: randomBytes(16).toString('base64url') }
  const endpoint = 'https://web.push.apple.com/device-token'
  for (const url of [endpoint, 'https://fcm.googleapis.com/fcm/send/abc:def', 'https://fcm.googleapis.com/wp/abc',
    'https://updates.push.services.mozilla.com/wpush/v2/abc']) {
    assert.deepEqual(parsePushDevice({ endpoint: url, keys, owner: 'other' }), { endpoint: url, keys })
  }
  for (const url of ['https://127.0.0.1:4310/', 'https://web.push.apple.com:8443/device',
    'https://web.push.apple.com@other.test/device', 'https://web.push.apple.com.other.test/device',
    'https://fcm.googleapis.com/wp/../other', 'http://web.push.apple.com/device']) {
    assert.throws(() => parsePushDevice({ endpoint: url, keys }))
  }
  assert.throws(() => parsePushDevice({ endpoint, keys: { ...keys, auth: 'abc' } }))
  const invalidPoint = Buffer.alloc(65)
  invalidPoint[0] = 4
  assert.throws(() => parsePushDevice({ endpoint, keys: { ...keys, p256dh: invalidPoint.toString('base64url') } }))
})
