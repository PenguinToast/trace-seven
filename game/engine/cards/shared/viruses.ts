import { type CardContext, type Flow, type Game, type Piece } from '../../api.ts'
import { ask } from '../../effects.ts'
import { sharedVirusPool as pool, viruses } from '../../purge.ts'
import { def } from '../../pieces.ts'
import { msg } from '../../messages.ts'
import { needCounter } from '../../activated.ts'
import { addCounters } from './counters.ts'

export { viruses }
export const needVirus = (g: Game, p: Piece, n = 1) => viruses(g, p) >= n ? undefined : needCounter(p, 'virus', n)

type Payment = CardContext & { n: number; t?: Piece; other?: Piece; breaking?: boolean }
function* finish(data: Payment, q: Piece): Flow {
  const { g, p, n, t, other, breaking } = data
  if (breaking) g.spendBreakCounter(q, 'virus')
  else addCounters(g, q, 'virus', -1, p)
  if (n > 1) return yield* useVirus(g, p, n - 1, t, other, breaking)
  const next = def(p).spentVirus
  if (next) return yield* next(g, p, t, other)
}
const pick = ask({ choose: 'spend-virus-counter' },
  ({ g, p }: Payment) => g.pick('runner', msg('Spend virus counter'), [p, pool(g, p)!], false, p),
  function* (data, q) { if (q) return yield* finish(data, q) })

export function* useVirus(g: Game, p: Piece, n: number, t?: Piece, other?: Piece, breaking?: boolean): Flow {
  const shared = pool(g, p)
  if (!shared && !breaking) {
    addCounters(g, p, 'virus', -n, p)
    const next = def(p).spentVirus
    if (next) return yield* next(g, p, t, other)
    return
  }
  const data = { g, p, n, t, other, breaking }
  if (shared && p.counters.virus > 0 && viruses(g, p) > n) return yield* pick(data)
  return yield* finish(data, shared && !p.counters.virus ? shared : p)
}
