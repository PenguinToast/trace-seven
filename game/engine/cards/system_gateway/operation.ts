import { labeled, msg } from '../../messages.ts'
import { shuffleIntoRD } from '../shared/selection.ts'
import { hwProg } from '../shared/events.ts'
import type { Definition } from '../../api.ts'
import { gain, opMoney, tagUnless, trashRunner } from '../shared/gateway.ts'

export const operationCards: Record<string, Definition> = {
  seamless_launch: {
    playWarning: g => [...g.installed('corp'), ...g.rig].some(t => t.installed !== g.serial)
      ? undefined : msg('No eligible installed card'),
    play: function* (g, p) {
      const t = yield* g.pick(
        'corp',
        msg('Place 2 advancement counters'),
        [...g.installed('corp'), ...g.rig].filter((t) => t.installed !== g.serial),
        false,
        p,
        { purpose: 'advance' },
      )
      if (t) g.placeAdvancement(t, 2, p)
    },
  },
  sprint: {
    play: function* (g, p) {
      yield* g.draw('corp', 3)
      yield* shuffleIntoRD(g, p, 'hand', 2)
    },
  },
  hansei_review: {
    play: function* (g, p) {
      yield* gain(10)(g, p)
      const t = yield* g.pick('corp', msg('Trash from HQ'), g.corp.hand, false, p, { purpose: 'trash' })
      if (t) yield* g.trash(t)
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
      const i = yield* g.choose('corp', g.runner.tags ? msg('Runner tagged. Choose one effect or both.') : msg('Choose one effect'), labels, p, 'mode')
      if (i === 0 || i === 2) yield* gain(3)(g, p)
      if (i > 0) yield* g.draw('corp', 3)
      if (i === 3) yield* gain(3)(g, p)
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
