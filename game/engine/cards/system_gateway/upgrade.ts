import { ask, after, follow, result } from '../../effects.ts'
import { labeled, msg } from '../../messages.ts'
import { trashFromHand } from '../shared/selection.ts'
import { optionalWhen, orderAs } from '../../api.ts'
import type { CardContext, Definition, Flow, Game } from '../../api.ts'
import { attacked } from '../shared/gateway.ts'

const toll = 5
export const upgradeCards: Record<string, Definition> = {
  manegarm_skunkworks: {
    approachToll: () => toll,
    demandsRunnerClicks: () => true,
    when: { approachServer: attacked },
    on: {
      approachServer: function* (g, p) {
        return yield* manegarmToll({ g, p })
      },
    },
  },
  anoetic_void: {
    approachCost: { cards: 2, credits: 2 },
    when: { approachServer: attacked },
    on: {
      approachServer: optionalWhen(g => !g.run!.ended && g.corp.hand.length >= 2 && g.money('corp') >= 2, function* (g, p) {
        return yield* anoeticCost({ g, p })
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
        return yield* malapertSearch({ g, p })
      }),
    },
  },
}

function manegarmCosts(g: Game) {
  return [
    { value: 'end', ...labeled(msg('End the run')) },
    ...(g.runner.clicks >= 2 ? [{ value: 'click', ...labeled(msg('Spend 2 clicks')), clickCost: 2 }] : []),
    ...(g.money('runner') >= toll ? [{ value: 'pay', ...labeled(msg('Pay {0} credits', toll)), creditCost: toll }] : []),
  ]
}

const manegarmToll = ask({ card: 'manegarm_skunkworks', choose: 'spend-clicks-pay-or-end-run', clicks: 2, credits: toll },
  ({ g, p }: CardContext) => {
    const labels = manegarmCosts(g)
    const prompt = labels.length === 1 ? msg('Manegarm Skunkworks requires 2 clicks or 5₡ to pass. You can’t pay either cost.') : msg('Pay to pass Manegarm Skunkworks?')
    return g.choose('runner', prompt, labels, p, 'mode')
  },
  function* ({ g, p }, answer): Flow {
    const chosen = manegarmCosts(g)[answer]
    if (chosen.value === 'pay') yield* g.fund('runner', toll)
    else if (chosen.value === 'click') g.spendClicks('runner', 2, p)
    else g.endRun()
  })

const anoeticCost = ask({ card: 'anoetic_void', choose: 'pay-and-trash-to-end-run', credits: 2, cards: 2 },
  ({ g, p }: CardContext) => g.yes('corp', {
    prompt: msg('Pay 2₡ and trash 2 cards from HQ to end the run?'),
    yes: msg('Pay 2₡ and choose cards'), no: msg('Decline'),
  }, p),
  function* ({ g, p }, answer): Flow {
    if (answer) {
      return yield* follow(g.fund('corp', 2), anoeticDiscard, { g, p })
    }
  })

const malapertSearch = ask({ card: 'malapert_data_vault', choose: 'search-rd' },
  ({ g, p }: CardContext) => g.yes('corp', msg('Search R&D for a non-agenda?'), p),
  function* ({ g, p }, answer): Flow {
    if (answer) {
      return yield* malapertReveal({ g, p })
    }
  })

const anoeticDiscard = after({ card: 'anoetic_void', do: 'trash-from-hq', amount: 2 },
  function* ({ g, p }: CardContext): Flow {
    return yield* follow(anoeticTrash({ g, p }), anoeticEndRun, { g })
  })

const malapertReveal = ask({ card: 'malapert_data_vault', choose: 'non-agenda-to-reveal' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Reveal 1 non-agenda'),
    g.corp.deck.filter((x) => x.card.type !== 'agenda'),
    true,
    p,
  ),
  function* ({ g }, q): Flow {
    if (q) {
      g.revealCards('corp', [q])
      g.move(q, 'hand')
    }
    g.shuffle('corp')
  })

const anoeticEndRun = result({ card: 'anoetic_void', do: 'end-run' })

const anoeticTrash = trashFromHand('anoetic_void', () => ({
  count: 2, hint: msg('You paid 2₡. Trash these cards to end the run.'),
}))
