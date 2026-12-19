import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import { joinMessages, msg, opaque } from '../../messages.ts'

function interest(g: Game, p: Piece) {
  if (p.counters.credit >= 6) g.store(p, 2)
}

export function* depositCredits({ g, p }: CardContext, n: number): Flow {
  if (n) {
    g.gain(p.owner, -n, p)
    g.store(p, n)
  }
  // Older in-flight deposits include their own interest step.
  if (!p.marks.separateInterest) interest(g, p)
  delete p.marks.separateInterest
}

// C.I. Fund and Algo Trading have independent triggers. The balance
// that qualifies for interest is the balance when that trigger resolves.
export function creditFund(deposit: (ctx: CardContext) => Flow): Definition {
  return {
    when: { turnStart: (g, p) => g.active === p.owner },
    // Below 3 hosted credits, the order cannot change the outcome.
    splitTurnStart: (g, p) => (g.cardPoolVersion ?? 4) >= 5 && p.counters.credit >= 3
      ? ['fundDeposit', 'fundInterest'] : undefined,
    on: {
      turnStart: (g, p) => deposit({ g, p }),
      fundDeposit(g, p) {
        p.marks.separateInterest = 1
        return deposit({ g, p })
      },
      fundInterest: function* (g, p) { interest(g, p) },
    },
    orderText: {
      fundDeposit: joinMessages([msg('Credit pool'), msg('Place {0}₡', opaque('0–3'))], ' → '),
      fundInterest: (_g, p) => p.counters.credit >= 6 ? msg('Place {0}₡', 2)
        : joinMessages([msg('Place {0}₡', 2), msg('No effect if resolved now.')]),
    },
  }
}
