// From game/, set TRACE7_NATIVE_ENGINE to the built library and run
// ./with-bun bun --no-env-file --no-install rust/formats/parity.mjs
import assert from 'node:assert/strict'
import { banLists, cardLegality, cards, decks, formatId, formatSpec, validate } from '../../catalog.ts'
import { historyPools } from '../../formatHistory.ts'
import { library } from '../../lists.ts'
import { matchups, variedPasses } from '../../bench/neural/decks.ts'
import { nativeValidDeck } from '../../engine/native.ts'

assert.equal(typeof nativeValidDeck, 'function', 'Set TRACE7_NATIVE_ENGINE to the native engine library')
const formats = ['starter', 'boosted', 'system_gateway', 'core', 'startup', 'standard', 'open', 'unlimited']
const accepted = Object.fromEntries(formats.map(format => [format, 0]))
let rejected = 0, excluded = 0

// catalog.validate is the independent JS rules implementation. Pin the
// intended outcome on boundary cases so a broken probe cannot silently pass.
function compare(label, deck, expected) {
  const errors = validate(deck)
  const legal = errors.length === 0
  if (expected !== undefined) assert.equal(legal, expected, label + ' reference ' + errors.join(', '))
  assert.equal(nativeValidDeck(deck), legal, label + ' native ' + errors.join(', '))
  if (legal) {
    const key = deck.format.startsWith('history:') ? 'history-' + formatSpec(deck.format).pool.family : deck.format
    accepted[key] = (accepted[key] ?? 0) + 1
  } else rejected++
}

// The native boolean accepts exact registration shapes only.
function outside(label, deck) {
  assert.equal(nativeValidDeck(deck), false, label)
  excluded++
}

const withCards = (deck, changes) => ({ ...deck, cards: { ...deck.cards, ...changes } })
for (const [id, deck] of Object.entries(library)) {
  compare(id, deck, true)
  compare(id + ' reversed', { ...deck, cards: Object.fromEntries(Object.entries(deck.cards).reverse()) }, true)
  for (const format of formats) {
    if (format !== deck.format) compare(id + ' in ' + format, { ...deck, format })
  }
  const [print, count] = Object.entries(deck.cards)[0]
  compare(id + ' one fewer', withCards(deck, { [print]: count - 1 }))
  compare(id + ' one more', withCards(deck, { [print]: count + 1 }))
  compare(id + ' too many', withCards(deck, { [print]: cards[print].copies + 1 }), false)
}

// The shorter side can appear repeatedly within a pass. Check each actual
// registration once, keeping different variants of the same print.
const pools = {}
for (const pool of ['standard', 'swiss', 'varied']) {
  const seen = new Set()
  for (let round = 0; round < (pool === 'varied' ? variedPasses : 1); round++) {
    for (const deck of matchups(pool, round).flat()) {
      if (seen.has(deck)) continue
      seen.add(deck)
      compare([pool, round, deck.name].join(' '), deck, true)
    }
  }
  assert.ok(seen.size)
  pools[pool] = seen.size
}
const { conduit: runner, built: corp } = decks
for (const [format, list] of Object.entries(banLists)) {
  for (const id of list.banned) {
    const card = cards[id]
    const base = { ...(card.side === 'runner' ? runner : corp), format }
    const deck = card.type === 'identity' ? { ...base, identity: id } : withCards(base, { [id]: 1 })
    assert.ok(validate(deck).some(message => message.includes(list.name)), 'Missing ban for ' + id)
    compare(format + ' ban ' + id, deck, false)
  }
}

// Swap agendas of equal total value while crossing Startup's large-agenda cap.
const four = withCards({ ...corp, format: 'startup', identity: 'nbn_reality_plus' },
  { next_big_thing: 2, tithe: 3, amaze_amusements: 3 })
