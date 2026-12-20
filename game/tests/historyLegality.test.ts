import test from 'node:test'
import assert from 'node:assert/strict'
import {
  cardLegality, cards, copyLimit, decks, deckStats, formatId, formatSpec, knownFormat, validate, type Deck,
} from '../catalog.ts'
import { historyPool, inHistoryPool } from '../formatHistory.ts'
import { Match } from '../engine.ts'
import { cardPool, publicPrints } from '../engine/cardPool.ts'
import { reopen } from './engine/restore.ts'
import { step } from './rulings/corpRulingsHelpers.ts'

function edition(pool: string, list = '') {
  const id = formatId(historyPool(pool)!, list)
  assert(knownFormat(id), id)
  return id
}
function draft(format: string, identity: string, counts: Deck['cards']): Deck {
  return { name: 'History', side: cards[identity].side, format, identity, cards: counts }
}

test('Existing format IDs keep their exact published pools and lists', () => {
  for (const [id, pool, list] of [
    ['standard', 'standard-vantage_point', 'standard_balance_update_26_08'],
    ['startup', 'startup-vantage_point', 'startup_balance_update_26_09'],
    ['open', 'standard-vantage_point', ''],
    ['unlimited', 'eternal-vantage_point', ''],
  ]) {
    assert.equal(edition(pool, list), id)
    const spec = formatSpec(id)!
    assert.equal(spec.pool.id, pool)
    assert.equal(spec.list?.id ?? '', list)
    for (const card of Object.values(cards))
      assert.equal(cardLegality(card, id) === 'legal',
        inHistoryPool(pool, card.id) && !spec.list?.banned.includes(card.id), id + ' ' + card.id)
  }
  for (const id of ['core', 'system_gateway', 'starter', 'boosted']) {
    assert(knownFormat(id))
    assert.equal(formatSpec(id), undefined)
  }
})

test('MWL 1.1 lowers the limit per copy with a floor of one. MWL 1.2 charges even free imports', () => {
  const early = edition('standard-station_one', 'napd_mwl_1_1')
  const kate = 'kate_mac_mccaffrey_digital_tinker', professor = 'the_professor_keeper_of_knowledge'
  const stats = deckStats(draft(early, kate, { clone_chip: 3 }))
  assert.equal(stats.influence, 0)
  assert.equal(stats.limit, cards[kate].limit! - 3)
  assert.equal(deckStats(draft(early, professor, { clone_chip: 3 })).limit, 1)
  const universal = edition('standard-crimson_dust', 'napd_mwl_1_2')
  const deck = draft(universal, professor, { clone_chip: 2, faust: 2 })
  assert.equal(deckStats(deck).universal, 8)
  assert.equal(deckStats(deck).influence, 8 + cards.faust.influence!)
  assert(validate(deck).some(reason => reason.includes('influence')))
})

test('A restricted identity takes the single title slot. Later subtype bans apply only in their list', () => {
  const id = edition('standard-reign_and_reverie', 'napd_mwl_2_2')
  const deck = draft(id, 'jinteki_potential_unleashed', { global_food_initiative: 3 })
  assert.deepEqual(deckStats(deck).restricted, [deck.identity, 'global_food_initiative'])
  assert(validate(deck).some(reason => reason.includes('restricted title')))
  const pool = 'standard-rebellion_without_rehearsal'
  assert.equal(cardLegality(cards.corporate_grant, edition(pool, 'standard_ban_list_24_12')), 'banned')
  assert.equal(cardLegality(cards.corporate_grant, edition(pool)), 'legal')
})

test('Eternal charges once per title including the identity and applies the edition copy limit', () => {
  const old = edition('eternal-rebellion_without_rehearsal', 'eternal_points_list_23_11')
  const current = edition('eternal-vantage_point', 'eternal_points_list_26_03')
  const deck = draft(current, 'kabonesa_wu_netspace_thrillseeker', { rumor_mill: 3 })
  assert.equal(deckStats(deck).listPoints, 8)
  assert(validate(deck).some(reason => reason.includes('7 list points')))
  const corp = cards[decks.built.identity]
  assert.equal(copyLimit(corp, cards.astroscript_pilot_program, old), 1)
  assert.equal(copyLimit(corp, cards.astroscript_pilot_program, current), 3)
})

test('Agreed editions scope public choices after restore. Mixed matches reveal no private card pool', () => {
  const format = edition('standard-rebellion_without_rehearsal', 'standard_ban_list_24_12')
  const runner = { ...decks.docklands, format }
  const game = new Match('history', { ...decks.built, format }, runner)
  const restored = reopen(game)
  assert.equal(restored.publicFormat, format)
  const pool = cardPool(restored)
  assert(pool.has('hedge_fund'))
  assert(!pool.has('corporate_grant'))
  assert(!pool.defense('corporate_grant', decks.built.identity, format))
  assert.deepEqual(publicPrints(restored), publicPrints(game))
  const mixed = new Match('history', decks.built, runner)
  assert.equal(mixed.publicFormat, 'unlimited')
  assert.deepEqual(publicPrints(mixed), publicPrints({ cardPoolVersion: game.cardPoolVersion, publicFormat: 'unlimited' }))
})

test('Adam starts with the original three directives before the fourth was released', () => {
  const format = edition('standard-data_and_destiny')
  const game = new Match('history', { ...decks.built, format }, { ...decks.docklands, format, identity: 'adam_compulsive_hacker' })
  assert(!cardPool(game).has('find_the_truth'))
  step(game, 'keep')
  step(game, 'keep')
  assert.deepEqual(game.rig.map(p => p.id).sort(), ['always_be_running', 'neutralize_all_threats', 'safety_first'])
})
