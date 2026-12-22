import { setDerezzed } from '../../pieces.ts'
import { tagCount } from '../../requirements.ts'
import { activated } from '../../activated.ts'
import { addCounters } from '../shared/counters.ts'
import { placeOnDeck } from '../shared/deck.ts'
import { expend } from '../shared/expend.ts'
import { ask, cardRule } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { cardName, labeled, msg } from '../../messages.ts'
import { abilityOffer, termsOffer } from '../../actionTerms.ts'
import { trashSelf } from '../shared/abilityRules.ts'
import { risk } from '../../encounterData.ts'
import { orderAs } from '../../api.ts'
import type { CardContext, Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import { central } from '../../state.ts'
import { defineRDOrder } from '../shared/events.ts'
import * as corpTiming from '../shared/corpTiming.ts'
import {
  arrow,
  attacked,
  bounce,
  click,
  defenses,
  end,
  expel,
  gainThen,
  installFrom,
  lockAccess,
  is,
  loss,
  mayDraw,
  net,
  oncePass,
  payEnd,
  payOr,
  purge,
  swapIce,
  tag,
  trash,
  upAll,
} from '../shared/ice.ts'

const shuffleCard: Effect = function* (g, p) {
  return yield* sleipnirRecycle({ g, p })
}

const gainDraw = gainThen(1, mayDraw())
const swapClicks = 1

type Tocsin = { g: Game; p: Piece; subtype: 'barrier' | 'sentry' }
const searchIce: Effect = (g, p) => searchSubtype({ g, p, subtype: 'barrier' })

function* searchSubtype(data: Tocsin): Flow {
  return yield* tocsinIce(data)
}

const tocsinIce = ask({ card: 'tocsin', choose: 'ice-to-reveal-from-rd' },
  ({ g, p, subtype }: Tocsin) => g.pick(
    'corp',
    msg('Search R&D for a {0}', msg(subtype)),
    g.corp.deck.filter((t) => is(t, subtype)),
    true,
    p,
    { declineLabel: msg('Skip {0}', msg(subtype)), verb: 'Reveal' },
  ),
  function* ({ g, p, subtype }, q?: Piece): Flow {
    if (q) {
      g.revealCards('corp', [q])
      g.move(q, 'hand')
    }
    if (subtype === 'barrier') return yield* searchSubtype({ g, p, subtype: 'sentry' })
    g.shuffle('corp')
  })

const ezamOffer = abilityOffer({ effect: msg('Swap with another piece of ice'), cue: 'move' }, swapClicks)
const eventHorizonOffer = termsOffer({ effect: msg('End the run'), cost: trashSelf.cost })

export const iceCards: Record<string, Definition> = {
  ansel_2_0: {
    iceBreakCost: -2, iceBreakCount: 2,
    subs: [
      trash,
      function* (g, p) {
        return yield* anselHeap({ g, p })
      },
      installFrom(true),
      end,
    ],
  },
  reverb: { ai: { discountPerIce: { unrezzed: true } },
    cost: (g, p) => -defenses(g).filter((q) => q !== p && !q.rezzed).length, subs: [end, end] },
  sleipnir: { subs: [mayDraw(), shuffleCard, end] },
  vertigo: {
    ai: { passIce: { noAccessActionWithoutClick: true } },
    demandsRunnerClicks: () => true,
    when: { passIce: (g, p, t) => p === t },

    on: {
      passIce: oncePass(function* (g, p) {
        if (g.runner.clicks === 0 && g.run) {
          if (!g.run.accessLock) g.log(L.source(p, L.msg('No clicks left. Runner can’t steal or trash Corp cards this run.')))
          yield* lockAccess(g, p)
        }
      }),
    },
    subs: [click],
  },
  ezam: {
    abilities: activated({
      terms: ezamOffer.terms!,
      clicks: swapClicks, need: g => defenses(g).length > 1 ? undefined : msg('Requires another piece of ice.'),
    }, (g, p) => [
      {
        kind: 'ability',
        card: p.uid,
        ...ezamOffer, pickVerb: 'Swap',
        singleClick: true,
        exec: function* () {
          return yield* ezamSwap({ g, p })
        },
      },
    ]),
    subs: [
      function* (g, p) {
        const q = g.corp.deck[0]
        if (!q) return
        g.lookAtTop('corp', [q], { publicCount: true })
        return yield* ezamBottom({ g, q })
      },
      upAll(1),
    ],
  },
  knowledge_seeker: {
    ai: { rdTop: 'order' },
    when: { encounterEnd: (g, p, t) => p === t },

    on: {
      encounterEnd: oncePass(function* (g, p) {
        if (p.counters.virus >= 3) {
          return yield* knowledgeSeekerRule.resolve({ action: 'purge', g, p }, purge(g, p))
        }
      }),
    },
    subs: [
      function* (g, p) {
        addCounters(g, p, 'virus')
      },
      arrow(function* (g, p) {
        const options = g.corp.deck.slice(0, 4)
        g.lookAtTop('corp', options, { publicCount: true })
        return yield* knowledgeSeekerRule.resolve({ action: 'arrange', ordered: [], g }, orderKnowledgeSeeker({ g, top: options, source: p }))
      }, child => !!child.card && Reflect.get(child.selection, 'action') === 'arrange'),
      end,
    ],
  },
  lionsmane: {
    subs: [
      net(2),
      payOr('lionsmane', 2, 3, 'net2'),
      risk({ damage: 2 }, function* (g, p) {
        return yield* lionsmaneJackOut({ g, p })
      }),
    ],
  },
  vicsek: {
    subs: [
      arrow(risk({ damagePerTag: true, tag: true }, function* (g, p) {
        const amount = tagCount(g)
        if (amount) {
          return yield* vicsekRule.resolve({ g, arrow: 1, amount }, g.damage(amount, 'net', p))
        }
      }), child => !!child.card || child.tag),
      arrow(risk({ tag: true, selfTrash: true }, function* (g, p) {
        return yield* vicsekRule.resolve({ g, p, arrow: 2 }, g.tag(1))
      }), child => !!child.card || child.trash),
    ],
  },
  grubber: {
    rez: orderAs((_g, p) => central(p.server) ? undefined : 'noTargets', function* (g, p) {
      if (central(p.server)) yield* g.badPublicity(1)
    }),
    subs: [payEnd('grubber', 1, 3), payEnd('grubber', 2, 3)],
  },
  lethe: {
    when: { bypass: (g, p, t) => p === t, fullBreak: (g, p) => g.run?.ice === p },
    on: { bypass: tag(), fullBreak: tag() },
    subs: [
      function* (g, p) {
        return yield* letheCard({ g, p })
      },
      bounce,
    ],
  },
  paywall: { encounter: loss(1), subs: [payEnd('paywall', 1, 1)] },
  event_horizon: {
    smartStop: corpTiming.endRunWindow,

    abilities: activated({
      terms: eventHorizonOffer.terms,
      need: (g, p) => attacked(g, p) ? undefined : msg('Only during a run on this server.'),
    }, (g, p) => [
      {
        kind: 'ability',
        ...eventHorizonOffer,
        card: p.uid,
        exec: function* () {
          return yield* eventHorizonRule.resolve({ g }, trashSelf.pay(g, p))
        },
      },
    ]),
    subs: [payOr('event_horizon', 1, 3, 'trashProgram'), payEnd('event_horizon', 2, 3)],
  },
  flywheel: { ai: { optionalDraw: 1 }, subs: [gainDraw, gainDraw] },
  tocsin: {
    ...expend({ effect: msg('Search R&D for up to 1 barrier and up to 1 sentry and reveal them'), detail: msg('Add those cards to HQ') }, searchIce),
    subs: [loss(2), end, end],
  },
}

const sleipnirRecycle = ask({ card: 'sleipnir', choose: 'shuffle-card-into-rd' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Shuffle a card into R&D'),
    [...g.corp.hand, ...g.corp.discard],
    true,
    p,
    { purpose: 'recycle' },
  ),
  function* ({ g }, q): Flow {
    if (q) {
      g.move(q, 'deck')
      g.shuffle('corp')
    }
  })

const anselHeap = ask({ card: 'ansel_2_0', choose: 'remove-card-from-heap' },
  ({ g, p }: CardContext) => g.pick('corp', msg('Remove a card in the heap from the game'), g.runner.discard, false, p),
  function* ({ g }, t): Flow {
    if (t) yield* expel(g, t)
  })

const ezamSwap = ask({ card: 'ezam', choose: 'swap-with-ice' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Swap with which ice?'),
    defenses(g).filter((t) => t !== p),
    false,
    p,
  ),
  function* ({ g, p }, q): Flow {
    if (q) {
      g.spendClicks('corp', swapClicks, p)
      swapIce(g, p, q, 'corp')
    }
  })

const ezamBottom = ask({ card: 'ezam', choose: 'move-top-card-to-bottom' },
  ({ g, q }: { g: Game; q: Piece }) => g.yes('corp', msg('Put {0} on the bottom of R&D?', cardName(q)), q),
  function* ({ g, q }, answer): Flow {
    if (answer) placeOnDeck(g, q, 'bottom')
  })

type KnowledgeSeekerProgress =
  | CardContext & { action: 'purge' }
  | { g: Game; action: 'arrange'; ordered: Piece[] }
const knowledgeSeekerRule = cardRule('knowledge_seeker', function* (state: KnowledgeSeekerProgress): Flow {
  switch (state.action) {
    case 'purge': {
      const { g, p } = state
      setDerezzed(g, p, 'corp')
      g.logBoard({ kind: 'derez', uid: p.uid }, L.corp(L.text('Corp derezzes {card}', { card: L.card(p) })))
      yield* g.emit('derez', p)
      return
    }
    case 'arrange': {
      const { g } = state
      const order = state.ordered
      for (const q of order.reverse()) g.move(q, 'deck')
      return
    }
  }
}, child =>
  child.event === 'purge' ? { action: 'purge' } :
  child.firing && child.choice === 'arrange-rd' ? { action: 'arrange' } :
  false, undefined, (state, event) => {
  if (state.action === 'arrange' && event.kind === 'ordered') state.ordered = event.cards
})

const orderKnowledgeSeeker = defineRDOrder('knowledge_seeker', 'corp')

const lionsmaneJackOut = ask({ card: 'lionsmane', choose: 'jack-out-or-suffer-damage' },
  ({ g, p }: CardContext) => g.yes('runner', msg('Jack out to avoid 2 net damage?'), p, 'jackOut'),
  function* ({ g, p }, answer): Flow {
    if (answer) yield* g.jackOut()
    else yield* g.damage(2, 'net', p)
  })

type Vicsek = { g: Game; arrow: 1; amount: number } | (CardContext & { arrow: 2 })
const vicsekRule = cardRule('vicsek', function* (state: Vicsek): Flow {
  if (state.arrow === 1) return yield* state.g.tag(state.amount)
  return yield* state.g.trash(state.p)
}, child =>
  !child.firing ? false :
  child.damage ? { arrow: 1 } :
  child.tag ? { arrow: 2 } :
  false)

const letheCard = ask({ card: 'lethe', choose: 'move-from-archives-to-rd' },
  ({ g, p }: CardContext) => g.pick('corp', msg('Move a card from Archives to R&D'), g.corp.discard, true, p),
  function* ({ g, p }, q): Flow {
    if (q) {
      return yield* letheDestination({ g, p, q })
    }
  })

const eventHorizonRule = cardRule('event_horizon', function* ({ g }: { g: Game }): Flow {
  g.endRun()
}, child => child.trash)

const letheDestination = ask({ card: 'lethe', choose: 'top-or-bottom-of-rd' },
  ({ g, p }: { g: Game; p: Piece; q: Piece }) => g.choose(
    'corp',
    msg('Where in R&D?'),
    [
      { value: 'top', ...labeled(msg('Top')) },
      { value: 'bottom', ...labeled(msg('Bottom')) },
    ],
    p,
  ),
  function* ({ g, q }, answer): Flow {
    placeOnDeck(g, q, answer === 0 ? 'top' : 'bottom')
  })
