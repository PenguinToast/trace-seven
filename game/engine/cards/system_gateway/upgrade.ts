import { after, follow } from '../../effects.ts'
import { labeled, msg } from '../../messages.ts'
import type { Message } from '../../messages.ts'
import { trashFromHand } from '../shared/selection.ts'
import { optionalWhen, orderAs } from '../../api.ts'
import type { Definition, Flow, Game, Piece } from '../../api.ts'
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
        return yield* follow(g.choose('runner', prompt, labels, p, 'mode'), manegarmSkunkworksOnApproachServerAfterChoose, { g, p, labels })
      },
    },
  },
  anoetic_void: {
    approachCost: { cards: 2, credits: 2 },
    when: { approachServer: attacked },
    on: {
      approachServer: optionalWhen(g => !g.run!.ended && g.corp.hand.length >= 2 && g.money('corp') >= 2, function* (g, p) {
        return yield* follow(g.yes('corp', {
          prompt: msg('Pay 2₡ and trash 2 cards from HQ to end the run?'),
          yes: msg('Pay 2₡ and choose cards'), no: msg('Decline'),
        }, p), anoeticVoidOnApproachServerAfterYes, { g, p })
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
        return yield* follow(g.yes('corp', msg('Search R&D for a non-agenda?'), p), malapertDataVaultOnScoreAfterYes, { g, p })
      }),
    },
  },
}

const manegarmSkunkworksOnApproachServerAfterChoose = after('manegarm_skunkworks', 'on-approach-server-after-choose',
  function* ({ g, p, labels }: { g: Game; p: Piece; labels: ({ label: string; labelMessage: Message; value: string; } | { clickCost: number; label: string; labelMessage: Message; value: string; } | { creditCost: number; label: string; labelMessage: Message; value: string; })[] }, answer: number): Flow {
    const chosen = labels[answer]
    if (chosen.value === 'pay') yield* g.fund('runner', toll)
    else if (chosen.value === 'click') g.spendClicks('runner', 2, p)
    else g.endRun()
  })

const anoeticVoidOnApproachServerAfterYes = after('anoetic_void', 'on-approach-server-after-yes',
  function* ({ g, p }: { g: Game; p: Piece }, answer: boolean): Flow {
    if (answer) {
      return yield* follow(g.fund('corp', 2), anoeticVoidOnApproachServerAfterFund, { g, p })
    }
  })

const malapertDataVaultOnScoreAfterYes = after('malapert_data_vault', 'on-score-after-yes',
  function* ({ g, p }: { g: Game; p: Piece }, answer: boolean): Flow {
    if (answer) {
      return yield* follow(g.pick(
        'corp',
        msg('Reveal 1 non-agenda'),
        g.corp.deck.filter((x) => x.card.type !== 'agenda'),
        true,
        p,
      ), malapertDataVaultOnScoreAfterPick, { g })
    }
  })

const anoeticVoidOnApproachServerAfterFund = after('anoetic_void', 'on-approach-server-after-fund',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    return yield* follow(trashFromHand(g, p, 2, { hint: msg('You paid 2₡. Trash these cards to end the run.') }), anoeticVoidOnApproachServerAfterTrashFromHand, { g })
  })

const malapertDataVaultOnScoreAfterPick = after('malapert_data_vault', 'on-score-after-pick',
  function* ({ g }: { g: Game }, q: Piece | undefined): Flow {
    if (q) {
      g.revealCards('corp', [q])
      g.move(q, 'hand')
    }
    g.shuffle('corp')
  })

const anoeticVoidOnApproachServerAfterTrashFromHand = after('anoetic_void', 'on-approach-server-after-trash-from-hand',
  function* ({ g }: { g: Game }): Flow {
    g.endRun()
  })
