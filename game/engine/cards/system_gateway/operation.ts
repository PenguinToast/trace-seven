import type { Definition } from '../../api.ts'
import { add, gain, opMoney, tagUnless, toDeck, trashRunner } from '../shared/gateway.ts'

export const operationCards: Record<string, Definition> = {
  seamless_launch: {
    canPlay: (g) => [...g.installed('corp'), ...g.rig].some((t) => t.installed !== g.serial),
    play: function* (g, p) {
      const t = yield* g.pick(
        'corp',
        'Place 2 advancement counters',
        [...g.installed('corp'), ...g.rig].filter((t) => t.installed !== g.serial),
        false,
        p,
        { purpose: 'advance' },
      )
      if (t) add(t, 'advancement', 2)
    },
  },
  sprint: {
    play: function* (g, p) {
      yield* g.draw('corp', 3)
      yield* toDeck('hand', 2, false)(g, p)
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
    canPlay: (g) => !!g.flags.scoredPoints,
    play: function* (g, p) {
      yield* g.damage(g.flags.scoredPoints || 0, 'net', p)
    },
  },
  predictive_planogram: {
    play: function* (g, p) {
      const labels = [
        { value: 'gain', label: 'Gain 3 credits' },
        { value: 'draw', label: 'Draw 3 cards' },
      ]
      if (g.runner.tags)
        labels.push(
          { value: 'gain-draw', label: 'Both · gain then draw' },
          { value: 'draw-gain', label: 'Both · draw then gain' },
        )
      const i = yield* g.choose('corp', 'Choose the effect', labels, p, 'mode')
      if (i === 0 || i === 2) yield* gain(3)(g, p)
      if (i > 0) yield* g.draw('corp', 3)
      if (i === 3) yield* gain(3)(g, p)
    },
  },
  public_trail: { canPlay: (g) => !!g.flags.lastSuccess, play: tagUnless(8) },
  government_subsidy: opMoney(15),
  retribution: {
    canPlay: (g) => !!g.runner.tags && g.rig.some((p) => ['program', 'hardware'].includes(p.card.type)),
    play: trashRunner(['program', 'hardware']),
  },
  hedge_fund: opMoney(9),
}
