import type { Definition, Flow, Game, Piece } from '../../api.ts'
import { after, follow, resolved } from '../../effects.ts'
import { labeled, msg } from '../../messages.ts'
import { shuffleIntoRD } from '../shared/selection.ts'
import { hwProg } from '../shared/events.ts'
import { gain, opMoney, tagUnless, trashRunner } from '../shared/gateway.ts'

export const operationCards: Record<string, Definition> = {
  seamless_launch: {
    playWarning: g => [...g.installed('corp'), ...g.rig].some(t => t.installed !== g.serial)
      ? undefined : msg('No eligible installed card'),
    play: function* (g, p) {
      return yield* follow(g.pick(
        'corp',
        msg('Place 2 advancement counters'),
        [...g.installed('corp'), ...g.rig].filter((t) => t.installed !== g.serial),
        false,
        p,
        { purpose: 'advance' },
      ), seamlessLaunchPlayAfterPick, { g, p })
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
      const labels = [
        { value: 'gain', ...labeled(msg('Gain {0}₡', 3)) },
        { value: 'draw', ...labeled(msg('Draw {0} cards', 3)) },
      ]
      if (g.runner.tags)
        labels.push(
          { value: 'gain-draw', ...labeled(msg('Gain {0}₡, then draw {1} cards', 3, 3)) },
          { value: 'draw-gain', ...labeled(msg('Draw {0} cards, then gain {1}₡', 3, 3)) },
        )
      return yield* follow(g.choose('corp', g.runner.tags ? msg('Runner tagged. Choose one effect or both.') : msg('Choose one effect'), labels, p, 'mode'), predictivePlanogramPlayAfterChoose, { g, p })
    },
  },
  public_trail: { canPlay: (g) => !!g.flags.lastSuccess, play: tagUnless(8) },
  government_subsidy: opMoney(15),
  retribution: {
    canPlay: (g) => !!g.runner.tags,
    playWarning: g => g.rig.some(hwProg)
      ? undefined : msg('Nothing to trash'),
    play: trashRunner(['program', 'hardware']),
  },
  hedge_fund: opMoney(9),
}

const seamlessLaunchPlayAfterPick = after('seamless_launch', 'play-after-pick',
  function* ({ g, p }: { g: Game; p: Piece }, t: Piece | undefined): Flow {
    if (t) g.placeAdvancement(t, 2, p)
  })

const sprintPlayAfterDraw = after('sprint', 'play-after-draw',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    yield* shuffleIntoRD(g, p, 'hand', 2)
  })

const hanseiReviewPlayAfterGain10 = after('hansei_review', 'play-after-gain10',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    return yield* follow(g.pick('corp', msg('Trash from HQ'), g.corp.hand, false, p, { purpose: 'trash' }), hanseiReviewPlayAfterPick, { g })
  })

const predictivePlanogramPlayAfterChoose = after('predictive_planogram', 'play-after-choose',
  function* ({ g, p }: { g: Game; p: Piece }, i: number): Flow {
    return yield* follow(i === 0 || i === 2 ? gain(3)(g, p) : resolved(), predictivePlanogramPlayAfterGain3, { g, p, i })
  })

const hanseiReviewPlayAfterPick = after('hansei_review', 'play-after-pick',
  function* ({ g }: { g: Game }, t: Piece | undefined): Flow {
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
