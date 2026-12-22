import { nameCard } from '../../cardPool.ts'
import { cards } from '../../../catalog.ts'
import {
  duringRun,
  type CardContext,
  type Decision,
  type Definition,
  type Effect,
  type Flow,
  type Game,
  type Piece,
} from '../../api.ts'
import { ask, cardRule, domainQuestion, reply } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import type { Match } from '../../match.ts'
import { cardName, msg } from '../../messages.ts'
import { turnChoice } from '../../persistentChoices.ts'
import { def, printed } from '../../pieces.ts'
import { optionalQuestion } from '../../publicQuestion.ts'
import { needPayment } from '../../requirements.ts'
import { canRez } from '../../rez.ts'
import { ability, adv, advancementTransfer, atStart, C, gain, install, power, R } from '../shared/assets.ts'
import { first } from '../shared/characters.ts'
import { encounterRez, threatened } from '../shared/corpTiming.ts'
import { addCounters } from '../shared/counters.ts'
import { needTag, psi } from '../shared/events.ts'
import { iceAt } from '../shared/extras.ts'
import { swapIce } from '../shared/ice.ts'
import { selectCards } from '../shared/selection.ts'
import { cardTypeOptions, chooseCardType } from '../shared/typeChoices.ts'
import { forfeiture } from './sansanCorp.ts'

type Target = CardContext & { t: Piece }
const trash = msg('Trash this card')
const search = msg('Search R&D?')
const bottom = (g: Game, t: Piece) => {
  g.move(t, 'deck')
  g.corp.deck.push(g.corp.deck.shift()!)
}
const drawThenReturn = (card: string, top: boolean): Effect => {
  const pick = ask(
    { card, choose: 'return' },
    ({ g, p }: CardContext) => g.pick(C, top ? msg('Top of R&D') : msg('Bottom of R&D'), g.corp.hand, false, p),
    function* ({ g }, t): Flow {
      if (t) top ? g.move(t, 'deck') : bottom(g, t)
    },
  )
  const after = top
    ? cardRule('heritage_committee', (data: CardContext) => pick(data), { owns: child => child.draw })
    : cardRule('sensie_actors_union', (data: CardContext) => pick(data), { owns: child => child.draw })
  return (g, p) => after.resolve({ g, p }, g.draw(C, 3))
}
const sensie = drawThenReturn('sensie_actors_union', false)
const draw = ask(
  { card: 'sensie_actors_union', choose: 'draw' },
  ({ g, p }: CardContext) => g.yes(C, msg('Draw {0} cards?', 3), p, 'draw'),
  function* ({ g, p }, yes): Flow {
    if (yes) return yield* sensie(g, p)
  },
)
const trade = ask(
  { card: 'mumbad_city_grid', choose: 'swap' },
  ({ g, p, t }: Target) =>
    g.pick(
      C,
      msg('Swap with {0}', cardName(t)),
      iceAt(g, p.server).filter(q => q !== t),
      true,
      p,
    ),
  function* ({ g, t }, q): Flow {
    if (q) swapIce(g, t, q, C)
  },
)
const peek = ask(
  { card: 'kala_ghoda_real_tv', choose: 'look' },
  ({ g, p }: CardContext) => g.yes(C, msg('Top of stack'), p, 'optional'),
  function* ({ g }, yes): Flow {
    if (yes) g.lookAtTop(R, g.runner.deck.slice(0, 1), { side: C })
  },
)
const mill = cardRule('kala_ghoda_real_tv', ({ g }: CardContext) => g.trashMany(g.runner.deck.slice(0, 1), R), {
  owns: child => child.trash,
})
const faceup = (t: Piece) => t.faceup || t.rezzed
const seed = (card: string, n: number) =>
  ask(
    { card, choose: 'advance' },
    ({ g, p }: CardContext) =>
      g.pick(
        C,
        msg('Place {0} advancement counters', n),
        [...g.installed(C), ...g.rig].filter(t => n === 1 || faceup(t)),
        false,
        p,
      ),
    function* ({ g, p }, t): Flow {
      if (!t) return
      t.marks.noScore = g.serial
      turnChoice(g, p, { rule: 'scoreLock', card: t })
      g.placeAdvancement(t, n, p)
    },
  )
