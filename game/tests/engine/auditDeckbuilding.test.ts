import assert from 'node:assert/strict'
import test from 'node:test'
import { cards, deckStats, printedInfluence, validate, type Deck } from '../../catalog.ts'
import { add, exercise, fixture, identity, live, pass } from '../rulings/corpRulingsHelpers.ts'

const ampere = 'ampere_cybernetics_for_anyone'
const nova = 'nova_initiumia_catalyst_impetus'
const custom = 'custom_biotics_engineered_for_success'
const professor = 'the_professor_keeper_of_knowledge'

// Complete legal lists around the cards under test. Use different titles so
// even a singleton list works, and spend no influence on the remaining slots.
function complete(id: string, choices: Deck['cards'], size = cards[id].minSize!): Deck {
  const home = cards[id]
  const deck: Deck = { format: 'unlimited', name: 'Constructed', side: home.side, identity: id, cards: { ...choices } }
  const pool = Object.values(cards).filter(
    c =>
      c.formats.includes('unlimited') &&
      c.side === home.side &&
      c.type !== 'identity' &&
      !deck.cards[c.id] &&
      (c.influence === 0 || (c.faction === home.faction && !c.faction.startsWith('neutral_'))),
  )
  if (home.side === 'corp') {
    let points = deckStats(deck).points
    for (const c of pool) {
      if (points >= 2 + 2 * Math.floor(size / 5)) break
      if (c.points !== 2) continue
      deck.cards[c.id] = 1
      points += 2
    }
  }
  let remaining = size - deckStats(deck).size
  for (const c of pool) {
    if (remaining <= 0) break
    if (c.type === 'agenda') continue
    deck.cards[c.id] = 1
    remaining--
  }
  assert.equal(remaining, 0)
  assert.deepEqual(validate(deck), [])
  return deck
}

function quantityError(deck: Deck, id: string, n: number) {
  return validate(deck).includes(cards[id].title + ' requires a whole quantity of 1 to ' + n + ', or remove it.')
}

const singles = [
  'above_the_law',
  'longevity_serum',
  'luminal_transubstantiation',
  'tomorrows_headline',
  '15_minutes',
  'director_haas_pet_project',
  'dj_fenris',
  'eden_fragment',
  'eden_shard',
  'government_takeover',
  'hades_fragment',
  'hades_shard',
  'hired_help',
  'lady_liberty',
  'philotic_entanglement',
  'rebirth',
  'the_black_file',
  'utopia_fragment',
  'utopia_shard',
  'watch_the_world_burn',
]
const sixes = [
  'matryoshka',
  'exclusive_party',
  'fear_the_masses',
  'netchip',
  'out_of_the_ashes',
  'ramujan_reliant_550_bmi',
  'spy_camera',
]
for (const id of [...singles, ...sixes])
  test(id + ' permits exactly its printed number of copies in a constructed deck', () => {
    const card = cards[id],
      max = singles.includes(id) ? 1 : 6
    const faction = card.faction.startsWith('neutral_')
      ? card.side === 'runner'
        ? 'shaper'
        : 'haas_bioroid'
      : card.faction
    const home = Object.values(cards).find(
      c => c.type === 'identity' && c.faction === faction && c.minSize === 45 && c.limit === 15,
    )!
    const list = complete(home.id, { [id]: max })
    list.cards[id]++
    assert.ok(quantityError(list, id, max))
  })

test('Ampère admits two different agendas per faction and unlimited neutral titles, but still only one copy of each', () => {
  const list = complete(ampere, { project_atlas: 1, hostile_takeover: 1, project_vitruvius: 1, global_food_initiative: 1 })
  assert.equal(deckStats(list).influence, 1)
  list.cards.oaktown_renovation = 1
  assert.ok(validate(list).some(e => e.includes('two different Weyland')))
  delete list.cards.oaktown_renovation
  list.cards.project_atlas = 2
  assert.ok(quantityError(list, 'project_atlas', 1))
})

