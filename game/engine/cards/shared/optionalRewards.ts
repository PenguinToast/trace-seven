import type { CardContext, Effect } from '../../api.ts'
import { ask, type Offer } from '../../effects.ts'
import { counter } from '../../logMessages.ts'
import { labeled, msg } from '../../messages.ts'
import { addCounters } from './counters.ts'
import { suggestAmount } from './amountSuggestions.ts'

type Reward = CardContext & { n: number; reward: 'credit' | 'virus' | 'power'; copies?: number }
const reward = ask(
  { choose: 'optional-reward' },
  ({ g, p, n, reward, copies }: Reward): Offer<number | boolean> => {
    if (copies && reward !== 'credit') {
      return g.choose(
        p.owner,
        msg('Choose how many counters to place'),
        [
          { value: 0, mode: 0, ...labeled(msg('Decline')) },
          ...suggestAmount(Array.from({ length: copies }, (_, i) => ({
            value: i + 1, mode: i + 1, ...labeled(counter((i + 1) * n, reward)),
          })), copies),
        ],
        p,
      )
    }
    return g.yes(p.owner, reward === 'credit' ? msg('Gain {0} credits', n) : msg('+{0}', counter(n, reward)), p)
  },
  function* ({ g, p, n, reward }, accepted) {
    for (let i = 0; i < Number(accepted); i++) {
      if (typeof accepted === 'number') g.usedOptional(p.owner, p)
      if (reward === 'credit') g.gain(p.owner, n, p)
      else addCounters(g, p, reward, n)
    }
  },
)
export function mayGain(kind: Reward['reward'], n = 1): Effect {
  const effect: Effect = (g, p) => reward({ g, p, n, reward: kind })
  if (kind !== 'credit') effect.repeatCounters = (g, p, copies) => reward({ g, p, n, reward: kind, copies })
  return effect
}
