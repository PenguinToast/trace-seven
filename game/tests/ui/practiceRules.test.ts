import test from 'node:test'
import assert from 'node:assert/strict'
import { cards, deckIssues, formatId } from '../../catalog.ts'
import { historyPools } from '../../formatHistory.ts'
import { canPair, editionDecks, historicalMatchups, library, rebootRatings, sparringSets } from '../../lists.ts'
import { chosenFormat, defaultChoice } from '../../ruleChoice.ts'
import { initialPracticePair, practicePair, practiceRules, practiceSeats, practiceSets } from '../../ui/practiceRules.ts'

const format = 'history:standard-terminal_directive_cards:napd_mwl_1_2'
const exact = { exact: format }
const runner = library['original-criminal'], corp = library['original-jinteki']

test('Skirmish keeps a legal opponent and uses the chosen edition without editing saved decks', () => {
  const all = { modern: library['spar-anarch'], runner, corp, teaching: library['starter-runner'] }
  const before = { side: 'runner' as const, key: 'modern', enemy: 'corp' }
  const pair = practicePair(all, before, exact)
  assert.deepEqual(pair, { ...before, key: 'runner' })
  const lists = editionDecks(all, pair.side, format)
  assert.ok(deckIssues(lists.modern).length)
  assert(!lists.teaching)
  const player = lists[pair.key], ai = editionDecks(all, 'corp', format)[pair.enemy]
  assert(canPair(player, ai))
  for (const d of [player, ai]) {
    assert.deepEqual(deckIssues(d), [])
    assert.equal(d.format, format)
  }
  assert.equal(runner.format, 'unlimited')
  assert.equal(corp.format, 'unlimited')
  assert.deepEqual(practiceSets(format), [])
  assert.deepEqual(practicePair(all, pair, { exact: 'starter' }), pair)
  assert.deepEqual(practicePair(all, before, null), before)
})

test('A workshop test preserves its own rules even without a legal same-format opponent', () => {
  const saved = { ...runner, format }
  const modern = library['spar-hb']
  assert.deepEqual(practiceRules(library, ''), defaultChoice)
  assert.equal(practiceRules(library, '', null), null)
  assert.deepEqual(practiceRules(library, '', exact), exact)
  assert.equal(practiceRules({ runner, corp }, ''), null)
  assert.deepEqual(practiceRules({ saved, corp }, 'saved', defaultChoice), exact)
  assert.equal(practiceRules({ saved, modern }, 'saved', defaultChoice), null)
  assert.equal(practiceRules({ ...library, boxed: { ...modern, format: 'core' } }, 'boxed', exact), null)
  assert.deepEqual(practiceRules(library, 'boosted-corp', exact), { exact: 'boosted' })
})

test('Skirmish skips archived decks when filling either seat but keeps an explicit or existing choice', () => {
  const all = { oldRunner: runner, oldCorp: corp, runner, corp }
  const archived = { oldRunner: { archived: true }, oldCorp: { archived: true } }
  assert.deepEqual(initialPracticePair(all, exact, '', archived), { side: 'runner', key: 'runner', enemy: 'corp' })
  assert.deepEqual(initialPracticePair(all, exact, 'oldCorp', archived), { side: 'corp', key: 'oldCorp', enemy: 'runner' })
  const current = { side: 'runner', key: 'oldRunner', enemy: 'oldCorp' } as const
  assert.deepEqual(practicePair(all, current, exact, archived), current)
  assert.equal(practiceRules({ runner, oldCorp: corp }, 'runner', undefined, archived), null)
})

