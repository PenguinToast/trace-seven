import { orderAs, type Definition } from '../../api.ts'
import { attacked, trashPair } from '../shared/gateway.ts'

export const upgradeCards: Record<string, Definition> = {
  manegarm_skunkworks: {
    when: { approachServer: attacked },
    on: {
      approachServer: function* (g, p) {
        const toll = 5
        const labels = [
          { value: 'end', label: 'End the run' },
          ...(g.runner.clicks >= 2 ? [{ value: 'click', label: 'Spend 2 clicks', clickCost: 2 }] : []),
          ...(g.money('runner') >= toll ? [{ value: 'pay', label: 'Pay ' + toll + ' credits', creditCost: toll }] : []),
        ]
        const chosen = labels[yield* g.choose('runner', 'Pay to pass Manegarm Skunkworks?', labels, p, 'mode')]
        if (chosen.value === 'pay') yield* g.fund('runner', toll)
        else if (chosen.value === 'click') g.runner.clicks -= 2
        else g.endRun()
      },
    },
  },
  anoetic_void: {
    when: { approachServer: (g, p) => attacked(g, p) && g.corp.credits >= 2 && g.corp.hand.length >= 2 },
    on: {
      approachServer: function* (g, p) {
        if (
          !g.run!.ended &&
          g.corp.hand.length >= 2 &&
          g.corp.credits >= 2 &&
          (yield* g.yes('corp', 'End the run for 2 credits and 2 cards from HQ?', p))
        ) {
          yield* g.fund('corp', 2)
          yield* trashPair(g, p)
          g.endRun()
        }
      },
    },
  },
  amaze_amusements: {
    persistent: { on: ['runEnd'] },
    when: { runEnd: (g, p) => g.run?.server === p.server && !!g.run?.stolen },
    on: {
      runEnd: function* (g) {
        yield* g.tag(2)
      },
    },
  },
  malapert_data_vault: {
    when: { score: (_g, p, t) => !!t?.marks['from:' + p.server] },
    on: {
      score: orderAs('soloChoice', function* (g, p) {
        if (yield* g.yes('corp', 'Search R&D for a non-agenda?', p)) {
          const q = yield* g.pick(
            'corp',
            'Reveal 1 non-agenda',
            g.corp.deck.filter((x) => x.card.type !== 'agenda'),
            true,
            p,
          )
          if (q) {
            g.revealCards('corp', [q])
            g.move(q, 'hand')
          }
          g.shuffle('corp')
        }
      }),
    },
  },
}
