import { labeled, msg } from '../../messages.ts'
import { trashFromHand } from '../shared/selection.ts'
import { optionalWhen, orderAs, type Definition } from '../../api.ts'
import { attacked } from '../shared/gateway.ts'

const toll = 5
export const upgradeCards: Record<string, Definition> = {
  manegarm_skunkworks: {
    approachToll: () => toll,
    demandsRunnerClicks: () => true,
    when: { approachServer: attacked },
    on: {
      approachServer: function* (g, p) {
        const labels = [
          { value: 'end', ...labeled(msg('End the run')) },
          ...(g.runner.clicks >= 2 ? [{ value: 'click', ...labeled(msg('Spend 2 clicks')), clickCost: 2 }] : []),
          ...(g.money('runner') >= toll ? [{ value: 'pay', ...labeled(msg('Pay {0} credits', toll)), creditCost: toll }] : []),
        ]
        const prompt = labels.length === 1 ? msg('Manegarm Skunkworks requires 2 clicks or 5₡ to pass. You can’t pay either cost.') : msg('Pay to pass Manegarm Skunkworks?')
        const chosen = labels[yield* g.choose('runner', prompt, labels, p, 'mode')]
        if (chosen.value === 'pay') yield* g.fund('runner', toll)
        else if (chosen.value === 'click') g.spendClicks('runner', 2, p)
        else g.endRun()
      },
    },
  },
  anoetic_void: {
    approachCost: { cards: 2, credits: 2 },
    when: { approachServer: attacked },
    on: {
      approachServer: optionalWhen(g => !g.run!.ended && g.corp.hand.length >= 2 && g.money('corp') >= 2, function* (g, p) {
        if (yield* g.yes('corp', {
          prompt: msg('Pay 2₡ and trash 2 cards from HQ to end the run?'),
          yes: msg('Pay 2₡ and choose cards'), no: msg('Decline'),
        }, p)) {
          yield* g.fund('corp', 2)
          yield* trashFromHand(g, p, 2, { hint: msg('You paid 2₡. Trash these cards to end the run.') })
          g.endRun()
        }
      }),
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
        if (yield* g.yes('corp', msg('Search R&D for a non-agenda?'), p)) {
          const q = yield* g.pick(
            'corp',
            msg('Reveal 1 non-agenda'),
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
