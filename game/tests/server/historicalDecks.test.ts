import { library } from '../../lists.ts'
import { localServer, session } from './testServer.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import { decks, knownFormat } from '../../catalog.ts'
import { serializeProfile } from '../../server/accounts/profile.ts'
import { cleanDeck } from '../../server/validation.ts'
import { playbackVersion } from '../../protocol.ts'
import { chosenFormat, defaultChoice, latest, roomChoice } from '../../ruleChoice.ts'
import { deckLabelKey, maxDeckLabelLength, maxDeckLabels, maxRecentDecks, newLabelId, type DeckPrefs } from '../../deckOrganization.ts'

test('A regular room choice follows list updates while exact and legacy choices preserve the reviewed edition', () => {
  const format = 'history:standard-elevation:standard_ban_list_25_10'
  const follow = roomChoice({ format, ruleChoice: { current: 'standard' } })
  const pinned = roomChoice({ format, ruleChoice: { exact: format } })
  assert.equal(chosenFormat(follow), latest('standard'))
  assert.equal(chosenFormat(pinned), format)
  assert.deepEqual(roomChoice({ format }), pinned)
  const today = chosenFormat(follow)
  assert.deepEqual(roomChoice({ format: today, ruleChoice: { exact: today } }), { exact: today })
  for (const format of ['open', 'unlimited', 'starter']) assert.deepEqual(roomChoice({ format }), { exact: format })
  for (const format of ['core', 'system_gateway', 'missing']) assert.deepEqual(roomChoice({ format }), defaultChoice)
})

test('Private setup preferences survive saves from older clients and validate each mode independently', () => {
  const preferences = { deckChoice: { exact: latest('startup') }, skirmishChoice: { current: 'eternal' } }
  const previous = serializeProfile(preferences)
  assert.deepEqual(JSON.parse(serializeProfile({}, previous)), preferences)
  assert.deepEqual(JSON.parse(serializeProfile({ skirmishChoice: null }, previous)), { ...preferences, skirmishChoice: null })
  assert.doesNotThrow(() => serializeProfile({ skirmishChoice: { exact: 'starter' } }))
  for (const choice of [{ current: 'open' }, { exact: 'core' }, { exact: 'constructor' },
    { exact: 'standard', current: 'standard' }, { current: 'startup', privateDeck: 'a' }]) {
    assert.throws(() => serializeProfile({ deckChoice: choice }))
    assert.throws(() => serializeProfile({ skirmishChoice: choice }))
  }
  assert.throws(() => serializeProfile({ deckChoice: { exact: 'starter' } }))
})

test('Drafts retain exact editions and playable decks must match the room. Unknown combinations fail closed', () => {
  const format = 'history:standard-elevation:standard_ban_list_25_10'
  const deck = { ...decks.docklands, format }
  const token = 'b'.repeat(64)
  const save = (format: string) => serializeProfile({ custom: { [token]: { ...deck, format } } })
  const saved = JSON.parse(save(format)).custom[token]
  assert.equal(cleanDeck(saved, 'runner', format).format, format)
  assert.throws(() => cleanDeck(saved, 'runner', 'standard'))
  for (const id of ['constructor', 'history:standard-vantage_point:', format + ':',
    'history:standard-elevation:napd_mwl_1_0', 'history:standard-elevation:startup_balance_update_25_04']) {
    assert(!knownFormat(id))
    assert.throws(() => save(id))
    assert.throws(() => cleanDeck({ ...deck, format: id }, 'runner'))
  }
})