delete four.cards.offworld_office
delete four.cards.seamless_launch
compare('four large agendas', four, true)
const five = withCards(four, { orbital_superiority: 1, superconducting_hub: 2, send_a_message: 3, predictive_planogram: 3 })
compare('five large agendas', five, false)
compare('same five in Standard', { ...five, format: 'standard' }, true)

compare('influence', withCards(runner, { conduit: 3 }), false)
compare('faction-only agenda', withCards({ ...corp, format: 'open' }, { longevity_serum: 1 }), false)
compare('missing points', withCards(corp, { send_a_message: 1 }), false)
compare('surplus points', withCards(corp, { send_a_message: 3 }), false)
// Keep the original 19 agenda points as the required minimum rises to 20.
const filler = Object.values(cards).filter(c => c.side === 'corp' && c.formats.includes('open') &&
  c.type !== 'identity' && c.type !== 'agenda' && !corp.cards[c.id] && c.influence === 0)
const larger = { ...corp, format: 'open', cards: { ...corp.cards } }
for (const c of filler.slice(0, 4)) larger.cards[c.id] = 1
compare('44 cards', larger, true)
compare('45 cards with too few points', withCards(larger, { [filler[4].id]: 1 }), false)
compare('45 cards with enough points', withCards(larger, { above_the_law: 1 }), true)
compare('six copies', withCards({ ...runner, format: 'open' }, { matryoshka: 6 }), true)
compare('seven copies', withCards({ ...runner, format: 'open' }, { matryoshka: 7 }), false)

// Make 45 distinct Corp cards with exactly 20 points. Four neutral
// agendas can coexist. A third Weyland agenda replaces one neutral title.
function singles(side, n) {
  return Object.values(cards).filter(c => c.side === side && c.formats.includes('open') &&
    c.type !== 'identity' && c.type !== 'agenda' && c.id !== 'matryoshka').slice(0, n).map(c => c.id)
}
const once = ids => Object.fromEntries(ids.map(id => [id, 1]))
const ampere = { name: 'Ampère', format: 'open', side: 'corp', identity: 'ampere_cybernetics_for_anyone',
  cards: once([...singles('corp', 35), 'above_the_law', 'azef_protocol', 'artificial_cryptocrash',
    'embedded_reporting', 'blood_in_the_water', 'flower_sermon', 'cyberdex_sandbox', 'let_them_dream',
    'offworld_office', 'orbital_superiority']) }
compare('Ampère two per faction', ampere, true)
const third = withCards(ampere, { kimberlite_field: 1 })
delete third.cards.offworld_office
compare('Ampère third faction agenda', third, false)
const nova = { name: 'Nova', format: 'open', side: 'runner', identity: 'nova_initiumia_catalyst_impetus',
  cards: once([...singles('runner', 39), 'matryoshka']) }
compare('Nova singletons', nova, true)
compare('Nova duplicate', withCards(nova, { matryoshka: 2 }), false)

// Fill the remaining slots with free titles, leaving the agenda mix, import
// costs, assets and ice under each probe's control.
const designs = Object.values(cards)
function complete(format, identity, choices, size = cards[identity].minSize) {
  const { side, faction } = cards[identity]
  const deck = { name: 'Constructed', format, identity, side, cards: { ...choices } }
  const list = formatSpec(format)?.list
  let remaining = size - Object.values(choices).reduce((a, b) => a + b, 0)
  for (const c of designs) {
    if (!remaining) break
    if (c.side !== side || c.type === 'identity' || deck.cards[c.id] || (side === 'corp' && c.type !== 'operation')) continue
    if ((c.faction !== faction && c.influence !== 0) || cardLegality(c, format) !== 'legal') continue
    if (list && (list.restricted.includes(c.id) || list.points[c.id] || list.penalty[c.id] || list.universal[c.id])) continue
    const n = Math.min(remaining, c.copies)
    deck.cards[c.id] = n
    remaining -= n
  }
  assert.equal(remaining, 0, 'Not enough free cards for ' + format + ' ' + identity)
  return deck
}