test('historical Standard offers a matched pair across rotations, MWLs, bans and No list', () => {
  let pair = initialPracticePair(library, defaultChoice)
  for (const pool of historyPools) {
    if (pool.family !== 'standard' || pool.date < '2017-10-01' || pool.date > '2020-12-18') continue
    for (const list of ['', ...pool.lists]) {
      const format = formatId(pool, list)
      pair = practicePair(library, pair, { exact: format })
      assert(historicalMatchups.some(m => m.pools.includes(pool.id) &&
        m.runner === pair.key && m.corp === pair.enemy), format)
      for (const id of [pair.key, pair.enemy])
        assert.deepEqual(deckIssues({ ...library[id], format }), [], format)
    }
  }
})

test('Uprising switches tournament pairs at the ban list but keeps a legal saved deck', () => {
  const mwl = { exact: 'history:standard-uprising:standard_mwl_3_4_b' }
  const ban = { exact: 'history:standard-uprising:standard_ban_list_20_09' }
  const before = initialPracticePair(library, mwl)
  const after = practicePair(library, before, ban)
  assert.notEqual(before.key, after.key)
  assert.notEqual(before.enemy, after.enemy)
  assert.deepEqual(practicePair(library, after, mwl), before)
  const saved = { ...library[before.key] }
  assert.equal(practicePair({ ...library, saved }, { ...before, key: 'saved' }, ban).key, 'saved')
})

test('Startup switches both sparring seats by faction and submits its own legal lists', () => {
  const choice = { current: 'startup' } as const
  const format = chosenFormat(choice)
  assert.deepEqual(practiceSets(format), ['startup', 'faction'])
  assert.deepEqual(practiceSets(chosenFormat(defaultChoice)), ['faction', 'advanced'])
  assert.deepEqual(initialPracticePair(library, choice), { side: 'runner', key: 'startup-anarch', enemy: 'startup-hb' })
  const factions = (decks: typeof library) => Object.values(decks).map(d => cards[d.identity].faction).sort()
  assert.deepEqual(factions(sparringSets.startup), factions(sparringSets.faction))
  for (const [key, deck] of Object.entries(sparringSets.advanced)) {
    const enemy = deck.side === 'corp' ? 'adv-criminal' : 'adv-nbn'
    const pair = practicePair(library, { side: deck.side, key, enemy }, choice)
    const { request } = practiceSeats(library, pair, format)
    assert.equal(request.enemy, pair.enemy)
    for (const [before, after] of [[key, pair.key], [enemy, pair.enemy]]) {
      const selected = library[after]
      assert(sparringSets.startup[after])
      assert.equal(cards[selected.identity].faction, cards[library[before].identity].faction)
      assert.equal(selected.format, format)
      assert.deepEqual(deckIssues(selected), [], after)
      assert(!('opening' in selected || 'counter' in selected || 'watch' in selected))
    }
  }
})

test('Startup keeps saved decks and explicit faction choices when pinning, and checks archived pools', () => {
  const choice = { current: 'startup' } as const
  const format = chosenFormat(choice)
  const before = { side: 'corp', key: 'spar-nbn', enemy: 'spar-shaper' } as const
  const pair = practicePair(library, before, choice)
  assert.deepEqual(pair, { ...before, key: 'startup-nbn', enemy: 'startup-shaper' })
  assert.deepEqual(practicePair(library, pair, defaultChoice), before)
  assert.deepEqual(practicePair(library, before, { exact: format }, undefined, format), before)
  const earlier = { exact: 'history:startup-vantage_point:startup_balance_update_26_03' }
  const pinned = practicePair(library, pair, earlier, undefined, format)
  for (const field of ['key', 'enemy'] as const) {
    const deck = { ...library[pair[field]], format: earlier.exact }
    if (!deckIssues(deck).length) assert.equal(pinned[field], pair[field])
  }
  const all = { ...library, saved: { ...library[before.key] } }
  assert.deepEqual(practicePair(all, { ...before, key: 'saved' }, choice), { ...pair, key: 'saved' })
  assert.deepEqual(initialPracticePair(library, choice, pair.key), { ...pair, enemy: 'startup-anarch' })
  const old = 'history:startup-elevation:startup_balance_update_25_11'
  assert(!practiceSets(old).includes('startup'))
  const other = practicePair(library, pair, { exact: old })
  for (const key of [other.key, other.enemy]) assert.deepEqual(deckIssues({ ...library[key], format: old }), [])
})