test('Deck organization stays private, survives older saves and follows deletions even from an older tab', () => {
  const id = 'e'.repeat(64), preset = 'reboot-precon-4', deck = library[preset]
  const custom = { [id]: deck }
  const deckOrganization = {
    [id]: { favorite: true, labels: ['友だち 👨‍👩‍👧', 'Tournoi'], archived: true },
    [preset]: { recent: 1234 },
  }
  // Guest signup and the first save of a legacy account both migrate names.
  const legacy = { custom, deckOrganization }
  const saved = serializeProfile(legacy, undefined, [], true)
  const { deckPrefs }: { deckPrefs: DeckPrefs } = JSON.parse(saved)
  assert.deepEqual(JSON.parse(saved), { custom, deckPrefs })
  assert.deepEqual(JSON.parse(serializeProfile({ custom }, JSON.stringify(legacy))), { custom, deckPrefs })
  assert.deepEqual(deckPrefs.decks[id].labels!.map(key => deckPrefs.labels[key].name), deckOrganization[id].labels)
  const older = { ...deckOrganization, 'retired-preset': { favorite: true } }
  assert.deepEqual(JSON.parse(serializeProfile({ custom, deckOrganization: older })).deckPrefs, deckPrefs)
  const deleted = JSON.parse(serializeProfile({ custom: {}, deckOrganization }, saved))
  assert.deepEqual(deleted.deckPrefs.decks, { [preset]: { recent: 1234 } })
  assert.deepEqual(deleted.deckPrefs.labels, {})
  assert.throws(() => serializeProfile({ custom: { [id]: { ...deck, deckPrefs } } }))
  assert.deepEqual(cleanDeck({ ...deck, deckPrefs }, deck.side), cleanDeck(deck, deck.side))
  for (const meta of [
    { labels: ['bad\u0000'] }, { labels: ['bad\udfff'] }, { labels: ['bad\u202e'] }, { labels: ['\u200b'] },
    { labels: [' untrimmed'] }, { labels: ['A', 'ａ'] }, { labels: ['x'.repeat(33)] },
    { labels: Array.from({ length: maxDeckLabels + 1 }, (_, n) => String(n)) },
    { favorite: 'yes' }, { recent: -1 }, { recent: 1.5 }, { notes: 'private' },
  ]) assert.throws(() => serializeProfile({ custom, deckOrganization: { [id]: meta } }))
  for (const key of ['__proto__', 'constructor', preset])
    assert.throws(() => serializeProfile({ deckOrganization: { [key]: { archived: true } } }))
})

test('Recent deck limits apply separately to each side and leave older favorites intact', () => {
  const ids = Array.from({ length: maxRecentDecks + 1 }, (_, i) => String(i).padStart(64, '0'))
  const custom = Object.fromEntries(ids.map(id => [id, library['spar-anarch']]))
  const deckOrganization = Object.fromEntries([...ids, 'spar-hb'].map((id, i) => [id, {
    favorite: true, recent: id === 'spar-hb' ? 1 : i + 2,
  }]))
  const saved = JSON.parse(serializeProfile({ custom, deckOrganization })).deckPrefs.decks
  assert.deepEqual(saved, { ...deckOrganization, [ids[0]]: { favorite: true } })
})

test('Private palette settings use only live label keys and safe named colors', () => {
  // Normalization expands this character to 18, exceeding the display name limit.
  const expanded = 'ﷺ'.repeat(maxDeckLabelLength)
  const deckOrganization = { 'spar-hb': { labels: [expanded, '__proto__', 'Test'] } }
  const deckLabelColors = { [':' + deckLabelKey(expanded)]: 'orange', ':__proto__': 'pink' }
  const saved = serializeProfile({ deckOrganization, deckLabelColors: { ...deckLabelColors, ':gone': 'mint', ':test': 'blue' } })
  const { deckPrefs }: { deckPrefs: DeckPrefs } = JSON.parse(saved)
  assert.equal(Object.keys(deckPrefs.labels).length, 3)
  assert.deepEqual(deckPrefs.decks['spar-hb'].labels!.map(id => deckPrefs.labels[id]), [
    { name: expanded, color: 'orange' }, { name: '__proto__', color: 'pink' }, { name: 'Test', color: 'blue' },
  ])
  assert.deepEqual(JSON.parse(serializeProfile({ deckOrganization: {}, deckLabelColors: {} }, saved)), { deckPrefs })
  for (const invalid of [
    { ':test': '#ff92ae' }, { ':test': 'url(https://evil.example)' }, { ':test': 'constructor' },
    { ['__proto__']: 'orange' }, { ':': 'orange' }, { ':bad\u202e': 'orange' },
    { [':' + 'a'.repeat(1000)]: 'purple' },
  ]) assert.throws(() => serializeProfile({ deckOrganization, deckLabelColors: invalid }))
})

test('Older tabs cannot roll back a rename or revive a deleted ID, even if the name is reused', () => {
  const a = newLabelId(), b = newLabelId(), c = newLabelId()
  const deckPrefs: DeckPrefs = {
    decks: { 'spar-hb': { favorite: true, labels: [a] } }, labels: { [a]: { name: 'Renamed', color: 'orange' } },
    deleted: [b],
  }
  const saved = serializeProfile({ deckPrefs })
  const stale = { deckOrganization: { 'spar-hb': { labels: ['Old', 'Deleted'] } }, deckLabelColors: { ':old': 'yellow' } }
  assert.deepEqual(JSON.parse(serializeProfile(stale, saved)), { deckPrefs })
  const update: DeckPrefs = {
    decks: { 'spar-hb': { favorite: true, labels: [b, c] } },
    labels: { [b]: { name: 'Deleted', color: 'blue' }, [c]: { name: 'Renamed', color: 'pink' } }, deleted: [a],
  }
  const merged = JSON.parse(serializeProfile({ deckPrefs: update }, saved)).deckPrefs
  assert.deepEqual(merged.decks, { 'spar-hb': { favorite: true, labels: [c] } })
  assert.deepEqual(merged.labels, { [c]: update.labels[c] })
  assert.deepEqual(new Set(merged.deleted), new Set([a, b]))
})

