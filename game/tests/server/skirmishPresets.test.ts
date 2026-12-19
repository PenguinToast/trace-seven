import assert from 'node:assert/strict'
import test from 'node:test'
import { fixedList, formatId, formats, validate } from '../../catalog.ts'
import { historyPools } from '../../formatHistory.ts'
import { library } from '../../lists.ts'
import { rival } from '../../protocol.ts'
import { limits } from '../../server/limits.ts'
import { matchStore } from '../../server/matchStore.ts'
import { gameSchema } from '../../server/schema.ts'
import { startSolo } from '../../server/solo.ts'
import { initialPracticePair, practicePair, practiceRules, practiceSeats } from '../../ui/practiceRules.ts'
import { testDB } from './testServer.ts'

test('a new player can start Skirmish on either side under every selectable ruleset', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db), quota = limits(db)
  const editions = new Set<string>(Object.keys(formats).filter(fixedList))
  for (const pool of historyPools) {
    for (const list of ['', ...pool.lists]) editions.add(formatId(pool, list))
  }

  // No profile, saved decks or imports. Use the same selection, side swap
  // and submission as the Start match button, including each deck's own rules.
  const initial = initialPracticePair(library, practiceRules(library, ''))
  for (const format of [...editions, undefined]) {
    const pair = practicePair(library, initial, format ? { exact: format } : null)
    const first = practiceSeats(library, pair, format)
    const swapped = practiceSeats(library, first.swapped, format)
    assert.equal(swapped.request.side, rival(first.request.side))
    assert.equal(swapped.key, first.against)
    assert.equal(swapped.against, first.key)

    for (const { request, deck, bot } of [first, swapped]) {
      const { side } = request
      const label = (format ?? 'own') + '-' + side
      assert.ok(deck && bot, label)
      assert.deepEqual(validate(deck), [], label)
      assert.deepEqual(validate(bot), [], label)
      const guest = { owner: label, name: 'Guest', ready: true, account: false }
      const { value } = await store.write(() => startSolo(store, quota, guest, { ...request, level: 1 }))
      const match = await store.get('matches', value)
      assert.equal(match.head, 0)
      assert.equal(match.seats[side].owner, guest.owner)
      assert.equal(match.seats[side].deck?.format, format ?? deck.format)
      assert.equal(match.seats[rival(side)].deck?.format, format ?? bot.format)
    }
  }
})
