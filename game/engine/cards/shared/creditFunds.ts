import { hostedCredits } from './hostedCredits.ts'
import type { CardContext, Definition, Flow } from '../../api.ts'
import { joinMessages, msg, opaque } from '../../messages.ts'

export function depositCredits({ g, p }: CardContext, amount: number): Flow {
  return hostedCredits(g, p, { kind: 'deposit', amount })
}

// C.I. Fund and Algo Trading have independent triggers. The balance
// that qualifies for interest is the balance when that trigger resolves.
export function creditFund(deposit: (ctx: CardContext) => Flow): Definition {
  return {
    when: { turnStart: (g, p) => g.active === p.owner },
    // Below 3 hosted credits, the order cannot change the outcome.
    splitTurnStart: (g, p) => g.cardPoolVersion >= 5 && p.counters.credit >= 3
      ? ['fundDeposit', 'fundInterest'] : undefined,
    on: {
      turnStart: (g, p) => deposit({ g, p }),
      fundDeposit(g, p) {
        p.marks.separateInterest = 1
        return deposit({ g, p })
      },
      fundInterest: (g, p) => hostedCredits(g, p, { kind: 'interest' }),
    },
    orderText: {
      fundDeposit: joinMessages([msg('Credit pool'), msg('Place {0}₡', opaque('0–3'))], ' → '),
      fundInterest: (_g, p) => p.counters.credit >= 6 ? msg('Place {0}₡', 2)
        : joinMessages([msg('Place {0}₡', 2), msg('No effect if resolved now.')]),
    },
  }
}
