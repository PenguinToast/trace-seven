import assert from 'node:assert/strict'
import test from 'node:test'
import { cards, cardLegality, copyLimit, deckStats, factionLocked, formatSpec, rebootIds, validate } from '../catalog.ts'
import { baseDesign } from '../reboot.ts'
import { chosenFormat, latest, validChoice } from '../ruleChoice.ts'
import { library } from '../lists.ts'
import { canShareOnReteki, exportList, parseList } from '../ui/deckText.ts'
import { exportOctgn } from '../ui/deckExchange.ts'
import pools from '../data/rebootPools.json' with { type: 'json' }
import { parseNetrunnerDBDeck, resolvePrinting } from '../ui/deckPrintings.ts'
import { initialPracticePair } from '../ui/practiceRules.ts'

const choice = { current: 'reboot' } as const
const format = chosenFormat(choice)

test('Reboot offers both seats and swaps designs in its own pool only', () => {
  for (const context of ['deck', 'room', 'skirmish'] as const) {
    assert(validChoice(choice, context))
    assert(validChoice({ exact: format }, context))
  }
  const pair = initialPracticePair(library, choice)
  for (const id of [pair.key, pair.enemy]) {
    assert.equal(library[id].format, format)
    assert.deepEqual(validate(library[id]), [])
  }
  const legal = Object.values(cards).filter(c => cardLegality(c, format) === 'legal')
  assert.equal(legal.length, formatSpec(format)!.pool.count)
  for (const id of ['sure_gamble', 'reboot_account_siphon', 'reboot_lab_rat'])
    assert.equal(cardLegality(cards[id], format), 'legal', id)
  for (const id of ['reboot_consolidation', 'reboot_blaze', 'spin_doctor'])
    assert.equal(cardLegality(cards[id], format), 'outside', id)
  for (const id of rebootIds) {
    for (const other of ['standard', 'startup', 'unlimited', latest('eternal')])
      assert.equal(cardLegality(cards[id], other), 'outside', id)
    if (baseDesign(id) !== id) {
      assert.equal(cardLegality(cards[baseDesign(id)], format), 'outside', id)
      assert.equal(cardLegality(cards[id], format), 'legal', id)
    }
  }
})

test('Reboot identity restrictions stack with printed limits and preserve the original deckbuilding abilities', () => {
  const gandiva = cards.reboot_gandiva_therapeutics_tailored_security
  assert.equal(copyLimit(gandiva, cards.nisei_mk_ii, format), 2)
  assert.equal(copyLimit(gandiva, cards.philotic_entanglement, format), 1)
  assert.equal(copyLimit(gandiva, cards.hedge_fund, format), 3)
  assert.equal(copyLimit(cards.reboot_sizzler_igniting_the_discourse, cards.project_beale, format), 3)
  assert.equal(factionLocked(cards.reboot_custom_biotics_engineered_for_success, cards.snare), true)
  const identity = 'reboot_the_professor_keeper_of_knowledge'
  const deck = { ...library['reboot-precon-5'], identity, cards: { corroder: 2, mimic: 1 } }
  assert.equal(deckStats(deck).influence, cards.corroder.influence)
  assert.equal(copyLimit(cards[identity], cards.reboot_fisk_investment_seminar, format), 1)
  assert.equal(copyLimit(cards[identity], cards.fisk_investment_seminar), 3)
})