const factory = seed('pad_factory', 1),
  ceremony = seed('dedication_ceremony', 3)
// Declining this ability leaves the order of R&D intact.
const museum = selectCards(
  'museum_of_history',
  ({ g, p }: CardContext) => ({
    side: C,
    count: 1,
    optional: true,
    prompt: msg('Shuffle up to {0} from Archives into R&D', 1),
    pieces: g.corp.discard,
    focus: p,
    verb: 'Shuffle',
    purpose: 'recycle',
  }),
  function* ({ g }, [t]): Flow {
    if (!t) return
    g.move(t, 'deck')
    g.shuffle(C, { from: 'discard', count: 1 })
  },
  'recycle',
)
const line = ask(
  { card: 'advanced_assembly_lines', choose: 'install' },
  ({ g, p }: CardContext) =>
    g.pick(
      C,
      msg('Choose a card to install'),
      g.corp.hand.filter(t => t.card.type !== 'agenda' && g.canInstall(t)),
      false,
      p,
    ),
  function* ({ g }, t): Flow {
    if (t) return yield* g.install(t)
  },
)
const assembly = cardRule('advanced_assembly_lines', (data: CardContext) => line(data), { owns: child => child.trash })
const affordable = (g: Game, p: Piece) =>
  g.corp.hand.filter(t => t.card.type === 'agenda' && (t.card.points || 0) <= (p.counters.power || 0))
const smart = ask(
  { card: 'lakshmi_smartfabrics', choose: 'agenda' },
  ({ g, p }: CardContext) => g.pick(C, msg('Choose an agenda'), affordable(g, p), false, p),
  function* ({ g, p }, t): Flow {
    if (t) {
      addCounters(g, p, 'power', -(t.card.points || 0))
      g.revealCards(C, [t])
      g.flags['lockSteal:' + t.id] = 1
    }
  },
)
const recall = cardRule('product_recall', ({ g, p, n }: CardContext & { n: number }) => g.gainFrom(p, n), {
  owns: child => child.trash,
})
const recalled = ask(
  { card: 'product_recall', choose: 'trash' },
  ({ g, p }: CardContext) =>
    g.pick(
      C,
      msg('Trash'),
      g.installed(C).filter(q => q.rezzed && !def(q).noUninstall && ['asset', 'upgrade'].includes(q.card.type)),
      false,
      p,
      { purpose: 'trash' },
    ),
  function* ({ g, p }, t): Flow {
    if (t)
      return yield* recall.resolve({ g, p, n: Math.max(0, (t.card.trash || 0) + g.mod('trashCost', t)) }, g.trash(t))
  },
)
const discardHQ = selectCards(
  'disposable_hq',
  ({ g, p }: CardContext) => ({
    side: C,
    prompt: msg('Bottom of R&D'),
    verb: 'Bottom',
    count: Infinity,
    optional: true,
    focus: p,
    pieces: g.corp.hand,
  }),
  function* ({ g }, targets): Flow {
    for (const t of targets) bottom(g, t)
  },
)
const moveToken = cardRule(
  'mumbad_construction_co',
  function* ({ g, p, t }: CardContext & { t?: Piece }): Flow {
    if (t) g.moveAdvancement(p, t, 1)
    else if (adv(p)) return yield* build({ g, p })
  },
  { owns: child => child.paying },
)
const destinations = (g: Game, p: Piece) => [...g.installed(C), ...g.rig].filter(t => t !== p && faceup(t))
const build = ask(
  { card: 'mumbad_construction_co', choose: 'advance' },
  ({ g, p }: CardContext) =>
    g.pick(C, msg('Move 1 advancement counter'), destinations(g, p), false, p),
  function* ({ g, p }, t): Flow {
    if (!t) return
    if (g.cardPoolVersion < 7) return yield* moveToken.resolve({ g, p, t }, g.fund(C, 2))
    g.moveAdvancement(p, t, 1)
  },
)
const construction = ability(
  { cost: msg('Pay {0}₡', 2), effect: msg('Move 1 advancement counter') },
  msg('Advance'),
  0,
  (g, p) => g.cardPoolVersion < 7 ? build({ g, p })
    : moveToken.resolve({ g, p }, g.fund(C, 2, { purpose: 'ability', target: p })),
  (g, p) => g.cardPoolVersion >= 7 ? needPayment(g, C, 2, 'ability', p)
    : adv(p) ? needPayment(g, C, 2) : msg('No advancement counters'),
)
const unprotected = (fx: Effect) =>
  atStart(function* (g, p) {
    if (!iceAt(g, p.server).length) return yield* fx(g, p)
  })
