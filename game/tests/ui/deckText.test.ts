import test from 'node:test'
import assert from 'node:assert/strict'
import { AmbiguousCard, parseList, exportList } from '../../ui/deckText.ts'
import { library, skirmishOpponents } from '../../lists.ts'
import { cards, validate } from '../../catalog.ts'
import { cardLanguage } from '../../ui/i18n/cards.ts'
import { language } from '../../ui/i18n/translator.ts'
import { importProblem } from '../../ui/workshop/messages.ts'
import german from '../../data/languages/de.json' with { type: 'json' }

test('Localized decklists merge English and translated copies, reject ambiguous aliases and export canonical titles', () => {
  const identity = cards.rene_loup_arcemont_party_animal
  const french = cardLanguage('fr').card
  const lines = ['Essai', french(identity).title, '1x Pari truque (System Gateway)', '2x Sure Gamble']
  const list = parseList(lines.join('\n'), 'standard', '', french)
  assert.equal(list.identity, identity.id)
  assert.equal(list.name, 'Essai')
  assert.deepEqual(list.cards, { sure_gamble: 3 })
  assert.equal(exportList(list), identity.title + '\n\n3x Sure Gamble')
  assert.throws(() => parseList(identity.title + '\n1x Pari Truqué', 'standard'), /Unknown card/)
  const italian = cardLanguage('it').card
  const reprints = [identity.title, '1x Scommessa Sicura', '1x Azzardo sicuro', '1x Sure Gamble']
  assert.deepEqual(parseList(reprints.join('\n'), 'open', '', italian).cards, { sure_gamble: 3 })
  const ambiguous = cardLanguage('fr', undefined, {
    fields: {}, extra: {}, sheet: { [cards.conduit.code]: 'Écho perdu', [cards.cleaver.code]: 'Écho perdu' },
  }).card
  assert.throws(() => parseList(identity.title + '\n1x Echo perdu', 'standard', '', ambiguous), AmbiguousCard)
})

test('A qualified title or matching printing code resolves a shared name and exports the canonical design', () => {
  const de = language('de', german)
  const deck = (line: string) => parseList('Haas-Bioroid: Precision Design\n' + line, 'standard', '', de.card)
  assert.throws(() => deck('1x Gesamtbild'), (e: unknown) => {
    assert.ok(e instanceof AmbiguousCard)
    const message = importProblem(e, de)
    assert.match(message, /Druckcode/)
    assert.match(message, /Gesamtbild \(Bigger Picture\) \(35065\) — Operation · Elevation/)
    assert.match(message, /Gesamtbild \(Complete Image\) \(26045\) — Operation · Downfall/)
    return true
  })
  assert.deepEqual(deck('1x Gesamtbild (35065)\n2x Gesamtbild (26045)').cards, { bigger_picture: 1, complete_image: 2 })
  const pair = deck('1x Gesamtbild (Bigger Picture)\n2x Gesamtbild (Complete Image) (26045)')
  assert.deepEqual(pair.cards, { bigger_picture: 1, complete_image: 2 })
  assert.match(exportList(pair), /1x Bigger Picture\n2x Complete Image$/)
  assert.throws(() => deck('1x Gesamtbild (Bigger Picture) (26045)'), /Unknown card/)
  assert.throws(() => deck('1x Gesamtbild (30075)'), AmbiguousCard)
  assert.throws(() => deck('1x Hedge Fund (35065)'), /Unknown card/)
})

test('When a translation matches an English title, a printing code can select it without changing canonical imports', () => {
  const fr = language('fr', { 'local/06078/title': 'Reprise' })
  const start = cards.rene_loup_arcemont_party_animal.title + '\n1x Reprise'
  const pair = parseList(start + '\n2x Reprise (06078)', 'unlimited', '', fr.card)
  assert.deepEqual(pair.cards, { reprise: 1, trade_in: 2 })
  assert.deepEqual(parseList(exportList(pair), 'unlimited', '', fr.card).cards, pair.cards)
  assert.throws(() => parseList(start + ' (06078)', 'unlimited'), /Unknown card/)
  assert.throws(() => parseList(start + ' (Trade-In)', 'unlimited'), /Unknown card/)
  assert.deepEqual(parseList(start + '\n1x Sage (The Source)', 'unlimited').cards, { reprise: 1, sage: 1 })
})

test('NetrunnerDB clipboard text preserves the name, grouped rows and collector numbers', () => {
  const list = parseList([
    '2026 Finals', '', 'René "Loup" Arcemont: Party Animal', '',
    'Event (3)', '3x Sure Gamble',
    'Hardware (2)', '2x Masterwork (v37)( 15) 2 sets needed ●● ●○',
    'Resource (1)', '1× Paule’s Cafe★●',
    '5 influence spent (max 15, available 10)', '6 cards (min 45)',
    'Cards up to System Gateway', '', 'Decklist published on https://netrunnerdb.com.',
  ].join('\n'), 'open')
  assert.deepEqual(list, {
    name: '2026 Finals', identity: 'rene_loup_arcemont_party_animal', side: 'runner', format: 'open',
    cards: { sure_gamble: 3, masterwork_v37: 2, paules_cafe: 1 },
  })
})

