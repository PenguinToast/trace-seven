import assert from 'node:assert/strict'
import test from 'node:test'
import { accountStorageKey, local, migrateAccountStorage, tab } from '../../ui/storage.ts'
import { bootstrapAccount, guestSignup, moveGuestSaves } from '../../ui/account/guest.ts'
import { campaignKey, editGuestDeckPrefs, sameAccount } from '../../ui/profile.ts'
import { editDeckLabel, newLabelId } from '../../deckOrganization.ts'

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

test('Guest per-deck rules persist through signup without capturing later deck preferences', t => {
  Object.defineProperty(globalThis, 'window', { configurable: true, value: {
    localStorage: browserStorage(), sessionStorage: browserStorage(),
  } })
  t.after(() => Reflect.deleteProperty(globalThis, 'window'))
  assert.equal(guestSignup().data.skirmishChoice, undefined)
  local.set('skirmishChoice', 'null')
  local.set('deckChoice', '{"exact":"open"}')
  const submitted = guestSignup()
  assert.equal(submitted.data.skirmishChoice, null)
  const account = { user: 'NewPlayer', accountId: 'new', version: 1, data: submitted.data }
  local.set('deckChoice', '{"current":"startup"}')
  moveGuestSaves(account, submitted)
  assert.equal(local.get('skirmishChoice'), null)
  assert.deepEqual(guestSignup().data.deckChoice, { current: 'startup' })
})

test('Signup transfers an explicit solo pace, including an older Skirmish choice, independently of lessons', t => {
  Object.defineProperty(globalThis, 'window', { configurable: true, value: { localStorage: browserStorage() } })
  t.after(() => Reflect.deleteProperty(globalThis, 'window'))
  local.set('guest.opponentSteps.lessons', 'true')
  assert.equal(guestSignup().data.soloSteps, undefined)
  local.set('guest.opponentSteps.skirmish', 'true')
  const older = guestSignup()
  assert.equal(older.data.soloSteps, true)
  local.set('guest.opponentSteps.solo', 'false')
  const account = { user: 'Player', accountId: 'new', version: 1, data: older.data }
  moveGuestSaves(account, older)
  const newer = guestSignup()
  assert.equal(newer.data.soloSteps, false)
  moveGuestSaves({ ...account, data: newer.data }, newer)
  assert.equal(guestSignup().data.soloSteps, undefined)
  assert.equal(local.get('guest.opponentSteps.lessons'), 'true')
})

test('A failed guest save keeps the previous preferences on disk and the label deletion in memory for retry', t => {
  const disk = browserStorage()
  Object.defineProperty(globalThis, 'window', { configurable: true, value: { localStorage: disk } })
  t.after(() => Reflect.deleteProperty(globalThis, 'window'))
  const label = newLabelId('Private', {})
  const original = JSON.stringify({
    decks: { 'spar-hb': { labels: [label], favorite: true } },
    labels: { [label]: { name: 'Private', color: 'mint' } },
  })
  local.set('deckPrefs', original)
  const write = disk.setItem
  disk.setItem = () => { throw Error('Storage full') }
  assert.equal(editGuestDeckPrefs(p => editDeckLabel(p, label, null, 'mint')).saved, false)
  assert.equal(disk.getItem('deckPrefs'), original)
  disk.setItem = write
  const { saved, deckPrefs } = editGuestDeckPrefs(p => p)
  assert.equal(saved, true)
  assert.deepEqual(deckPrefs, { decks: { 'spar-hb': { favorite: true } }, labels: {}, deleted: [label] })
  assert.deepEqual(JSON.parse(disk.getItem('deckPrefs')!), deckPrefs)
})

test('Signup keeps saved decks and labels together during concurrent guest edits or an unconfirmed transfer', t => {
  Object.defineProperty(globalThis, 'window', { configurable: true, value: {
    localStorage: browserStorage(), sessionStorage: browserStorage(),
  } })
  t.after(() => Reflect.deleteProperty(globalThis, 'window'))
  const id = 'c'.repeat(64), label = newLabelId('League', {})
  local.set('custom', JSON.stringify({ [id]: { side: 'runner', name: 'Private deck' } }))
  const original = {
    decks: { [id]: { favorite: true, labels: [label] } },
    labels: { [label]: { name: 'League', color: 'mint' } },
  }
  local.set('deckPrefs', JSON.stringify(original))
  const submitted = guestSignup()
  const account = { user: 'Player', accountId: 'new', version: 1, data: submitted.data }
  assert.deepEqual(submitted.data.deckPrefs, original)
  assert.deepEqual(moveGuestSaves({ ...account, data: {} }, submitted), { retainedGuestData: true })
  assert.deepEqual(moveGuestSaves({ ...account, data: { deckPrefs: submitted.data.deckPrefs } }, submitted),
    { retainedGuestData: true })
  assert.deepEqual(guestSignup().data, submitted.data)
  editGuestDeckPrefs(p => editDeckLabel(p, label, 'Friends', 'pink'))
  moveGuestSaves(account, submitted)
  const latest = guestSignup()
  assert.deepEqual(latest.data.custom, submitted.data.custom)
  assert.deepEqual(latest.data.deckPrefs?.labels[label], { name: 'Friends', color: 'pink' })
  assert.deepEqual(moveGuestSaves(account, latest), { retainedGuestData: true })
  moveGuestSaves({ ...account, data: latest.data }, latest)
  assert.equal(local.get('custom'), null)
  assert.equal(local.get('deckPrefs'), null)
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
  const account = { user: 'NewPlayer', accountId: 'new', version: 1, data: {} }
  assert.deepEqual(moveGuestSaves(account, submitted), { retainedGuestData: false })
  assert.notEqual(local.get('seatToken'), submitted.token)
  assert.equal(local.get(campaignKey), null)
  assert.equal(local.get('cardBack'), null)
  assert.equal(local.get('custom'), '{"corp":{"name":"Newer deck"}}')
  assert.equal(local.get('draft'), 'newer')
  assert.equal(local.get('chapter-loadout'), null)
  assert.equal(tab.get('account.new.draft'), 'original')
  assert.equal(tab.get('account.new.chapter-loadout'), 'loadout')
})

