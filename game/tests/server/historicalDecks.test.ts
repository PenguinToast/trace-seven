import { library } from '../../lists.ts'
import { localServer, session } from './testServer.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import { decks, knownFormat } from '../../catalog.ts'
import { serializeProfile } from '../../server/accounts/profile.ts'
import { cleanDeck } from '../../server/validation.ts'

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
  for (const p of [corp, runner]) await p.send('ready', { room, ready: true })
  const info = await runner.send('inspect', { room })
  assert.equal(info.format, format)
  assert.ok(info.match)
  await session(info.match).watch(runner)
})