test('Nova can import freely, but a six-copy card and ordinary cards alike are singletons', () => {
  const list = complete(nova, { rebirth: 1, matryoshka: 1, corroder: 1 })
  assert.equal(deckStats(list).influence, cards.corroder.influence! + 1)
  for (const id of ['corroder', 'matryoshka']) {
    list.cards[id] = 2
    assert.ok(quantityError(list, id, 1))
  }
})

test('Custom Biotics forbids Jinteki even under budget and permits other imports up to 22 influence', () => {
  const list = complete(custom, { scorched_earth: 3, tollbooth: 3, data_raven: 2 })
  assert.equal(deckStats(list).limit, 22)
  assert.equal(deckStats(list).influence, 22)
  list.cards.marked_accounts = 1
  assert.deepEqual(validate(list), ['Cut 1 influence to stay within 22.'])
  delete list.cards.marked_accounts
  list.cards.data_raven--
  list.cards.snare = 1
  assert.equal(deckStats(list).influence, 22)
  assert.deepEqual(validate(list), ['Snare! is faction-only.'])
})

test('The Professor exempts one copy of each imported program but counts duplicates and every hardware copy', () => {
  const list = complete(professor, { corroder: 1, mimic: 1, datasucker: 2 })
  assert.equal(deckStats(list).influence, 1)
  list.cards.datasucker++
  assert.deepEqual(validate(list), ['Cut 1 influence to stay within 1.'])
  list.cards.datasucker = 1
  list.cards.cyberfeeder = 1
  assert.equal(deckStats(list).influence, cards.cyberfeeder.influence)
  list.cards.cyberfeeder++
  assert.deepEqual(validate(list), ['Cut 1 influence to stay within 1.'])
})

for (const [id, first, second] of [
  ['consulting_visit', 'ice_wall', 'scorched_earth'],
  ['executive_search_firm', 'ice_wall', 'scorched_earth'],
  ['heritage_committee', 'snare', 'chum'],
  ['raman_rai', 'snare', 'chum'],
  ['ibrahim_salem', 'tollbooth', 'data_raven'],
  ['salems_hospitality', 'tollbooth', 'data_raven'],
  ['jeeves_model_bioroids', 'eli_1_0', 'adonis_campaign'],
  ['product_recall', 'eli_1_0', 'adonis_campaign'],
])
  test(id + ' counts copies of matching non-Alliance cards only', () => {
    const pool = { [first]: 3, [second]: 2, [id]: 3, hedge_fund: 3 }
    assert.equal(printedInfluence(cards[id], pool), cards[id].influence)
    pool[second]++
    assert.equal(printedInfluence(cards[id], pool), 0)
  })

test('Mumba Temple and Museum of History use deck totals including each copy', () => {
  const ice = { wall_of_static: 3, ice_wall: 3, eli_1_0: 3, enigma: 3, tollbooth: 3 }
  assert.equal(printedInfluence(cards.mumba_temple, ice), 0)
  assert.equal(printedInfluence(cards.mumba_temple, { ...ice, chum: 1 }), 2)
  const list = complete(custom, { museum_of_history: 1 }, 49)
  assert.equal(deckStats(list).influence, 2)
  list.cards.museum_of_history++
  assert.equal(deckStats(list).influence, 0)
})

test('PAD Factory requires three PAD Campaigns and Mumbad Virtual Tour requires seven assets', () => {
  const pool = { pad_factory: 3, pad_campaign: 2, mumbad_virtual_tour: 3, adonis_campaign: 1 }
  for (const id of ['pad_factory', 'mumbad_virtual_tour']) {
    assert.equal(printedInfluence(cards[id], pool), 2)
    assert.equal(printedInfluence(cards[id], { ...pool, pad_campaign: 3 }), 0)
  }
})

test('Sunny Lebeau wins a tie against Veritas without spending credits, then accesses HQ', () => {
  const g = fixture()
  identity(g, 'sunny_lebeau_security_specialist')
  g.corp.hand = []
  const a = add(g, 'project_atlas')
  live(g, 'veritas', 'hq')
  g.runner.credits = 0
  exercise(g.makeRun('hq'), pass)
  assert.equal(g.runner.tags, 0)
  assert.equal(a.zone, 'scored')
})
