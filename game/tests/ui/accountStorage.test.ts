import assert from 'node:assert/strict'
import test from 'node:test'
import { accountStorageKey, migrateAccountStorage, tab } from '../../ui/storage.ts'

test('private browser saves follow the original player when someone reuses their display name', t => {
  const data = new Map<string, string>()
  Object.defineProperty(globalThis, 'window', { configurable: true, value: { sessionStorage: {
    getItem: (key: string) => data.get(key) ?? null,
    setItem: (key: string, value: string) => data.set(key, value),
    removeItem: (key: string) => data.delete(key),
  } } })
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