test('passwordless signup claims guest saves without a recovery key, while an existing login leaves them alone', t => {
  Object.defineProperty(globalThis, 'window', { configurable: true, value: {
    localStorage: browserStorage(), sessionStorage: browserStorage(),
  } })
  t.after(() => Reflect.deleteProperty(globalThis, 'window'))
  local.set('custom', '{"runner":{"name":"Private list"}}')
  local.set('seenTips', '["unknown","program-install"]')
  local.set('tipHistory', '{"seenTips":["card-menu"],"tipMatches":["match-1"]}')
  local.set('nickname', '"OldGuest"')
  local.set('draft', 'private draft')
  const submitted = guestSignup()
  assert.deepEqual(submitted.data.seenTips, ['card-menu', 'program-install'])
  assert(!('tipMatches' in submitted.data))
  const account = { user: 'Player', accountId: 'new', version: 1,
    data: { seenTips: submitted.data.seenTips }, hasPassword: false }
  assert.equal(moveGuestSaves(account), undefined)
  assert.equal(local.get('draft'), 'private draft')
  assert.deepEqual(moveGuestSaves(account, submitted), { retainedGuestData: false })
  assert.notEqual(local.get('seatToken'), submitted.token)
  for (const key of ['custom', 'nickname', 'draft', 'seenTips', 'tipHistory']) assert.equal(local.get(key), null)
  assert.equal(tab.get('account.new.draft'), 'private draft')
  assert(sameAccount(account, { ...account, version: 2 }))
  assert(!sameAccount(account, { ...account, accountId: 'another' }))
})

test('Guest styles and animations transfer only after an account claims exactly the submitted selections', t => {
  Object.defineProperty(globalThis, 'window', { configurable: true, value: {
    localStorage: browserStorage(), sessionStorage: browserStorage(),
  } })
  t.after(() => Reflect.deleteProperty(globalThis, 'window'))
  local.set('cardStyles', JSON.stringify({ unlocked: ['https://example.org/picture'], equipped: [] }))
  assert.equal(guestSignup().data.cardStyles, undefined)
  const cardStyles = { unlocked: ['overdrive_probe'], equipped: ['overdrive_probe'] }
  local.set('cardStyles', JSON.stringify(cardStyles))
  const printings = { sure_gamble: '01050' }
  local.set('printings', JSON.stringify(printings))
  const cardAnimations = { hedge_fund: 'Vault lock' } as const
  local.set('cardAnimations', JSON.stringify({ ...cardAnimations, sure_gamble: 'Vault lock', deck: 'private' }))
  const submitted = guestSignup()
  assert.deepEqual(submitted.data.cardStyles, cardStyles)
  assert.deepEqual(submitted.data.printings, printings)
  assert.deepEqual(submitted.data.cardAnimations, cardAnimations)
  const account = { user: 'Player', accountId: 'new', version: 1, data: { cardStyles, cardAnimations, printings } }
  assert.deepEqual(moveGuestSaves({ ...account, data: {} }, submitted), { retainedGuestData: true })
  assert.deepEqual(guestSignup().data.cardStyles, cardStyles)
  assert.deepEqual(guestSignup().data.printings, printings)
  assert.deepEqual(guestSignup().data.cardAnimations, cardAnimations)
  const edited = { ...cardStyles, equipped: [] }
  local.set('cardStyles', JSON.stringify(edited))
  local.set('cardAnimations', '{}')
  local.set('printings', '{}')
  moveGuestSaves(account, submitted)
  assert.deepEqual(guestSignup().data.cardStyles, edited)
  assert.deepEqual(guestSignup().data.cardAnimations, {})
  assert.deepEqual(guestSignup().data.printings, {})
  moveGuestSaves({ ...account, data: { cardStyles: edited, cardAnimations: {}, printings: {} } }, guestSignup())
  assert.equal(local.get('cardStyles'), null)
  assert.equal(local.get('cardAnimations'), null)
  assert.equal(local.get('printings'), null)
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