// Every published pairing, including a pool without its usual list, needs
// at least one accepted registration. Preserve the catalog's canonical IDs.
let editions = 0
for (const pool of historyPools) {
  for (const list of new Set(['', ...pool.lists])) {
    const format = formatId(pool, list)
    const id = designs.find(c => c.type === 'identity' && c.side === 'runner' &&
      ['criminal', 'anarch', 'shaper'].includes(c.faction) && cardLegality(c, format) === 'legal')
    compare(format, complete(format, id.id, {}), true)
    editions++
  }
}
for (const format of ['history:standard-vantage_point:', 'history:standard-elevation:napd_mwl_1_0',
  'history:standard-elevation:startup_balance_update_25_04', 'history:standard-elevation:standard_ban_list_25_10:'])
  compare('unknown edition ' + format, { ...decks.docklands, format }, false)

const professor = 'the_professor_keeper_of_knowledge'
const kate = 'kate_mac_mccaffrey_digital_tinker'
const reboot = library['reboot-precon-5'].format
for (const [format, prefix] of [['unlimited', ''], [reboot, 'reboot_']]) {
  const programs = complete(format, prefix + professor, { corroder: 1, mimic: 1, datasucker: 2 })
  compare(format + ' first program free', programs, true)
  compare(format + ' second paid copy', withCards(programs, { datasucker: 3 }), false)
}
compare('original Kate in Reboot', { ...library['reboot-precon-5'], identity: kate }, false)
const seminar = complete(reboot, 'reboot_' + kate, { reboot_fisk_investment_seminar: 1 })
compare('Reboot seminar', seminar, true)
compare('Reboot print limit', withCards(seminar, { reboot_fisk_investment_seminar: 2 }), false)
compare('replaced card in Reboot', withCards(seminar, { fisk_investment_seminar: 1 }), false)
compare('Reboot print in Unlimited', withCards({ ...runner, format: 'unlimited' }, { reboot_fisk_investment_seminar: 1 }), false)

const pulse = { reboot_psychomagnetic_pulse: 1, reboot_priority_requisition: 3, reboot_executive_retreat: 2 }
for (const [identity, ok] of [['reboot_haas_bioroid_engineering_the_future', true],
  ['reboot_custom_biotics_engineered_for_success', false], ['reboot_sizzler_igniting_the_discourse', false]])
  compare('collaboration ' + identity, complete(reboot, identity, { ...pulse, private_security_force: 1 }), ok)
const gandiva = complete(reboot, 'reboot_gandiva_therapeutics_tailored_security', { ...pulse, nisei_mk_ii: 2 })
compare('Gandiva collaboration and two Nisei', gandiva, true)
compare('Gandiva third Nisei', withCards(gandiva, { nisei_mk_ii: 3, reboot_executive_retreat: 1, house_of_knives: 1 }), false)

const early = 'history:standard-station_one:napd_mwl_1_1'
const tax = complete(early, kate, { clone_chip: 3, account_siphon: 3 })
compare('MWL penalty per copy', tax, true)
compare('MWL penalty puts import over limit', withCards(tax, { datasucker: 1 }), false)
compare('MWL limit floor', complete(early, professor, { clone_chip: 3, datasucker: 2 }), true)
const universal = 'history:standard-crimson_dust:napd_mwl_1_2'
const free = complete(universal, professor, { clone_chip: 1 })
compare('MWL in-faction universal cost', free, true)
compare('MWL universal cost per copy', withCards(free, { clone_chip: 2 }), false)
compare('MWL universal cost on free import', withCards(free, { faust: 1 }), false)

const restricted = 'history:standard-reign_and_reverie:napd_mwl_2_2'
const food = complete(restricted, 'jinteki_personal_evolution',
  { global_food_initiative: 3, nisei_mk_ii: 3, braintrust: 3 })
