import { choiceLabels } from '../modeLabels.ts'
import { describe, gainCredits } from '../../actionTerms.ts'
import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import { ask, resolved, cardRule } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { labeled, msg } from '../../messages.ts'
import { derez } from '../shared/extras.ts'
import { selectCards } from '../shared/selection.ts'
import { C, R, actionChange, advance, defineRDOrder, defended, needTag, ice, defineInstall, cultivateSteps } from '../shared/events.ts'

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
    ai: { rdTop: 'order' },
    play: function* (g) {
      const topCards = g.corp.deck.slice(0, 5)
      if (!topCards.length) return
      g.log(L.event(L.text('Top of {server}', { server: L.msg('R&D') }), L.list(topCards)), C)
      return yield* cultivateTrash({ g, topCards })
    },
  },
  unleash: {
    ai: { tagTarget: 'ice' },
    playRestriction: needTag,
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
    playRestriction: g => g.flags.scoredOlder ? undefined
      : msg('Play only if you scored an agenda this turn that you did not install this turn.'),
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
      return yield* vultureFundRule.resolve({ g, p }, g.badPublicity(1))
    },
  },
}

const caveatRewards = [
  { value: 'lose-click', credits: 6, change: -1, detail: msg('Runner gets 1 fewer click next turn.') },
  { value: 'gain-click', credits: 10, change: 1, detail: msg('Runner gets 1 extra click next turn.') },
] as const
const caveatReward = ask({ card: 'caveat_emptor', choose: 'credits-and-runner-clicks' },
  ({ g, p }: CardContext) => g.choose(
    C,
    msg('Adjust the Runner’s next turn'),
    caveatRewards.map(({ value, credits, detail }) => ({
      value, ...describe(choiceLabels.caveat_emptor[value], { ...gainCredits(credits), detail }),
    })),
    p,
  ),
  function* ({ g, p }, index): Flow {
    const { change, credits } = caveatRewards[index]
    return yield* caveatEmptorRule.resolve({ g, p, change }, g.gainFrom(p, credits))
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
  return yield* reallocRule.resolve({ action: 'income', g, p, ice, remaining: rest }, g.gainFrom(p, ice.card.cost ?? 0))
}

type ReallocProgress =
  | Realloc & { ice: Piece; action: 'income' }
  | Realloc & { action: 'derez' }
const reallocRule = cardRule('realloc', function* (state: ReallocProgress): Flow {
  switch (state.action) {
    case 'income': {
      const { ice, ...data } = state
      const reactions = derez(data.g, ice, data.p)
      if (!data.remaining.length) return yield* reactions
      return yield* reallocRule.resolve({ ...data, action: 'derez' }, reactions)
    }
    case 'derez': {
      return yield* derezNext(state)
    }
  }
}, { owns: child =>
  child.event === 'agendaOpCredit' ? { action: 'income' } :
  child.event === 'derez' ? { action: 'derez' } :
  false })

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
    return yield* cultivateRule.resolve({ action: 'trash', g, topCards, discarded }, discarded ? g.trash(discarded) : resolved())
  })

const unleashRez = ask({ card: 'unleash', choose: 'ice-to-rez-for-free' },
  ({ g }: { g: Game }) => g.pick(
    C,
    msg('Rez a piece of ice for free'),
    g.installed(C).filter((t) => ice(t) && !t.rezzed),
  ),
  function* ({ g }, q): Flow {
    if (!q) return
    return yield* unleashRule.resolve({ g, q }, g.rez(q, Infinity))
  })

const scapegoatMode = ask({ card: 'scapegoat', choose: 'remove-bad-publicity-or-shuffle-card' },
  ({ g, p }: CardContext) => g.choose(
    R,
    msg('Choose what the Corp gets to do'),
    [
      { value: 'publicity', ...labeled(msg('Remove {0} bad publicity', Math.min(g.corp.badPub, 2))) },
      { value: 'shuffle', ...describe(g.rig.length ? 'Corp picks 1 installed card to shuffle into your stack' : 'Shuffle into stack · nothing installed', {
        effect: msg('Shuffle 1 installed card into your stack'),
        detail: msg(g.rig.length ? 'Corp chooses' : 'No eligible installed card'),
      }) },
    ],
    p,
  ),
  function* ({ g }, answer): Flow {
    if (answer) return yield* scapegoatCard({ g })
    g.removeBadPublicity(2)
  })