const clone = ask(
  { card: 'clone_suffrage_movement', choose: 'operation' },
  ({ g, p }: CardContext) =>
    g.pick(
      C,
      msg('Return a card to HQ'),
      g.corp.discard.filter(t => t.card.type === 'operation'),
      true,
      p,
    ),
  function* ({ g }, t): Flow {
    if (!t) return
    if (!g.legacyChoices) g.revealCards(C, [t])
    g.move(t, 'hand')
  },
)
const political = optionalQuestion<Target>({ card: 'political_dealings', choose: 'install' }, {
  data: (g, p, t) => ({ g, p, t: t! }),
  ready: ({ g, t }) => t.zone === 'hand' && g.canInstall(t),
  offer: ({ g, p, t }) => g.yes(C, msg('Install {0}?', cardName(t)), p, 'optional'),
  resolve: function* ({ g, t }, yes) {
    if (yes) {
      g.revealCards(C, [t])
      return yield* g.installRevealed(t)
    }
  },
})
const deckSearch = (card: string, alliance: boolean) =>
  ask(
    { card, choose: 'search' },
    ({ g, p }: CardContext) =>
      g.pick(
        C,
        search,
        g.corp.deck.filter(
          t => (!alliance || g.subtype(t, 'alliance')) && (g.canPlay(t) || (alliance && g.canInstall(t))),
        ),
        true,
        p,
      ),
    function* ({ g }, t): Flow {
      if (t) {
        g.revealCards(C, [t])
        g.move(t, 'other')
      }
      g.shuffle(C)
      if (t) return yield* t.card.type === 'operation' ? g.play(t) : g.installRevealed(t)
    },
  )
const city = deckSearch('mumbad_city_hall', true)
const visit = deckSearch('consulting_visit', false)
const surat = ask(
  { card: 'surat_city_grid', choose: 'rez' },
  ({ g, p }: CardContext) =>
    g.pick(
      C,
      msg('Rez'),
      g.installed(C).filter(t => canRez(g as Match, t, 2)),
      true,
      p,
    ),
  function* ({ g }, t): Flow {
    if (t) return yield* g.rez(t, 2)
  },
)

