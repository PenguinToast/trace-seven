import { amounts, type CardContext, type Definition, type Flow, type Piece } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { cardName, joinMessages, labeled, msg, opaque } from '../../messages.ts'
import { purge } from '../../purge.ts'
import { needPayment } from '../../requirements.ts'
import { suggestAmount } from '../shared/amountSuggestions.ts'
import { searchToHQ } from '../shared/deck.ts'
import { C, R, defineModes, defineRDOrder, drawWarning, needTag } from '../shared/events.ts'
import { all, gain } from '../shared/extras.ts'
import { arrow, defenses, end, net, when } from '../shared/ice.ts'
import { selectCards, shuffleIntoRD } from '../shared/selection.ts'

type Amount = CardContext & { n: number }

const nextId = 'reboot_next_level_clearance'
const nextCounters = ask(
  { card: nextId, choose: 'advance' },
  ({ g, p, n }: Amount) => g.pick(C,
    n === 1 ? msg('Place {0} advancement counter', n) : msg('Place {0} advancement counters', n),
    all(g), false, p, { purpose: 'advance' }),
  function* ({ g, p, n }, target) {
    if (target) g.placeAdvancement(target, n, p)
  },
)
const clearance = cardRule(nextId, function* ({ g, p }: CardContext): Flow {
  const n = p.marks.directTrashes
  delete p.marks.directTrashes
  if (n) return yield* nextCounters({ g, p, n })
}, { owns: child => child.trash })
const nextIce = selectCards(nextId, ({ g, p }: CardContext) => ({
  side: C, focus: p, prompt: msg('Trash ice'), count: 3, optional: true, verb: 'Trash', purpose: 'trash',
  pieces: defenses(g).filter(t => t.rezzed && g.subtype(t, 'next') && !g.mod('corpCannotTrash', t)),
}), function* ({ g, p }, ice): Flow {
  if (!ice.length) return
  p.marks.directTrashes = 0
  return yield* clearance.resolve({ g, p }, g.trashMany(ice, C))
})

const microtransactions = cardRule('reboot_microtransactions', function* ({ g, p }: CardContext) {
  g.gain(C, -Math.min(g.corp.credits, g.runner.hand.length), p)
}, { owns: child => child.event === 'agendaOpCredit' })

const doubleDown = cardRule('reboot_double_down', function* ({ g, p, n }: Amount): Flow {
  if (n) {
    g.gain(R, -Math.min(g.runner.credits, n), p)
    return yield* g.gainFrom(p, n)
  }
}, { owns: child => child.trash })

// Set the found operation aside and shuffle before its costs or effects
// can inspect R&D. A search with a subtype requirement can fail to find.
function searchOperation(card: string, subtype: string) {
  return ask({ card, choose: 'play-operation' },
    ({ g, p }: CardContext) => g.pick(C, msg('Play'),
      g.corp.deck.filter(t => t.card.type === 'operation' && g.subtype(t, subtype) && g.canPlay(t)),
      true, p, { verb: 'Play' }),
    function* ({ g }, t): Flow {
      if (t) g.move(t, 'other')
      g.shuffle(C)
      if (t) return yield* g.play(t)
    })
}
const diligence = searchOperation('reboot_due_diligence', 'gray ops')
const transaction = searchOperation('reboot_dark_pool', 'transaction')
const darkPool = ask({ card: 'reboot_dark_pool', choose: 'search' },
  ({ g, p }: CardContext) => g.yes(C, msg('Search R&D?'), p),
  function* (d, yes): Flow {
    if (yes) return yield* transaction(d)
  })

const rate = 'reboot_rate_hike'
const rateSearch = ask({ card: rate, choose: 'search' },
  ({ g, p }: CardContext) => g.pick(C, msg('Add a card to HQ'), g.corp.deck, false, p, { verb: 'To HQ' }),
  function* ({ g }, t) {
    searchToHQ(g, t ? [t] : [], false)
  })
