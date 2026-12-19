import type { CardContext, Effect } from '../../api.ts'
import { ask } from '../../effects.ts'
import { counter } from '../../logMessages.ts'
import { msg } from '../../messages.ts'
import { addCounters } from './counters.ts'

type Reward = CardContext & { n: number; reward: 'credit' | 'virus' | 'power' }
const reward = ask(
  { choose: 'optional-reward' },
  ({ g, p, n, reward }: Reward) =>
    g.yes(p.owner, reward === 'credit' ? msg('Gain {0} credits', n) : msg('+{0}', counter(n, reward)), p),
  function* ({ g, p, n, reward }, yes) {
    if (!yes) return
    if (reward === 'credit') g.gain(p.owner, n, p)
    else addCounters(g, p, reward, n)
  },
)
export const mayGain =
  (kind: Reward['reward'], n = 1): Effect =>
  (g, p) =>
    reward({ g, p, n, reward: kind })