const firstHalf: Record<string, Definition> = {
  heritage_committee: { play: drawThenReturn('heritage_committee', true) },
  mumbad_city_grid: {
    ...encounterRez('root', () => true),
    when: { passIce: (_g, p, t) => p.server === t?.server },
    on: {
      passIce: function* (g, p, t) {
        if (t?.zone === 'installed' && t.server === p.server) return yield* trade({ g, p, t })
      },
    },
  },
  kala_ghoda_real_tv: {
    ...atStart((g, p) => peek({ g, p })),
    abilities: ability({ cost: trash, effect: msg('Top of stack') }, msg('Trash'), 0, (g, p) =>
      mill.resolve({ g, p }, g.trashAsCost(p)),
    ),
  },
  dedication_ceremony: { play: (g, p) => ceremony({ g, p }) },
  mumba_temple: { recurring: 2, creditFor: (_g, _p, purpose) => purpose === 'rez' },
  museum_of_history: { ...atStart((g, p) => museum({ g, p })), ai: { shuffleArchivesAtStart: true } },
  advanced_assembly_lines: {
    rez: gain(3),
    abilities: ability(
      { cost: trash, effect: msg('Install') },
      msg('Install'),
      0,
      (g, p) => assembly.resolve({ g, p }, g.trashAsCost(p)),
      g => (duringRun(g) ? msg('Only outside a run.') : undefined),
    ),
  },
  lakshmi_smartfabrics: {
    smartRez: threatened,
    on: { rez: power },
    abilities: ability(
      { cost: msg('Power counters'), effect: msg('Choose an agenda') },
      msg('Reveal'),
      0,
      (g, p) => smart({ g, p }),
      (g, p) => (affordable(g, p).length ? undefined : msg('No eligible card')),
    ),
  },
  product_recall: { play: (g, p) => recalled({ g, p }) },
  palana_foods_sustainable_growth: first('Income', 'draw', gain(1), (_g, _p, t) => t?.owner === R),
  palana_agroplex: atStart(g => g.drawTogether()),
  disposable_hq: { revealFromRD: true, access: (g, p) => discardHQ({ g, p }) },
  mumbad_construction_co: {
    ...atStart(function* (g, p) {
      g.placeAdvancement(p, 1, p)
    }),
    abilities: advancementTransfer(construction, destinations),
  },
  pad_factory: {
    abilities: ability({ effect: msg('Place 1 advancement counter') }, msg('Advance'), 1, (g, p) => factory({ g, p })),
  },
  clone_suffrage_movement: unprotected((g, p) => clone({ g, p })),
  bio_ethics_association: {
    ...unprotected((g, p) => g.damage(1, 'net', p)),
    ai: { turnStartNetIfOpen: 1 },
    threatensTurnStartDamage: (g, p) => !iceAt(g, p.server).length,
  },
  political_dealings: {
    when: { cardDrawn: (_g, _p, t) => t?.card.type === 'agenda' },
    on: { cardDrawn: political },
  },
  clones_are_not_people: {
    on: {
      score: function* (g, p) {
        g.addToScore(p, C, 1)
      },
    },
  },
  sensie_actors_union: unprotected((g, p) => draw({ g, p })),
  commercial_bankers_group: unprotected(gain(3)),
  mumbad_city_hall: {
    abilities: ability({ effect: search }, search, 1, (g, p) => city({ g, p })),
  },
  surat_city_grid: {
    when: { rez: (_g, p, t) => !!t && p !== t && p.server === t.server },
    on: { rez: (g, p) => surat({ g, p }) },
  },
}
const raman = ask(
  { card: 'raman_rai', choose: 'swap' },
  ({ g, p, t }: Target) =>
    g.pick(
      C,
      msg('Swap with {0}', cardName(t)),
      g.corp.discard.filter(q => q.card.type === t.card.type),
      true,
      p,
    ),
  function* ({ g, p, t }, q): Flow {
    if (!q) return
    g.changeClicks(C, -1, p)
    p.marks.used = g.serial
    g.revealCards(C, [t, q])
    const extra = t.marks.extraDraw
    g.move(t, 'discard')
    t.faceup = false
    g.move(q, 'hand')
    if (!g.legacyChoices) {
      q.marks['drawSwap:' + t.uid] = 1
      if (extra) q.marks.extraDraw = extra
    }
  },
)
const hospitality = domainQuestion(
  { card: 'salems_hospitality', choose: 'name' },
  ({ g, p }: CardContext) =>
    nameCard(g, p, 'runner', { historical: true }),
  reply(function* ({ g }: CardContext, { decision, index }: { decision: Decision; index: number }): Flow {
    const id = decision.options[index].id!
    g.log(L.corp(L.text('Corp names {card}', { card: L.card(cards[id]) })))
    g.revealCards(R, g.runner.hand)
    return yield* g.trashMany(
      g.runner.hand.filter(t => t.id === id),
      R,
    )
  }),
  true,
)
const executive = ask(
  { card: 'executive_search_firm', choose: 'search' },
  ({ g, p }: CardContext) =>
    g.pick(
      C,
      search,
      g.corp.deck.filter(t => ['executive', 'sysop', 'character'].some(type => g.subtype(t, type))),
      true,
      p,
    ),
  function* ({ g }, t): Flow {
    if (t) {
      g.revealCards(C, [t])
      g.move(t, 'hand')
    }
    g.shuffle(C)
  },
)
const foreign = (g: Game, _p: Piece, t?: Piece) =>
  t?.owner === C && (t.card.faction.startsWith('neutral') || t.card.faction !== g.corp.identity.card.faction)
