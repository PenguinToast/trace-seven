import { isTagged } from '../../requirements.ts'
import { choiceLabels, upfrontModes } from '../modeLabels.ts'
import type { CardContext, Definition, Flow, Game, Piece, RuleChoice } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { labeled, msg } from '../../messages.ts'
import { shuffleIntoRD } from '../shared/selection.ts'
import { hwProg, needLastSuccess, needTag } from '../shared/events.ts'
import { gain, opMoney, tagUnless, trashRunner } from '../shared/gateway.ts'

const avoidSuccessTag = 8

export const operationCards: Record<string, Definition> = {
  seamless_launch: {
    ai: { placeCounters: { amount: 2, olderTarget: true } },
    playWarning: g => [...g.installed('corp'), ...g.rig].some(t => t.installed !== g.serial)
      ? undefined : msg('No eligible installed card'),
    play: function* (g, p) {
      return yield* seamlessLaunchTarget({ g, p })
    },
  },
  sprint: {
    play: function* (g, p) {
      return yield* sprintRule.resolve({ g, p }, g.draw('corp', 3))
    },
  },
  hansei_review: {
    play: function* (g, p) {
      return yield* hanseiReviewRule.resolve({ g, p }, gain(10)(g, p))
    },
  },
  neurospike: {
    damageThreat: { applies: g => g.flags.scoredPoints > g.runner.hand.length },
    playWarning: g => g.flags.scoredPoints ? undefined : msg('{0} damage', 0),
    play: function* (g, p) {
      yield* g.damage(g.flags.scoredPoints || 0, 'net', p)
    },
  },
  predictive_planogram: {
    play: function* (g, p) {
      return yield* planogramOrder({ g, p })
    },
  },
  public_trail: {
    ai: { avoidSuccessTag },
    playRestriction: needLastSuccess, play: tagUnless(avoidSuccessTag),
  },
  government_subsidy: opMoney(15),
  retribution: {
    ai: { tagTarget: 'hardwareOrProgram' },
    playRestriction: needTag,
    playWarning: g => g.rig.some(hwProg)
      ? undefined : msg('Nothing to trash'),
    play: trashRunner('retribution', ['program', 'hardware']),
  },
  hedge_fund: opMoney(9),
}

const seamlessLaunchTarget = ask({ card: 'seamless_launch', choose: 'place-advancement' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Place 2 advancement counters'),
    [...g.installed('corp'), ...g.rig].filter((t) => t.installed !== g.serial),
    false,
    p,
    { purpose: 'advance' },
  ),
  function* ({ g, p }, t): Flow {
    if (t) g.placeAdvancement(t, 2, p)
  })

const sprintRule = cardRule('sprint', function* ({ g, p }: CardContext): Flow {
    yield* sprintRecycle({ g, p })
  }, child => child.draw)

const hanseiReviewRule = cardRule('hansei_review', function* ({ g, p }: CardContext): Flow {
    return yield* hanseiTrash({ g, p })
  }, { owns: child => child.event === 'agendaOpCredit' })

const planogramOrder = ask({ card: 'predictive_planogram', choose: 'credits-or-draw-order' },
  ({ g, p }: CardContext) => {
    const [credits, cards] = upfrontModes.predictive_planogram.choices
    const labels: RuleChoice[] = [
      { value: credits.first, ...labeled(msg('Gain {0}₡', 3)) },
      { value: cards.first, ...labeled(msg('Draw {0} cards', 3)) },
    ]
    if (isTagged(g)) for (const { both } of [credits, cards])
      labels.push({ value: both, ...labeled(choiceLabels.predictive_planogram[both]) })
    return g.choose('corp', isTagged(g) ? msg('Runner tagged. Choose one effect or both.') : msg('Choose one effect'), labels, p, 'mode')
  },
  function* ({ g, p }, i): Flow {
    if (i === 0) return yield* planogramBenefit(g, gain(3)(g, p))
    if (i === 1) return yield* planogramBenefit(g, g.draw('corp', 3))
    if (i === 2) return yield* predictivePlanogramRule.resolve({ first: 'credits', g }, gain(3)(g, p))
    return yield* predictivePlanogramRule.resolve({ first: 'draw', g, p }, g.draw('corp', 3))
  })

const hanseiTrash = ask({ card: 'hansei_review', choose: 'card-to-trash-from-hq' },
  ({ g, p }: CardContext) => g.pick('corp', msg('Trash from HQ'), g.corp.hand, false, p, { purpose: 'trash' }),
  function* ({ g }, t): Flow {
    if (t) yield* g.trash(t)
  })

// A lone benefit and the last benefit of a pair have the same outcome.
// Both can be interrupted by the same reaction as the first of a pair.
function planogramBenefit(g: Game, benefit: Flow) {
  return predictivePlanogramRule.resolve({ g, benefits: 1 }, benefit)
}

type PredictivePlanogramProgress =
  | { g: Game; benefits: 1 }
  | { g: Game; first: 'credits' }
  | { g: Game; p: Piece; first: 'draw' }
const predictivePlanogramRule = cardRule('predictive_planogram', function* (state: PredictivePlanogramProgress): Flow {
  if ('benefits' in state) return
  switch (state.first) {
    case 'credits': {
      const { g } = state
      return yield* planogramBenefit(g, g.draw('corp', 3))
    }
    case 'draw': {
      const { g, p } = state
      return yield* planogramBenefit(g, g.gainFrom(p, 3))
    }
  }
}, {
  owns: child => child.event === 'agendaOpCredit' || child.draw,
  allows: (child, state) => {
    if (!child.draw && child.event !== 'agendaOpCredit') return false
    return 'benefits' in state || { first: child.draw ? 'draw' : 'credits' }
  },
})

const sprintRecycle = shuffleIntoRD('sprint', 'hand', () => ({ count: 2 }))
