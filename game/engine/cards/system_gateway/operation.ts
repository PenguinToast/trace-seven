import { shuffleIntoRD } from '../shared/selection.ts'
import { hwProg } from '../shared/events.ts'
import type { Definition } from '../../api.ts'
import { gain, opMoney, tagUnless, trashRunner } from '../shared/gateway.ts'

export const operationCards: Record<string, Definition> = {
  seamless_launch: {
    playWarning: g => [...g.installed('corp'), ...g.rig].some(t => t.installed !== g.serial)
      ? undefined : 'No eligible installed card',
    play: function* (g, p) {
      const t = yield* g.pick(
        'corp',
        'Place 2 advancement counters',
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
      const t = yield* g.pick('corp', 'Trash from HQ', g.corp.hand, false, p, { purpose: 'trash' })
      if (t) yield* g.trash(t)
    },
  },
  neurospike: {
    damageThreat: { applies: g => g.flags.scoredPoints > g.runner.hand.length },
    playWarning: g => g.flags.scoredPoints ? undefined : '0 damage',
    play: function* (g, p) {
      yield* g.damage(g.flags.scoredPoints || 0, 'net', p)
    },
  },
  predictive_planogram: {
    play: function* (g, p) {
      const labels = [
        { value: 'gain', label: 'Gain 3₡' },
        { value: 'draw', label: 'Draw 3 cards' },
      ]
      if (g.runner.tags)
        labels.push(
          { value: 'gain-draw', label: 'Gain 3₡, then draw 3 cards' },
          { value: 'draw-gain', label: 'Draw 3 cards, then gain 3₡' },
        )
      const i = yield* g.choose('corp', g.runner.tags ? 'Runner tagged. Choose one effect or both.' : 'Choose one effect', labels, p, 'mode')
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
      ? undefined : 'Nothing to trash',
    play: trashRunner(['program', 'hardware']),
  },
  hedge_fund: opMoney(9),
}