const copies = selectCards(
  'localized_product_line',
  ({ g, p, t }: Target) => ({
    side: C,
    focus: p,
    count: Infinity,
    optional: true,
    prompt: msg('Search for a card to reveal'),
    verb: 'Reveal',
    pieces: g.corp.deck.filter(q => q !== t && q.id === t.id),
  }),
  function* ({ g, t }, qs): Flow {
    g.revealCards(C, [t, ...qs])
    for (const q of [t, ...qs]) g.move(q, 'hand')
    g.shuffle(C)
  },
)
const product = ask(
  { card: 'localized_product_line', choose: 'name' },
  ({ g, p }: CardContext) => g.pick(C, search, g.corp.deck, true, p),
  function* ({ g, p }, t): Flow {
    if (t) return yield* copies({ g, p, t })
    g.shuffle(C)
  },
)
const exchangeRunner = ask(
  { card: 'exchange_of_information', choose: 'runner' },
  ({ g, p, t }: Target) => g.pick(C, msg('Swap with {0}', cardName(t)), g.runner.scored, false, p),
  function* ({ g, t }, q): Flow {
    if (q) {
      g.move(t, 'scored', R)
      g.move(q, 'scored', C)
      ;(g as Match).check()
    }
  },
)
const exchange = ask(
  { card: 'exchange_of_information', choose: 'corp' },
  ({ g, p }: CardContext) => g.pick(C, msg('Choose an agenda'), g.corp.scored, false, p),
  function* (data, t): Flow {
    if (t) return yield* exchangeRunner({ ...data, t })
  },
)
const resource = ask(
  { card: 'voter_intimidation', choose: 'resource' },
  ({ g, p }: CardContext) =>
    g.pick(
      C,
      msg('Trash a resource'),
      g.rig.filter(q => printed(q)?.type === 'resource'),
      false,
      p,
    ),
  function* ({ g }, t): Flow {
    if (t) return yield* g.trashMany([t], C)
  },
)
const salemTarget = ask(
  { card: 'ibrahim_salem', choose: 'target' },
  ({ g, p, type }: CardContext & { type: string }) =>
    g.pick(
      C,
      msg('Trash a card from the grip'),
      g.runner.hand.filter(q => q.card.type === type),
      false,
      p,
      { inspect: true, purpose: g.cardPoolVersion >= 6 ? 'trash' : undefined },
    ),
  function* ({ g }, t): Flow {
    if (t) return yield* g.trashMany([t], C)
  },
)
const salem = ask(
  { card: 'ibrahim_salem', choose: 'type' },
  ({ g, p }: CardContext) =>
    g.choose(
      C,
      chooseCardType,
      // Preserve the four original choices for older matches.
      g.cardPoolVersion >= 6 ? cardTypeOptions : cardTypeOptions.slice(0, 4),
      p,
    ),
  function* ({ g, p }, i): Flow {
    const named = cardTypeOptions[i]
    g.log(L.source(p, named.labelMessage))
    g.disclose()
    g.log(L.source(p, ...g.runner.hand.map(t => L.card(t))), C)
    return yield* salemTarget({ g, p, type: named.value })
  },
)
const zealous = cardRule('zealous_judge', ({ g, p }: CardContext) => g.tag(1, false, p), {
  owns: child => child.paying,
})
const election = cardRule('election_day', ({ g, p }: CardContext) => g.draw(C, p.id === 'reboot_election_day' ? 6 : 5), { owns: child => child.trash })
const contracted = cardRule(
  'subcontract',
  function* ({ g, p, n }: CardContext & { n: number }): Flow {
    if (n && !g.flags.terminal) return yield* sub({ g, p, n })
  },
  { owns: child => child.mechanic === 'play' },
)
const sub = ask(
  { card: 'subcontract', choose: 'operation' },
  ({ g, p }: CardContext & { n: number }) =>
    g.pick(
      C,
      msg('Choose a card to play.'),
      g.corp.hand.filter(q => g.canPlay(q)),
      true,
      p,
    ),
  function* ({ g, p, n }, t): Flow {
    if (t) return yield* contracted.resolve({ g, p, n: n - 1 }, g.play(t))
  },
)

