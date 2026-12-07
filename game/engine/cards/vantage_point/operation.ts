import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import { ask, after, follow, resolved, result } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { labeled, msg } from '../../messages.ts'
import { selectCards } from '../shared/selection.ts'
import { C, R, actionChange, advance, defineRDOrder, defended, hasTag, ice, defineInstall, cultivateSteps } from '../shared/events.ts'

export const operationCards: Record<string, Definition> = {
  caveat_emptor: {
    play: function* (g, p) {
      return yield* caveatReward({ g, p })
    },
  },
  realloc: {
    play: function* (g, p) {
      return yield* reallocIce({ g, p })
    },
  },
  retirement_plan: {
    play: function* (g) {
      yield* retirementInstall({ g })
    },
  },
  cultivate: {
    play: function* (g) {
      const topCards = g.corp.deck.slice(0, 5)
      if (!topCards.length) return
      g.log(L.event(L.text('Top of {server}', { server: L.msg('R&D') }), L.list(topCards.map((q) => q.card.title))), C)
      return yield* cultivateTrash({ g, topCards })
    },
  },
  unleash: {
    canPlay: hasTag,
    payExtra: function* (g, p) {
      yield* g.removeTags(1, p)
    },
    play: function* (g) {
      return yield* unleashRez({ g })
    },
  },
  flood_the_market: {
    ai: { protectedRemotePayoff: 'advancement' },
    play: function* (g, p) {
      yield* advance(defended(g))(g, p)
    },
  },
  scapegoat: {
    play: function* (g, p) {
      return yield* scapegoatMode({ g, p })
    },
  },
  myoshu: {
    ai: { scoreAsAgenda: 2 },
    canPlay: (g) => !!g.flags.scoredOlder,
    play: function* (g, p) {
      g.addToScore(p)
    },
    mod: { points: (_g, p, t) => (t === p ? 2 : 0) },
  },
  reanimation_protocol: {
    play: function* (g) {
      return yield* reanimationIce({ g })
    },
  },
  vulture_fund: {
    play: function* (g, p) {
      g.gain(C, 14)
      return yield* follow(g.badPublicity(1), vultureCreditTrigger, { g, p })
    },
  },
}

const caveatReward = ask({ card: 'caveat_emptor', choose: 'credits-and-runner-clicks' },
  ({ g, p }: CardContext) => g.choose(
    C,
    msg('Adjust the Runner’s next turn'),
    [
      { value: 'lose-click', ...labeled(msg('Gain 6₡ · Runner gets 1 fewer click')) },
      { value: 'gain-click', ...labeled(msg('Gain 10₡ · Runner gets 1 extra click')) },
    ],
    p,
  ),
  function* ({ g, p }, more): Flow {
    return yield* follow(g.gainFrom(p, more ? 10 : 6), caveatClicks, { g, p, change: more ? 1 : -1 })
  })

type Realloc = { g: Game; p: Piece; remaining: Piece[] }

const reallocIce = selectCards('realloc',
  ({ g, p }: CardContext) => ({
    side: C, pieces: g.installed(C).filter((c) => ice(c) && c.rezzed), count: 2,
    prompt: msg('Choose 2 pieces of ice to derez'),
    verb: 'Derez', purpose: 'derez',
    gain: 'printedCost',
    hint: msg('Gain the printed rez cost of each in credits.'),
  }),
  ({ g, p }: CardContext, remaining: Piece[]) => derezNext({ g, p, remaining }))

function* derezNext({ g, p, remaining }: Realloc): Flow {
  const [ice, ...rest] = remaining
  if (!ice) return
  return yield* follow(g.gainFrom(p, ice.card.cost ?? 0), reallocDerez, { g, p, ice, remaining: rest })
}

const reallocDerez = after({ card: 'realloc', do: 'derez-ice' }, function* ({ ice, ...data }: Realloc & { ice: Piece }): Flow {
  ice.rezzed = false
  const derez = data.g.emit('derez', ice)
  if (!data.remaining.length) return yield* derez
  return yield* follow(derez, reallocRefund, data)
})
const reallocRefund = after({ card: 'realloc', do: 'refund-remaining-ice-and-derez' }, derezNext)

const orderCultivatedCards = defineRDOrder('cultivate', C, {
  // Cultivate allows the Corp to stop for the last card in manual timing.
  includeLast: true,
  steps: ({ top, trashed, added }) => cultivateSteps(top.length + 2, trashed, added),
})

type Cultivate = { g: Game; topCards: Piece[]; discarded?: Piece }
const cultivateTrash = ask({ card: 'cultivate', choose: 'card-to-trash-from-rd' },
  ({ g, topCards }: { g: Game; topCards: Piece[] }) => g.pick(C, msg('Trash a card from R&D'), topCards, false, undefined, {
    purpose: 'trash', fromTop: topCards, steps: cultivateSteps(topCards.length),
  }),
  function* ({ g, topCards }, discarded): Flow {
    return yield* follow(discarded ? g.trash(discarded) : resolved(), cultivateAddToHq, { g, topCards, discarded })
  })

