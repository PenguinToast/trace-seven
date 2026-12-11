import { useEarlyAnswer } from '../../earlyChoice.ts'
import { ask, cardRule } from '../../effects.ts'
import { labeled, msg } from '../../messages.ts'
import { trashFromHand } from '../shared/selection.ts'
import { optionalWhen, orderAs } from '../../api.ts'
import type { CardContext, Definition, Flow, Game } from '../../api.ts'
import { attacked } from '../shared/gateway.ts'

const toll = 5
const tollClicks = 2
export const upgradeCards: Record<string, Definition> = {
  manegarm_skunkworks: {
    earlyChoice: { event: 'approachServer', offer: manegarmChoices },
    ai: { approachToll: { credits: toll, clicks: tollClicks } },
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
    earlyChoice: { event: 'approachServer', offer: anoeticChoices },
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

function manegarmCosts(g: Game, allModes = false) {
  return [
    { value: 'end', ...labeled(msg('End the run')) },
    ...(allModes || g.runner.clicks >= tollClicks ? [{ value: 'click', ...labeled(msg('Spend 2 clicks')), clickCost: tollClicks }] : []),
    ...(allModes || g.money('runner') >= toll ? [{ value: 'pay', ...labeled(msg('Pay {0} credits', toll)), creditCost: toll }] : []),
  ]
}

function manegarmChoices({ g, p, allModes }: CardContext & { allModes?: boolean }, mode?: 'preview') {
  const labels = manegarmCosts(g, allModes)
  const prompt = mode === 'preview' ? msg('Spend {0} clicks or pay {1}₡ to keep running?', tollClicks, toll)
    : labels.length === 1 ? msg('Manegarm Skunkworks requires 2 clicks or 5₡ to pass. You can’t pay either cost.') : msg('Pay to pass Manegarm Skunkworks?')
  return g.choose('runner', prompt, labels, p, 'mode')
}

const manegarmToll = ask({ card: 'manegarm_skunkworks', choose: 'spend-clicks-pay-or-end-run' },
  (data: CardContext) => useEarlyAnswer(data, manegarmChoices(data)),
  function* ({ g, p }, answer): Flow {
    const chosen = manegarmCosts(g)[answer]
    if (chosen.value === 'pay') yield* g.fund('runner', toll)
    else if (chosen.value === 'click') g.spendClicks('runner', tollClicks, p)
    else g.endRun()
  })

function anoeticChoices({ g, p }: CardContext) {
  return g.yes('corp', {
    prompt: msg('Pay 2₡ and trash 2 cards from HQ to end the run?'),
    yes: msg('Pay 2₡ and choose cards'), no: msg('Decline'),
  }, p)
}

const anoeticCost = ask({ card: 'anoetic_void', choose: 'pay-and-trash-to-end-run' },
  (data: CardContext) => useEarlyAnswer(data, anoeticChoices(data)),
  function* ({ g, p }, answer): Flow {
    if (answer) {
      return yield* anoeticVoidRule.resolve({ cost: 'credits', g, p }, g.fund('corp', 2))
    }
  })

const malapertSearch = ask({ card: 'malapert_data_vault', choose: 'search-rd' },
  ({ g, p }: CardContext) => g.yes('corp', msg('Search R&D for a non-agenda?'), p),
  function* ({ g, p }, answer): Flow {
    if (answer) {
      return yield* malapertReveal({ g, p })
    }
  })

type AnoeticVoidProgress =
  | CardContext & { cost: 'credits' }
  | { g: Game; cost: 'trash' }
const anoeticVoidRule = cardRule('anoetic_void', function* (state: AnoeticVoidProgress): Flow {
  switch (state.cost) {
    case 'credits': {
      const { g, p } = state
      return yield* anoeticVoidRule.resolve({ cost: 'trash', g }, anoeticTrash({ g, p }))
    }
    case 'trash': {
      const { g } = state
      g.endRun()
      return
    }
  }
}, { owns: child =>
  child.paying ? { cost: 'credits' } :
  child.choice === 'trash-from-hand' || child.trash ? { cost: 'trash' } :
  false })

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

const anoeticTrash = trashFromHand('anoetic_void', () => ({
  count: 2, hint: msg('You paid 2₡. Trash these cards to end the run.'),
}))
