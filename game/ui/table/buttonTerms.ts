import { combinedCost, type ActionTerms } from '../../engine/actionTerms.ts'
import { catalogKey, recordedSlot, msg, type Message } from '../../engine/messages.ts'
import { shortClauses } from '../i18n/abilityShort.ts'

// Use printed units only in the cost field. "Pay" in an effect is a
// decision, and "spend and regain" includes a refund. Preserve both.
function price(m: Message): Message {
  const first = m.args?.[0], n = recordedSlot(m, 'n')
  switch (m.key) {
    case 'Spend {0}':
      if (typeof first === 'object') return price(first)
      break
    case 'Pay {0}₡': return { ...m, key: '{0}₡' }
    case 'Trash this card':
    case 'trash this card': return msg('{0}', '[trash]')
    case '{n} power counter':
    case '{n} power counters': if (n !== undefined) return msg('{0} power', n); break
    case '{n} virus counter':
    case '{n} virus counters': if (n !== undefined) return msg('{0} virus', n); break
  }
  return clause(m, price)
}

// Translate whole clauses by key. Descend only through joins, never
// through card names, literal player input or another template's slots.
function clause(m: Message, child: (m: Message) => Message = clause): Message {
  const key = shortClauses.get(m.key)
  if (key) return { ...m, key: catalogKey(key) }
  if (m.args && (m.key === '@join' || m.key === '{first} + {second}')) {
    const args = { ...m.args }
    for (const [k, v] of Object.entries(args)) if (typeof v === 'object') args[k] = child(v)
    return { ...m, args }
  }
  return m
}

// Apply the same wording to active, blocked and prepared card offers.
// The original label, history and break payment calculation stay intact.
export function buttonTerms(terms: ActionTerms): ActionTerms {
  let cost = terms.cost && price(terms.cost)
  let detail = terms.detail && clause(terms.detail)
  if (terms.effect.key === 'Install from your grip for {0}₡ less' &&
      terms.detail?.key === 'Choose a program or hardware from your grip.') detail = msg('Program or hardware')
  if (terms.detail?.key === 'Pay the program’s install cost.') {
    cost = cost ? combinedCost(cost, msg('install cost')) : msg('Install cost')
    detail = undefined
  }
  return { ...terms, effect: clause(terms.effect), cost, detail }
}