const payment = cardRule(rate, rateSearch, { owns: child => child.paying })
const payRate = ask({ card: rate, choose: 'payment' },
  ({ g, p, n }: Amount) => g.yes(C, {
    prompt: msg('Search R&D?'),
    yesTerms: { cost: msg('Pay {0}₡', n), effect: msg('Add a card to HQ') },
    no: L.text('Runner loses {credits}', { credits: L.credits(Math.min(n, g.runner.credits)) }),
  }, p),
  function* ({ g, p, n }, yes): Flow {
    if (yes) return yield* payment.resolve({ g, p }, g.fund(C, n, { purpose: 'ability', target: p }))
    g.gain(R, -Math.min(g.runner.credits, n), p)
  })
const hike = ask({ card: rate, choose: 'amount' },
  ({ g, p }: CardContext) => {
    const funds = g.money(C, 'ability', p)
    // Above both pools the Corp cannot pay and the Runner loses their whole pool.
    const choices = amounts(Math.max(g.runner.credits, funds + 1)).map(o => {
      const n = o.mode, loss = Math.min(n, g.runner.credits)
      return { ...o, ...labeled(n <= funds
        ? msg('Corp pays {0}₡ to search or you lose {1}₡', n, loss)
        : joinMessages([msg('{0}', opaque('X = ' + n)), msg('Lose {0}₡', loss)])) }
    })
    // With an empty pool the Runner can deny the search for free.
    return g.choose(R, msg('Set the price for the Corp’s R&D search'),
      suggestAmount(choices, g.runner.credits ? 1 : funds + 1), p)
  },
  function* ({ g, p }, n): Flow {
    if (n <= g.money(C, 'ability', p)) return yield* payRate({ g, p, n })
    g.gain(R, -Math.min(g.runner.credits, n), p)
  })

const crunch = 'reboot_crunch_time'
const fetchIce = ask({ card: crunch, choose: 'ice' },
  ({ g, p, pile }: CardContext & { pile: 'deck' | 'discard' }) => g.pick(C, msg('Add a card to HQ'),
    g.corp[pile].filter(t => t.card.type === 'ice' && (t.card.cost ?? 0) <= 6), pile === 'deck', p, { verb: 'To HQ' }),
  function* ({ g, p, pile }, t) {
    if (pile === 'deck') searchToHQ(g, t ? [t] : [], true)
    else if (t) {
      g.revealCards(C, [t], { by: p })
      g.move(t, 'hand')
    }
  })
const choosePile = ask({ card: crunch, choose: 'pile' },
  ({ g, p }: CardContext) => g.choose(C, cardName(p), [
    { value: 'deck', ...labeled(msg('R&D')) },
    { value: 'discard', ...labeled(msg('Archives')) },
  ], p, 'mode'),
  function* (d, choice): Flow {
    return yield* fetchIce({ ...d, pile: choice ? 'discard' : 'deck' })
  })

const mise = 'reboot_mise_en_place'
const recycle = shuffleIntoRD(mise, 'hand', (_d: CardContext) => ({ count: 1 }))
const order = defineRDOrder(mise, C, { inPlace: true })
type Preparation = CardContext & { ice?: Piece; paid?: true }
const prepare = cardRule(mise, function* (d: Preparation): Flow {
  const { g, p } = d
  if (d.paid) return yield* purge(g, p)
  if (d.ice?.zone === 'discard') return yield* g.installAndRez(d.ice, Infinity)
  if (!d.ice) yield* recycle({ g, p })
}, (child, d) => d.ice ? child.trash && !d.paid
  : child.pays(C, d.p, 1, 'ability') ? { paid: true } : child.draw && !d.paid)
const reinstall = ask({ card: mise, choose: 'ice' },
  ({ g, p }: CardContext) => g.pick(C, msg('Trash ice'),
    defenses(g).filter(t => t.rezzed && !g.mod('corpCannotTrash', t)), false, p),
  function* (d, ice): Flow {
    if (ice) return yield* prepare.resolve({ ...d, ice }, d.g.trashMany([ice], C))
  })