export const mumbadCorp: Record<string, Definition> = {
  ...firstHalf,
  jeeves_model_bioroids: { repeatActionRefund: { threshold: 3, clicks: 1 } },
  raman_rai: {
    when: { cardDrawn: (_g, _p, t) => t?.owner === C },
    on: {
      cardDrawn: function* (g, p, t) {
        if (t?.zone === 'hand' && g.corp.clicks && p.marks.used !== g.serial) return yield* raman({ g, p, t })
      },
    },
  },
  aryabhata_tech: {
    on: {
      successfulTrace: function* (g, p) {
        g.gain(C, 1, p)
        if (g.runner.credits) g.gain(R, -1, p)
      },
    },
  },
  salems_hospitality: { play: (g, p) => hospitality({ g, p }) },
  executive_search_firm: { abilities: ability({ effect: search }, search, 1, (g, p) => executive({ g, p })) },
  indian_union_stock_exchange: { when: { rez: foreign, played: foreign }, on: { rez: gain(1), played: gain(1) } },
  localized_product_line: { play: (g, p) => product({ g, p }) },
  mumbad_virtual_tour: { mandatoryAccessTrash: true },
  exchange_of_information: { playRestriction: needTag, play: (g, p) => exchange({ g, p }) },
  consulting_visit: { play: (g, p) => visit({ g, p }) },
  lateral_growth: {
    play: function* (g, p) {
      g.gain(C, 4, p)
      return yield* install(g, p)
    },
  },
  voter_intimidation: {
    playRestriction: g => (g.runner.scored.length ? undefined : msg('No eligible card')),
    play: psi('voter_intimidation'),
    psi: {
      match: msg('No effect'),
      differ: msg('Trash a resource'),
      resolve: function* (data, different) {
        if (different) return yield* resource(data)
      },
    },
  },
  harishchandra_ent_where_youre_the_star: { mod: { openGrip: g => +!needTag(g) } },
  full_immersion_recstudio: {
    installLocalOnSelf: true,
    hosts: { side: C, installed: true, limit: 2, face: 'either', accepts: t => ['asset', 'agenda'].includes(t.type) },
    mod: { trashCost: (g, p, t) => (t === p ? g.hosted(p).length * 3 : 0) },
  },
  ibrahim_salem: { ...forfeiture('ibrahim_salem'), ...atStart((g, p) => salem({ g, p })) },
  navi_mumbai_city_grid: {
    ...encounterRez('root', () => true, threatened),
    mod: {
      lockNonBreakerAbilities: (g, p, t) =>
        +(duringRun(g) && g.run!.server === p.server && !!t && !g.subtype(t, 'icebreaker')),
    },
  },
  zealous_judge: {
    rezRestriction: g => needTag(g),
    abilities: ability(
      { cost: msg('Pay {0}₡', 1), effect: msg('Give {0} tag', 1) },
      msg('Give {0} tag', 1),
      1,
      (g, p) => zealous.resolve({ g, p }, g.fund(C, 1)),
      g => needPayment(g, C, 1),
    ),
  },
  election_day: {
    playRestriction: (g, p) => (g.corp.hand.some(q => q !== p) ? undefined : msg('Not enough cards in HQ.')),
    play: function* (g, p) {
      if (g.corp.hand.length) return yield* election.resolve({ g, p }, g.trashMany(g.corp.hand.slice(), C))
    },
  },
  subcontract: { playRestriction: needTag, play: (g, p) => sub({ g, p, n: 2 }) },
}
