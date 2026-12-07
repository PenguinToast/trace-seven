import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import { ask, after, follow, resolved } from '../../effects.ts'
import { labeled, msg } from '../../messages.ts'
import { shuffleIntoRD } from '../shared/selection.ts'
import { hwProg } from '../shared/events.ts'
import { gain, opMoney, tagUnless, trashRunner } from '../shared/gateway.ts'

export const operationCards: Record<string, Definition> = {
  seamless_launch: {
    playWarning: g => [...g.installed('corp'), ...g.rig].some(t => t.installed !== g.serial)
      ? undefined : msg('No eligible installed card'),
    play: function* (g, p) {
      return yield* seamlessLaunchPlayTarget({ g, p })
    },
  },
  sprint: {
    play: function* (g, p) {
      return yield* follow(g.draw('corp', 3), sprintPlayAfterDraw, { g, p })
    },
  },
  hansei_review: {
    play: function* (g, p) {
      return yield* follow(gain(10)(g, p), hanseiReviewPlayAfterGain10, { g, p })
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
      return yield* predictivePlanogramPlayChoice({ g, p })
    },
  },
  public_trail: { canPlay: (g) => !!g.flags.lastSuccess, play: tagUnless(8) },
  government_subsidy: opMoney(15),
  retribution: {
    canPlay: (g) => !!g.runner.tags,
    playWarning: g => g.rig.some(hwProg)
      ? undefined : msg('Nothing to trash'),
    play: trashRunner('retribution', ['program', 'hardware']),
  },
  hedge_fund: opMoney(9),
}

const seamlessLaunchPlayTarget = ask('seamless_launch', 'play-target',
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

const sprintPlayAfterDraw = after('sprint', 'play-after-draw',
  function* ({ g, p }: CardContext): Flow {
    yield* sprintRecycle({ g, p })
  })

const hanseiReviewPlayAfterGain10 = after('hansei_review', 'play-after-gain10',
  function* ({ g, p }: CardContext): Flow {
    return yield* hanseiReviewPlayTarget({ g, p })
  })

const predictivePlanogramPlayChoice = ask('predictive_planogram', 'play-choice',
  ({ g, p }: CardContext) => {
    const labels = [
      { value: 'gain', ...labeled(msg('Gain {0}₡', 3)) },
      { value: 'draw', ...labeled(msg('Draw {0} cards', 3)) },
    ]
    if (g.runner.tags)
      labels.push(
        { value: 'gain-draw', ...labeled(msg('Gain {0}₡, then draw {1} cards', 3, 3)) },
        { value: 'draw-gain', ...labeled(msg('Draw {0} cards, then gain {1}₡', 3, 3)) },
      )
    return g.choose('corp', g.runner.tags ? msg('Runner tagged. Choose one effect or both.') : msg('Choose one effect'), labels, p, 'mode')
  },
  function* ({ g, p }, i): Flow {
    return yield* follow(i === 0 || i === 2 ? gain(3)(g, p) : resolved(), predictivePlanogramPlayAfterGain3, { g, p, i })
  })

const hanseiReviewPlayTarget = ask('hansei_review', 'play-target',
  ({ g, p }: CardContext) => g.pick('corp', msg('Trash from HQ'), g.corp.hand, false, p, { purpose: 'trash' }),
  function* ({ g }, t): Flow {
    if (t) yield* g.trash(t)
  })

const predictivePlanogramPlayAfterGain3 = after('predictive_planogram', 'play-after-gain3',
  function* ({ g, p, i }: { g: Game; p: Piece; i: number }): Flow {
    return yield* follow(i > 0 ? g.draw('corp', 3) : resolved(), predictivePlanogramPlayAfterDraw, { g, p, i })
  })

const predictivePlanogramPlayAfterDraw = after('predictive_planogram', 'play-after-draw',
  function* ({ g, p, i }: { g: Game; p: Piece; i: number }): Flow {
    if (i === 3) yield* gain(3)(g, p)
  })

const sprintRecycle = shuffleIntoRD('sprint', 'hand', () => ({ count: 2 }))