test('Bare titles follow the selected edition while explicit codes and marked lists pin the exact card', () => {
  const list = 'Noise: Hacker Extraordinaire\n2x Account Siphon'
  const original = parseList(list, 'unlimited')
  assert.deepEqual(original.cards, { account_siphon: 2 })
  const patch = parseList(list, format)
  assert.equal(patch.identity, 'reboot_noise_hacker_extraordinaire')
  assert.deepEqual(patch.cards, { reboot_account_siphon: 2 })
  assert(canShareOnReteki(patch))
  assert.equal(exportList(patch), list.replace('\n', '\n\n') + '\n\n(Format: Reboot)')
  assert.match(exportOctgn(patch), /71018">Account Siphon<\/card>/)
  assert.deepEqual(parseList(list.replaceAll(/$/gm, ' (Reboot)'), 'unlimited').cards, patch.cards)
  assert.deepEqual(parseList(exportList(patch), 'unlimited').cards, patch.cards)
  const mixed = parseList(list + '\n1x Account Siphon (01018)', format)
  assert.deepEqual(mixed.cards, { ...patch.cards, account_siphon: 1 })
  assert(!canShareOnReteki(mixed))
  assert.deepEqual(parseList(list + '\n1x Account Siphon (FFG)', format).cards, mixed.cards)
  assert.deepEqual(parseList(exportList(mixed), format).cards, mixed.cards)
  assert(validate(mixed).some(issue => issue.includes('Account Siphon is ineligible')))
  assert.throws(() => parseList(list + ' (Reboot) (01018)', format), /Unknown card/)
  const coded = parseNetrunnerDBDeck({ cards: { '01001': 1, '01018': 2, '71018': 1 } }, format)
  assert.equal(coded.identity, original.identity)
  assert.deepEqual(coded.cards, { account_siphon: 2, reboot_account_siphon: 1 })
  assert.equal(resolvePrinting('50007'), cards.high_stakes_job)
  assert.equal(resolvePrinting(cards.reboot_consolidation.code), undefined)
})

test('RetekiDB pack headings can also be card titles, and published links pin the edition', () => {
  const deck = parseList([
    '## Test', '', '[Noise: Hacker Extraordinaire](https://netrunnerdb.com/en/card/01001) _(Core Set)_',
    '###The Source (1)', '* 1x [Incubator](https://netrunnerdb.com/en/card/06113) _(The Source)_',
    'Decklist [published on NetrunnerDB](https://nrdb.reteki.fun/en/decklist/53/example).',
  ].join('\n'), 'unlimited')
  assert.equal(deck.identity, 'reboot_noise_hacker_extraordinaire')
  assert.equal(deck.name, 'Test')
  assert.deepEqual(deck.cards, { [pools.codes['06113']]: 1 })
})

test('Every playable RetekiDB design round-trips by bare English title and in an edition-marked export', () => {
  const spellings: Record<string, string> = {
    '01036': "The Maker's Eye", '01047': "Aesop's Pawnshop", '03028': 'Rielle "Kit" Peddler: Transhuman',
    '05029': 'Ken "Express" Tenma: Disappeared Clone', '08091': "An Offer You Can't Refuse", '51007': 'O2 Shortage',
  }
  for (const [code, id] of Object.entries(pools.codes)) {
    const card = cards[id]
    const title = spellings[code] ?? cards[baseDesign(id)].title
    const rows = card.type === 'identity' ? title : 'Noise: Hacker Extraordinaire\n2x ' + title
    const deck = parseList(rows, format)
    if (card.type === 'identity') assert.equal(deck.identity, id)
    else assert.deepEqual(deck.cards, { [id]: 2 })
    assert(canShareOnReteki(deck))
    const text = exportList(deck)
    assert(text.split('\n').includes(card.type === 'identity' ? title : '2x ' + title))
    const copy = parseList(text, 'unlimited')
    assert.equal(copy.identity, deck.identity)
    assert.deepEqual(copy.cards, deck.cards)
  }
})

test('A collaboration belongs to both printed factions, including for faction exclusions', () => {
  const pulse = cards.reboot_psychomagnetic_pulse
  assert(!factionLocked(cards.reboot_haas_bioroid_engineering_the_future, pulse))
  assert(!factionLocked(cards.reboot_gandiva_therapeutics_tailored_security, pulse))
  assert(factionLocked(cards.reboot_sizzler_igniting_the_discourse, pulse))
  assert(factionLocked(cards.reboot_custom_biotics_engineered_for_success, pulse))
})
