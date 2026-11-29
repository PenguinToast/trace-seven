import assert from 'node:assert/strict'
import test from 'node:test'
import { accountStorageKey, local, migrateAccountStorage, tab } from '../../ui/storage.ts'
import { bootstrapAccount, guestSignup, moveGuestSaves } from '../../ui/account/guest.ts'
import { campaignKey } from '../../ui/profile.ts'

function browserStorage() {
  const data = new Map<string, string>()
  return {
    getItem: (key: string) => data.get(key) ?? null,
    setItem: (key: string, value: string) => data.set(key, value),
    removeItem: (key: string) => data.delete(key),
  }
}

test('private browser saves follow the original player when someone reuses their display name', t => {
  Object.defineProperty(globalThis, 'window', { configurable: true, value: { sessionStorage: browserStorage() } })
  t.after(() => Reflect.deleteProperty(globalThis, 'window'))
  const original = { user: 'NewName', accountId: 'first', legacyStorageName: 'OldName' }
  const other = { user: 'OldName', accountId: 'second' }
  tab.set('user.OldName.draft', 'original deck')
  migrateAccountStorage(other)
  assert.equal(tab.get(accountStorageKey(other) + '.draft'), null)
  migrateAccountStorage(original)
  assert.equal(tab.get(accountStorageKey(original) + '.draft'), 'original deck')
  assert.equal(tab.get('user.OldName.draft'), null)
  tab.set(accountStorageKey(original) + '.draft', null)
  tab.set('user.OldName.draft', 'later draft from an old client')
  migrateAccountStorage(original)
  assert.equal(tab.get(accountStorageKey(original) + '.draft'), null)
})

test('signup moves the submitted guest profile and leaves concurrent guest edits intact', t => {
  Object.defineProperty(globalThis, 'window', { configurable: true, value: {
    localStorage: browserStorage(), sessionStorage: browserStorage(),
  } })
  t.after(() => Reflect.deleteProperty(globalThis, 'window'))
  local.set('custom', '{"corp":{"name":"First deck"}}')
  local.set(campaignKey, '{"chapter":1}')
  local.set('cardBack', '"Orbit"')
  local.set('draft', 'original')
  local.set('chapter-loadout', 'loadout')
  const submitted = guestSignup()
  assert.deepEqual(submitted.data, { custom: { corp: { name: 'First deck' } }, campaign: { chapter: 1 }, cardBack: 'Orbit' })
  local.set('custom', '{"corp":{"name":"Newer deck"}}')
  local.set('draft', 'newer')
  assert.equal(moveGuestSaves('account.new', submitted), false)
  assert.notEqual(local.get('seatToken'), submitted.token)
  assert.equal(local.get(campaignKey), null)
  assert.equal(local.get('cardBack'), null)
  assert.equal(local.get('custom'), '{"corp":{"name":"Newer deck"}}')
  assert.equal(local.get('draft'), 'newer')
  assert.equal(local.get('chapter-loadout'), null)
  assert.equal(tab.get('account.new.draft'), 'original')
  assert.equal(tab.get('account.new.chapter-loadout'), 'loadout')
})

test('guest bootstrap serializes first visits across tabs before opening their connections', async t => {
  let tail = Promise.resolve<unknown>(undefined)
  let credential = 0
  let issued = 0
  const locks = { request(name: string, read: () => Promise<unknown>) {
    assert.equal(name, 'trace7-account-bootstrap')
    return tail = tail.then(read)
  } }
  Object.defineProperty(navigator, 'locks', { configurable: true, value: locks })
  t.after(() => Reflect.deleteProperty(navigator, 'locks'))
  async function read() {
    const sent = credential
    await Promise.resolve()
    if (!sent) credential = ++issued
    return { user: null }
  }
  const [first, second] = await Promise.all([bootstrapAccount(read), bootstrapAccount(read)])
  assert.deepEqual(first, second)
  assert.equal(issued, 1)
})
