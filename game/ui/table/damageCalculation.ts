import { opaque, joinMessages, msg } from '../../engine/messages.ts'
import type { DamageHit } from '../../types.ts'

// Compare the card's quote with resolved damage, including prevention.
export function damageCalculationMessage({ formula, amount }: DamageHit) {
  if (!formula) return
  const { base, bonus, reason } = formula
  const change = amount - base - bonus
  const quote = reason === 'advancement' ? msg('{0} base + {1} from advancement', base, bonus)
    : reason === 'power spent' ? msg('{0} base + {1} from power spent', base, bonus)
    : msg('{0} base + {1} from {2}', base, bonus, opaque(reason))
  return !change ? quote : change < 0 ? joinMessages([quote, msg('{0} prevented', -change)], ' − ')
    : joinMessages([quote, msg('{0} extra', change)], ' + ')
}