test('Eternal sparring covers each main faction under every archived Eternal list', () => {
  const factions = (decks: typeof library) => Object.values(decks).map(d => cards[d.identity].faction).sort()
  assert.deepEqual(factions(sparringSets.eternal), factions(sparringSets.faction))
  for (const pool of historyPools.filter(p => p.family === 'eternal')) {
    for (const list of ['', ...pool.lists]) {
      const format = formatId(pool, list)
      assert.deepEqual(practiceSets(format), ['eternal'], format)
    }
  }
})

test('Eternal replaces modern sparring by faction without replacing saved decks', () => {
  const choice = { current: 'eternal' } as const
  const before = { side: 'corp', key: 'adv-nbn', enemy: 'adv-shaper' } as const
  const after = practicePair(library, before, choice)
  assert(sparringSets.eternal[after.key] && sparringSets.eternal[after.enemy])
  const { lists, bots } = practiceSeats(library, after, chosenFormat(choice))
  assert(!lists[before.key] && !bots['spar-shaper'])
  assert.deepEqual(practicePair(library, after, defaultChoice),
    { side: 'corp', key: 'spar-nbn', enemy: 'spar-shaper' })
  const all = { ...library, saved: { ...library['spar-nbn'] } }
  const mixed = practicePair(all, { ...before, key: 'saved' }, choice)
  assert.deepEqual(mixed, { ...after, key: 'saved' })
  assert(practiceSeats(all, mixed, chosenFormat(choice)).lists.saved)
})

test('Reboot Skirmish offers all 25 community decks as either seat and submits the published lists', () => {
  const choice = { current: 'reboot' } as const
  const format = chosenFormat(choice)
  const pair = initialPracticePair(library, choice)
  assert.equal(rebootRatings[pair.key], 1)
  assert.equal(rebootRatings[pair.enemy], 1)
  assert.deepEqual(practiceSets(format), [])
  const { lists, bots } = practiceSeats(library, pair, format)
  assert.equal(Object.keys(lists).length, 12)
  assert.equal(Object.keys(bots).length, 13)
  assert.deepEqual(new Set([...Object.keys(lists), ...Object.keys(bots)]), new Set(Object.keys(rebootRatings)))
  for (const set of Object.values(sparringSets)) {
    for (const id of Object.keys(set)) assert(!lists[id] && !bots[id])
  }
  for (const id of Object.keys(rebootRatings)) {
    const deck = library[id]
    assert.equal(deck.format, format)
    assert.deepEqual(deckIssues(deck), [], id)
    assert(!('complexity' in deck))
    const seats = practiceSeats(library, initialPracticePair(library, choice, id), format)
    assert.equal(seats.request.deck, deck)
    assert(rebootRatings[seats.against])
    assert.equal(practiceSeats(library, seats.swapped, format).request.enemy, id)
  }
})

test('Reboot preserves factions when switching presets and keeps a legal saved or custom selection', () => {
  const choice = { current: 'reboot' } as const
  const before = { side: 'corp', key: 'spar-nbn', enemy: 'spar-shaper' } as const
  const pair = practicePair(library, before, choice)
  assert(rebootRatings[pair.key] && rebootRatings[pair.enemy])
  assert.deepEqual(practicePair(library, pair, defaultChoice), before)
  const saved = { ...library[pair.key], name: 'My Reboot deck' }
  const all = { ...library, saved }
  const mixed = practicePair(all, { ...before, key: 'saved' }, choice)
  assert.deepEqual(mixed, { ...pair, key: 'saved' })
  assert.equal(practiceSeats(all, mixed, chosenFormat(choice)).deck, saved)
  assert.equal(initialPracticePair(all, choice, 'saved').key, 'saved')
})