const preparation = defineModes(mise, 'play', (g, p) => ({
  draw: {
    ...labeled(msg('Draw 1, then shuffle 1 from HQ into R&D')),
    warning: drawWarning(g, 1),
    during: child => child.card === mise || child.choice === 'recycle',
    effect: (g, p) => prepare.resolve({ g, p }, g.draw(C, 1)),
  },
  reinstall: {
    ...labeled(joinMessages([msg('Trash ice'), msg('Install and rez for free')])),
    warning: () => defenses(g).some(t => t.rezzed && !g.mod('corpCannotTrash', t)) ? undefined : msg('No eligible ice'),
    during: child => child.choice === 'ice' || child.card === mise || child.mechanic === 'install-and-rez',
    effect: (g, p) => reinstall({ g, p }),
  },
  arrange: {
    ...labeled(msg('Look at the top 3 cards of R&D')),
    during: child => child.choice === 'arrange-rd',
    effect: function* (g, p) {
      const top = g.corp.deck.slice(0, 3)
      g.lookAtTop(C, top)
      yield* order({ g, top, source: p })
    },
  },
  purge: {
    ...labeled(joinMessages([msg('Pay {0}₡', 1), msg('Purge virus counters')])),
    warning: () => needPayment(g, C, 1, 'ability', p),
    during: child => child.card === mise || child.event === 'purge',
    effect: function* (g, p) {
      if (g.money(C, 'ability', p) >= 1)
        return yield* prepare.resolve({ g, p, paid: true }, g.fund(C, 1, { purpose: 'ability', target: p }))
    },
  },
}))

export const rebootCorpOps: Record<string, Definition> = {
  reboot_next_level_clearance: {
    ai: { placeCounters: { amount: 3, trashRezzed: 'next' } },
    play: (g, p) => nextIce({ g, p }),
  },
  reboot_microtransactions: {
    ai: { refill: { credits: 8 }, incomeFromGrip: 'subtract' },
    play: (g, p) => microtransactions.resolve({ g, p }, g.gainFrom(p, 8)),
  },
  reboot_retrospective: {
    ai: { refill: { credits: 7 }, incomePerScoredTitle: true },
    play: (g, p) => g.gainFrom(p, 7 + new Set(g.corp.scored.map(t => t.card.title)).size),
  },
  reboot_due_diligence: { ai: { playFromDeck: 'gray ops' }, playRestriction: needTag, play: (g, p) => diligence({ g, p }) },
  reboot_carrington_flare: {
    ai: { directDamage: { base: 2, type: 'net' } },
    remembersRuns: true, removeAfterPlay: true,
    playRestriction: g => g.flags.lastRuns ? undefined : msg('The Runner must have run last turn.'),
    play: net(2),
  },
  reboot_double_down: {
    ai: { scoreTransferPerAdvance: 1 },
    on: { score: (g, p, t) => doubleDown.resolve({ g, p, n: t!.marks.advanced || 0 }, g.trash(p)) },
  },
  reboot_natural_monopoly: { ai: { refill: { credits: 20 } }, play: gain(20) },
  reboot_rate_hike: { ai: { pricedSearch: true }, play: (g, p) => hike({ g, p }) },
  reboot_dark_pool: {
    ai: { playFromDeck: 'transaction' },
    strength: g => Math.floor(g.corp.credits / 10),
    subs: [
      arrow((g, p) => darkPool({ g, p }), child =>
        child.choice === 'search' || child.choice === 'play-operation' || child.mechanic === 'play'),
      when(g => g.corp.credits >= 20, end),
    ],
  },
  reboot_mise_en_place: { ai: { setupModes: true, rdTop: 'order' }, modes: preparation, play: (g, p) => preparation(g, p, 2) },
  reboot_crunch_time: { ai: { fetchIce: 6 }, play: (g, p) => choosePile({ g, p }) },
}