const reanimationIce = ask({ card: 'reanimation_protocol', choose: 'ice-to-install-and-rez-from-archives' },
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
    return yield* reanimationProtocolRule.resolve({ g, q }, g.installAndRez(q, 10))
  })

const vultureFundRule = cardRule('vulture_fund', function* ({ g, p }: { g: Game; p: Piece }): Flow {
  yield* g.emit('agendaOpCredit', p)
}, { owns: child => child.event === 'badPub' })

const caveatEmptorRule = cardRule('caveat_emptor', function* ({ g, p, change }: CardContext & { change: number }): Flow {
    actionChange(g, p, change)
  }, { owns: child => child.event === 'agendaOpCredit' })

type CultivateProgress =
  | Cultivate & { action: 'trash' }
  | { g: Game; action: 'arrange'; ordered: Piece[] }
const cultivateRule = cardRule('cultivate', function* (state: CultivateProgress): Flow {
  switch (state.action) {
    case 'trash': {
      const { g, topCards, discarded } = state
      return yield* cultivateHqCard({ g, topCards, discarded })
    }
    case 'arrange': {
      const { g } = state
      const order = state.ordered
      for (const t of order.reverse()) g.move(t, 'deck')
      return
    }
  }
}, { owns: child =>
  child.trash ? { action: 'trash' } :
  child.choice === 'arrange-rd' ? { action: 'arrange' } :
  false }, undefined, (state, event) => {
  if (state.action === 'arrange' && event.kind === 'ordered') state.ordered = event.cards
})

const unleashRule = cardRule('unleash', function* ({ g, q }: { g: Game; q: Piece }): Flow {
    const subs = g.subs(q)
    if (q.rezzed && subs.length) {
      return yield* unleashSub({ g, q })
    }
  }, child => child.rez)

const scapegoatCard = ask({ card: 'scapegoat', choose: 'runner-card-to-shuffle' },
  ({ g }: { g: Game }) => g.pick(C, msg('Shuffle a Runner card into the stack'), g.rig, false, undefined, { verb: 'Shuffle in' }),
  function* ({ g }, q): Flow {
    if (q) {
      return yield* scapegoatRule.resolve({ g }, g.uninstall(q, 'deck'))
    }
  })

const reanimationProtocolRule = cardRule('reanimation_protocol', function* ({ g, q }: { g: Game; q: Piece }): Flow {
    if (q.rezzed && !q.card.subtypes.includes('liability')) yield* g.badPublicity(1)
  }, {
    // The install owns the selected copy, including while the Corp is
    // deciding whether to pay an additional rez cost.
    owns: child => (child.mechanic === 'install-and-rez' ||
      child.choice === 'additional-rez-cost' && !child.position.choice.card) && { q: child.selection.p },
  })

const cultivateHqCard = ask({ card: 'cultivate', choose: 'card-to-add-to-hq' },
  ({ g, topCards, discarded }: Cultivate) => {
    const rest = topCards.filter(t => t.zone === 'deck')
    return g.pick(C, msg('Add a card to HQ'), rest, false, undefined, {
      purpose: 'recover', fromTop: rest, verb: 'To HQ', steps: cultivateSteps(topCards.length, discarded?.id),
    })
  },
  function* ({ g, topCards, discarded }, q): Flow {
    if (q) g.move(q, 'hand')
    const top = topCards.filter(t => t.zone === 'deck')
    return yield* cultivateRule.resolve({ action: 'arrange', ordered: [], g }, orderCultivatedCards({ g, top, trashed: discarded?.id, added: q?.id }))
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

const scapegoatRule = cardRule('scapegoat', function* ({ g }: { g: Game }): Flow {
  g.shuffle('runner')
}, child => child.uninstall)

const retirementInstall = defineInstall('retirement_plan', C, ({ g }) => ({
  cards: g.corp.discard.filter(c => c.card.type !== 'upgrade'), optional: false,
}))