const unleashRez = ask({ card: 'unleash', choose: 'ice-to-rez-for-free' },
  ({ g }: { g: Game }) => g.pick(
    C,
    msg('Rez a piece of ice for free'),
    g.installed(C).filter((t) => ice(t) && !t.rezzed),
  ),
  function* ({ g }, q): Flow {
    if (!q) return
    return yield* follow(g.rez(q, Infinity), unleashFire, { g, q })
  })

const scapegoatMode = ask({ card: 'scapegoat', choose: 'remove-bad-publicity-or-shuffle-card' },
  ({ g, p }: CardContext) => g.choose(
    R,
    msg('Choose what the Corp gets to do'),
    [
      { value: 'publicity', ...labeled(msg('Remove {0} bad publicity', Math.min(g.corp.badPub, 2))) },
      { value: 'shuffle', ...labeled(msg(g.rig.length ? 'Corp picks 1 installed card to shuffle into your stack' : 'Shuffle into stack · nothing installed')) },
    ],
    p,
  ),
  function* ({ g }, answer): Flow {
    if (answer) return yield* scapegoatCard({ g })
    yield* g.badPublicity(-2)
  })

const reanimationIce = ask({ card: 'reanimation_protocol', choose: 'ice-to-install-and-rez-from-archives', discount: 10 },
  ({ g }: { g: Game }) => g.pick(
    C,
    msg('Install and rez ice from Archives'),
    g.corp.discard.filter(ice),
    false,
    undefined,
    { purpose: 'install' },
  ),
  function* ({ g }, q): Flow {
    if (!q) return
    return yield* follow(g.installAndRez(q, 10), reanimationPublicity, { g, q })
  })

const vultureCreditTrigger = result({ card: 'vulture_fund', do: 'trigger-operation-credit-gain' })

const caveatClicks = after({ card: 'caveat_emptor', do: 'adjust-next-turn-clicks', side: 'runner' },
  function* ({ g, p, change }: CardContext & { change: number }): Flow {
    actionChange(g, p, change)
  })

const cultivateAddToHq = after({ card: 'cultivate', do: 'add-card-to-hq' },
  function* ({ g, topCards, discarded }: Cultivate): Flow {
    return yield* cultivateHqCard({ g, topCards, discarded })
  })

const unleashFire = after({ card: 'unleash', do: 'fire-subroutine', optional: true },
  function* ({ g, q }: { g: Game; q: Piece }): Flow {
    const subs = g.subs(q)
    if (q.rezzed && subs.length) {
      return yield* unleashSub({ g, q })
    }
  })

const scapegoatCard = ask({ card: 'scapegoat', choose: 'runner-card-to-shuffle' },
  ({ g }: { g: Game }) => g.pick(C, msg('Shuffle a Runner card into the stack'), g.rig, false, undefined, { verb: 'Shuffle in' }),
  function* ({ g }, q): Flow {
    if (q) {
      return yield* follow(g.uninstall(q, 'deck'), scapegoatShuffle, { g })
    }
  })

const reanimationPublicity = after({ card: 'reanimation_protocol', do: 'take-bad-publicity-for-rezzed-non-liability', amount: 1 },
  function* ({ g, q }: { g: Game; q: Piece }): Flow {
    if (q.rezzed && !q.card.subtypes.includes('liability')) yield* g.badPublicity(1)
  })

const cultivateHqCard = ask({ card: 'cultivate', choose: 'card-to-add-to-hq' },
  ({ g, topCards, discarded }: Cultivate) => {
    const rest = topCards.filter(t => t.zone === 'deck')
    return g.pick(C, msg('Add a card to HQ'), rest, false, undefined, {
      fromTop: rest, verb: 'To HQ', steps: cultivateSteps(topCards.length, discarded?.id),
    })
  },
  function* ({ g, topCards, discarded }, q): Flow {
    if (q) g.move(q, 'hand')
    const top = topCards.filter(t => t.zone === 'deck')
    return yield* follow(orderCultivatedCards({ g, top, trashed: discarded?.id, added: q?.id }), cultivateOrder, { g })
  })

const unleashSub = ask({ card: 'unleash', choose: 'subroutine-to-fire' },
  ({ g, q }: { g: Game; q: Piece }) => g.choose(
    C,
    msg('Resolve one subroutine?'),
    [
      ...g.subs(q).map((s, i) => ({ value: i, mode: i, ...labeled(msg(s.label)), subEffect: s.effect.subEffect })),
      { value: 'decline', ...labeled(msg('Decline')), mode: 'decline' },
    ],
    q, 'fireSub',
  ),
  function* ({ g, q }, i): Flow {
    const sub = g.subs(q)[i]
    if (sub) return yield* g.fireSub(q, sub)
  })

const scapegoatShuffle = result({ card: 'scapegoat', do: 'shuffle', side: 'runner' })

const cultivateOrder = after({ card: 'cultivate', do: 'return-cards-to-rd-in-order' },
  function* ({ g }: { g: Game }, order: Piece[]): Flow {
    for (const t of order.reverse()) g.move(t, 'deck')
  })

const retirementInstall = defineInstall('retirement_plan', C, ({ g }) => ({
  cards: g.corp.discard.filter(c => c.card.type !== 'upgrade'), optional: false,
}))