test('Downloaded text lists keep parenthesized card titles distinct from pack labels', () => {
  const runner = parseList([
    'goodstuff-muslihat-worlds-2026-winner-', 'MuslihaT: Multifarious Marketeer (Elevation)', '',
    'Hardware (3)', '1x Maglectric Rapid (748 Mod) (Elevation)', '2x AirbladeX (JSRF Ed.) (Rebellion Without Rehearsal) ••',
  ].join('\r\n'), 'standard')
  assert.equal(runner.name, 'goodstuff-muslihat-worlds-2026-winner-')
  assert.deepEqual(runner.cards, { maglectric_rapid_748_mod: 1, airbladex_jsrf_ed: 2 })
  const corp = parseList([
    'Haas-Bioroid: Precision Design (System Gateway)', 'Operation (1)', '1x realloc() (Vantage Point) •',
    '18 agenda points (between 18 and 19)',
  ].join('\n'), 'standard')
  assert.equal(corp.side, 'corp')
  assert.deepEqual(corp.cards, { realloc: 1 })
})

test('Markdown, BBCode and Jinteki.net exports import the same deck', () => {
  const lists = [
    [
      '## Night Shift', '', '[MuslihaT: Multifarious Marketeer](https://netrunnerdb.com/en/card/35013) _(Elevation)_',
      '###Resource (2)', '* 2x [Pauleʼs Café](https://netrunnerdb.com/en/card/26092) _(Uprising)_ ●●',
      'Decklist [published on NetrunnerDB](https://netrunnerdb.com/en/decklist/123/example).',
    ],
    [
      '[b]Night Shift[/b]', '', '[url=https://netrunnerdb.com/en/card/35013]MuslihaT: Multifarious Marketeer[/url] (Elevation)',
      '[b]Resource (2)[/b]', '2x [url=https://netrunnerdb.com/en/card/26092]Pauleʼs Café[/url] [i](Uprising)[/i] [color=#32CD32]●●[/color]',
      'Deck built on [url=https://netrunnerdb.com]NetrunnerDB[/url].',
    ],
    [
      ';; identity-code: 35013', ';; title: Night Shift', ';; notes: https://netrunnerdb.com/en/decklist/123', '',
      "2 Paule's Cafe",
    ],
  ]
  for (const lines of lists) {
    const deck = parseList(lines.join('\n'), 'standard')
    assert.deepEqual(deck, {
      name: 'Night Shift', identity: 'muslihat_multifarious_marketeer', side: 'runner', format: 'standard',
      cards: { paules_cafe: 2 },
    })
    assert.equal(exportList(deck), 'MuslihaT: Multifarious Marketeer\n\n2x Pauleʼs Café')
  }
})

test('Unsupported or malformed entries never silently disappear from a draft', () => {
  const runner = cards[library['spar-anarch'].identity].title
  for (const row of [
    '3x Unavailable (System Gateway)', '1x Sure Gamble extra words', '2xSure Gamble', 'Sure Gamble', '1.5 Sure Gamble',
    '* 1x [Unknown](https://netrunnerdb.com/en/card/99999) _(Unknown pack)_', 'Unknown title',
    'Haas-Bioroid: Precision Design',
  ]) {
    assert.throws(() => parseList(runner + '\n3 Sure Gamble\n' + row, 'standard'), /Unknown|quantity|identity/)
  }
  assert.throws(() => parseList('1x Unavailable\n' + runner, 'standard'), /Unavailable/)
  assert.throws(() => parseList('100x Sure Gamble\n\n' + runner, 'standard'), /quantity/)
  assert.deepEqual(parseList('3 Sure Gamble\n\n' + runner, 'standard').cards, { sure_gamble: 3 })
  assert.throws(() => parseList('2x ' + runner, 'standard'), /identity/)
  assert.throws(() => parseList(';; identity-code: 30030\n2 Sure Gamble', 'standard'), /identity/)
})

test('Published, campaign and skirmish lists round-trip through deck export with legal quantities and formats', () => {
  for (const deck of Object.values(library)) {
    const copy = parseList(exportList(deck), deck.format)
    assert.deepEqual(copy.cards, deck.cards)
    assert.equal(copy.identity, deck.identity)
    assert.deepEqual(validate(copy), [])
  }
  assert.throws(() => parseList(exportList(library.built) + '\n1 Unknown card', 'standard'))
})

test('Skirmish offers legal tournament and saved opponents across constructed formats, keeping teaching pairs separate', () => {
  const custom = {
    ...library.blackout,
    name: 'Two trails',
    cards: { ...library.blackout.cards, public_trail: 2 },
  }
  const all = { ...library, custom, invalid: { ...custom, cards: {} } }
  const options = skirmishOpponents(all, library.docklands)
  assert.equal(options.custom, custom)
  assert.equal(options.nrdb92415, library.nrdb92415)
  assert.equal(options.invalid, undefined)
  assert.equal(options['starter-corp'], undefined)
  assert.equal(options.snowmelt, undefined)
  assert.deepEqual(Object.keys(skirmishOpponents(all, library['boosted-runner'])), ['boosted-corp'])
})

test('Import keeps repairable quantities but rejects counts that cannot be saved', () => {
  const runner = cards[library['spar-anarch'].identity].title
  const load = (lines: string) => parseList(runner + '\n' + lines, 'standard')
  const draft = load('3 Sure Gamble\n1 Sure Gamble')
  assert.equal(draft.cards.sure_gamble, 4)
  assert(validate(draft).some(error => error.includes('Sure Gamble')))
  assert.throws(() => load('99 Sure Gamble\n1 Sure Gamble'), /quantity/)
  assert.throws(() => load('0 Sure Gamble'), /quantity/)
})