test('Invalid ID catalogs and memberships cannot fall back to the legacy profile', () => {
  const id = newLabelId(), label = { name: 'Private', color: 'mint' }
  const decks = { 'spar-hb': { labels: [id] } }, labels = { [id]: label }
  for (const deckPrefs of [
    null, { decks }, { labels }, { decks, labels, extra: true },
    { decks, labels: { [id]: { ...label, name: 'bad\u202e' } } },
    { decks, labels: { [id]: { ...label, color: 'url(https://evil.example)' } } },
    { decks, labels: {} }, { decks, labels: { ...labels, [newLabelId()]: { ...label, name: 'ＰＲＩＶＡＴＥ' } } },
    { decks, labels: { ['__proto__']: label } }, { decks, labels, deleted: ['constructor'] }, { decks, labels, deleted: [id] },
    { decks: { 'spar-hb': { labels: [id, id] } }, labels },
    { decks: { 'spar-hb': { archived: true } }, labels },
  ]) assert.throws(() => serializeProfile({ deckPrefs, deckOrganization: {} }), /Invalid deck library/)
})

test('An MWL room starts with the announced edition even if both decks were built under other rules', async t => {
  const { peer } = await localServer(t)
  const corp = await peer('a'), runner = await peer('b')
  const format = 'history:standard-terminal_directive_cards:napd_mwl_1_2'
  const room = await corp.send('room', { format, side: 'corp' })
  await runner.send('join', { room, side: 'runner' })
  const deck = library['original-criminal']
  await assert.rejects(runner.send('deck', { room, deck }))
  await runner.send('deck', { room, deck: { ...deck, format } })
  await corp.send('deck', { room, deck: { ...library['original-jinteki'], format } })
  assert.equal((await runner.send('inspect', { room })).deck.format, format)
  const corpIdentity = { jinteki_personal_evolution: '31050' }
  const runnerIdentity = { gabriel_santiago_consummate_professional: '20019' }
  const identities = { ...corpIdentity, ...runnerIdentity }
  await corp.send('ready', { room, ready: true, printings: { ...identities, hedge_fund: '30075' } })
  assert.deepEqual((await runner.send('inspect', { room })).identityPrintings, corpIdentity)
  await runner.send('ready', { room, ready: true, printings: runnerIdentity })
  const info = await runner.send('inspect', { room })
  assert.equal(info.format, format)
  assert.ok(info.match)
  assert.deepEqual(info.identityPrintings, identities)
  assert.equal(info.readyPrintings, undefined)
  const { watch, stamp, move } = session(info.match)
  const opening = await watch(runner)
  const { brief, printings } = opening
  assert.deepEqual(brief.identityPrintings, identities)
  assert.deepEqual(printings, identities)
  assert.deepEqual(brief.deckFormats, { corp: format, runner: format })
  // Public identities survive rejoining and both archive formats. An
  // unrevealed Corp operation must never enter the Runner's headers.
  const log = async () => runner.send('log', { ...stamp(await watch(runner)), details: true })
  assert.deepEqual((await log()).printings, identities)
  await move(corp, 'concede')
  assert.deepEqual((await log()).printings, identities)
  for (const formatVersion of [undefined, playbackVersion]) {
    const tape = await runner.send('replay', { match: info.match, perspective: 'runner', formatVersion })
    assert.deepEqual(tape.printings, identities)
    assert.deepEqual(tape.deckFormats, brief.deckFormats)
  }
})

test('A Reboot room rejects the FFG original and starts both seats with the pinned edition', async t => {
  const { peer } = await localServer(t)
  const corp = await peer('Builder'), runner = await peer('Player')
  t.after(() => { corp.ws.close(); runner.ws.close() })
  const deck = library['reboot-precon-5'], { format } = deck
  const room = await corp.send('room', { format, ruleChoice: { current: 'reboot' }, side: 'corp', private: true })
  await runner.send('join', { room, side: 'runner' })
  const original = { ...deck, identity: 'kate_mac_mccaffrey_digital_tinker' }
  await assert.rejects(runner.send('deck', { room, deck: original }))
  await runner.send('deck', { room, deck })
  await corp.send('deck', { room, deck: library['reboot-precon-22'] })
  for (const player of [corp, runner]) await player.send('ready', { room, ready: true })
  const { match } = await runner.send('inspect', { room })
  const { watch, move } = session(match)
  assert.deepEqual((await watch(runner)).brief.deckFormats, { corp: format, runner: format })
  for (const player of [corp, runner]) await move(player, 'keep')
  await move(corp, 'concede')
})