compare('restricted playset', food, true)
compare('restricted identity and playset', { ...food, identity: 'jinteki_potential_unleashed' }, false)
const rebellion = 'history:standard-rebellion_without_rehearsal:'
const grant = complete(rebellion + 'standard_ban_list_24_12', decks.docklands.identity, { corporate_grant: 1 })
compare('Current subtype allowed', { ...grant, format: rebellion }, true)
compare('Current subtype banned', grant, false)

const eternal = 'history:eternal-vantage_point:eternal_points_list_26_03'
const points = complete(eternal, kate, { rumor_mill: 3, hyperdriver: 2 })
compare('Eternal seven points for two titles', points, true)
compare('Eternal identity costs points', { ...points, identity: 'kabonesa_wu_netspace_thrillseeker' }, false)
const astro = complete('history:eternal-rebellion_without_rehearsal:eternal_points_list_23_11', 'nbn_making_news',
  { astroscript_pilot_program: 3, project_beale: 3, priority_requisition: 3 })
compare('old AstroScript cap', astro, false)
compare('new AstroScript cap', { ...astro, format: eternal }, true)

// Spend all 22 influence. Each Alliance discount now decides legality.
const custom = 'custom_biotics_engineered_for_success'
const budget = { project_vitruvius: 3, efficiency_committee: 3, priority_requisition: 3,
  scorched_earth: 3, tollbooth: 3, data_raven: 2 }
const discount = choices => complete('unlimited', custom, { ...budget, ...choices })
compare('Custom Biotics excludes Jinteki', discount({ data_raven: 1, snare: 1 }), false)
compare('neutral import', discount({ global_food_initiative: 1, priority_requisition: 2 }), false)
compare('five non-Alliance cards', discount({ ibrahim_salem: 1 }), false)
compare('six non-Alliance cards', discount({ ibrahim_salem: 1, data_raven: 3, scorched_earth: 2, ice_wall: 2 }), true)
for (const n of [2, 3]) {
  compare('PAD Factory ' + n, discount({ pad_campaign: n, pad_factory: 3 }), n === 3)
  compare('Virtual Tour ' + n, discount({ pad_campaign: n, mumbad_virtual_tour: 3, adonis_campaign: 3, eve_campaign: 1 }), n === 3)
}
const temple = discount({ mumba_temple: 1, eli_1_0: 3, enigma: 3, wall_of_static: 3, ichi_1_0: 1 })
compare('fifteen ice', temple, true)
compare('sixteen ice', withCards(temple, { ichi_1_0: 2 }), false)
const museum = complete('unlimited', custom, { ...budget, museum_of_history: 1 }, 49)
compare('museum at 49', museum, false)
compare('museum at 50', withCards(museum, { false_lead: 1 }), true)

for (const [name, ok] of [['', false], ['\uFEFF\u3000\t ', false], ['\u0085', true],
  ['🌐'.repeat(60), true], ['🌐'.repeat(60) + 'x', false]]) compare('name ' + JSON.stringify(name), { ...runner, name }, ok)
for (const count of [-1, 0, 1.5, 2 ** 32 + 2, 2 ** 53, '2', true, null, [], {}])
  compare('quantity ' + JSON.stringify(count), withCards(runner, { conduit: count }), false)
for (const id of ['__proto__', 'constructor', 'unknown_print', runner.identity, 'hedge_fund', 'corroder'])
  compare('invalid print ' + id, withCards(runner, { [id]: 1 }), false)
for (const edit of [{ name: 1 }, { identity: corp.identity }, { identity: 'missing' }, { side: 'other' },
  { format: 'unknown' }, { cards: null }, { cards: [] }, { cards: {} }, { cards: 'missing' }])
  compare('invalid field ' + JSON.stringify(edit), { ...runner, ...edit }, false)
for (const malformed of [null, false, 4, 'deck', [], {}, { ...runner, extra: true },
  { ...runner, plan: 1 }, { ...runner, name: '\ud800' }]) outside('invalid registration shape', malformed)

for (const [format, count] of Object.entries(accepted)) assert.ok(count, 'No legal ' + format + ' registration')
console.log({ pools, editions, accepted, rejected, excluded })
