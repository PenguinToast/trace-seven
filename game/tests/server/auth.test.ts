import test from 'node:test'
import assert from 'node:assert/strict'
import { once } from 'node:events'
import { decks } from '../../catalog.ts'
import { localServer } from './testServer.ts'

const username = 'medic'
const password = 'station nineteen'
const token = 'a'.repeat(64)
const data = {
  custom: { ['d'.repeat(64)]: { ...decks['starter-runner'], cards: { cleaver: 1 } } },
  campaign: { id: 'shift', number: 3, phase: 'opening', line: 1, flags: { contact: 'iara' } },
}

function api(origin: () => string) {
  return async (op: string, body?: object, cookie = '', from = origin()) => {
    const res = await fetch(origin() + '/api/' + op, {
      method: body ? 'POST' : 'GET',
      headers: { origin: from, cookie, 'Content-Type': 'application/json' },
      body: body && JSON.stringify(body),
    })
    const session = res.headers.get('set-cookie')
    if (session) {
      assert.match(session, /HttpOnly/i)
      assert.match(session, /SameSite=Strict/i)
    }
    return {
      status: res.status,
      value: await res.json(),
      cookie: session?.split(';')[0] ?? '',
    }
  }
}
const timeout = 20000

test(
  'registration claims a guest’s matches and retires open and returning guest seats',
  { timeout },
  async (t) => {
    const { url, peer, signed, restart } = await localServer(t)
    const call = api(url)
    const guest = await peer('a')
    const match = await guest.send('solo', { side: 'corp', runId: 'lessons', level: 0 })
    const before = await guest.send('watch', { match })

    const closed = once(guest.ws, 'close')
    const account = await call('register', { username: 'Medic', password, token, data })
    assert.equal(account.status, 200)
    assert.equal((await closed)[0], 4001)
    const returning = await peer('a')
    assert.equal((await once(returning.ws, 'close'))[0], 4001)
    assert.equal((await call('register', { username: 'other', password, token, data })).status, 409)

    await restart()
    const owner = await signed(username, account.cookie)
    assert.deepEqual((await owner.send('watch', { match })).view, before.view)
    assert.deepEqual((await call('account', undefined, account.cookie)).value, {
      user: username,
      version: 1,
      data,
    })

    const other = await call('register', { username: 'other', password, token: 'b'.repeat(64), data: {} })
    const stranger = await signed('other', other.cookie)
    await assert.rejects(stranger.send('watch', { match }))
    const staleTab = await signed(username, other.cookie)
    assert.equal((await once(staleTab.ws, 'close'))[0], 4001)
    assert.equal((await call('profile', { user: username, version: 1, data }, other.cookie)).status, 401)
    assert.deepEqual((await call('account', undefined, other.cookie)).value.data, {})
  },
)

test(
  'concurrent saves preserve one revision and notify only the account’s devices',
  { timeout },
  async (t) => {
    const { url, peer, signed } = await localServer(t)
    const call = api(url)
    const one = await call('register', { username, password, token, data })
    const two = await call('login', { username, password })
    const devices = [await signed(username, one.cookie), await signed(username, two.cookie), await peer('b')]
    const room = await devices[0].send('room', { side: 'corp', format: 'starter' })
    const notifications = devices.map(({ ws }) => {
      const versions: number[] = []
      ws.on('message', (raw) => {
        const msg = JSON.parse(String(raw))
        if (msg.profileVersion) versions.push(msg.profileVersion)
      })
      return versions
    })
    const ready = () => Promise.all(devices.map((d) => d.send('inspect', { room })))
    await ready()
    const updates = [2, 3].map((line) => ({ ...data, campaign: { ...data.campaign, line } }))
    const save = (cookie: string, version: number, data: object) =>
      call('profile', { user: username, version, data }, cookie)
    const results = await Promise.all([save(one.cookie, 1, updates[0]), save(two.cookie, 1, updates[1])])
    assert.deepEqual(results.map((r) => r.status).sort(), [200, 409])
    const accepted = updates[results.findIndex((r) => r.status === 200)]
    const conflict = results.find((r) => r.status === 409)!.value
    assert.deepEqual(conflict.data, accepted)
    assert.equal(conflict.version, 2)
    assert.equal((await save(one.cookie, 2, accepted)).value.version, 2)
    assert.equal((await save(one.cookie, 2, { campaign: { ...data.campaign, number: 0 } })).status, 400)
    const foreign = await call(
      'profile',
      { user: username, version: 2, data },
      one.cookie,
      'https://example.org',
    )
    assert.equal(foreign.status, 403)
    assert.deepEqual((await call('account', undefined, two.cookie)).value.data, accepted)
    await ready()
    assert.deepEqual(notifications, [[2], [2], []])
  },
)

test(
  'logout revokes one session and password changes or recovery revoke all sessions',
  { timeout },
  async (t) => {
    const { url, signed } = await localServer(t)
    const call = api(url)
    const one = await call('register', { username, password, token, data })
    const two = await call('login', { username, password })
    const first = await signed(username, one.cookie)
    const second = await signed(username, two.cookie)
    const room = await first.send('room', { side: 'runner', format: 'starter' })
    await second.send('inspect', { room })
    const revoked = once(first.ws, 'close')
    assert.equal((await call('logout', { user: username }, one.cookie)).status, 200)
    assert.equal((await revoked)[0], 4001)
    assert.equal((await call('account', undefined, one.cookie)).value.user, null)
    assert.equal((await second.send('inspect', { room })).side, 'runner')

    const renewed = await call('code', { user: username, password }, two.cookie)
    const recover = (code: string) =>
      call('recover', { username, code, newPassword: 'new station passphrase' })
    assert.equal((await recover(one.value.code)).status, 401)
    const closed = once(second.ws, 'close')
    const newPassword = 'night shift nineteen'
    const change = await call('password', { user: username, password, newPassword }, two.cookie)
    assert.equal(change.status, 200)
    assert.equal((await closed)[0], 4001)
    assert.equal((await call('account', undefined, two.cookie)).value.user, null)
    assert.equal((await call('login', { username, password })).status, 401)
    const another = await call('login', { username, password: newPassword })
    assert.equal(another.status, 200)
    const reset = await recover(renewed.value.code)
    assert.equal(reset.status, 200)
    assert.ok(reset.value.code)
    assert.equal((await recover(renewed.value.code)).status, 401)
    for (const session of [change, another])
      assert.equal((await call('account', undefined, session.cookie)).value.user, null)
    assert.deepEqual((await call('account', undefined, reset.cookie)).value.data, data)
  },
)
