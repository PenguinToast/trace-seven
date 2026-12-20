import { setNames } from '../../catalog.ts'
import { catalogKey } from '../i18n/messages.ts'
import { display } from '../i18n/slots.ts'
import type { Language } from '../i18n/translator.ts'
import { AmbiguousCard } from '../deckText.ts'
import type { Message } from '../../engine/messages.ts'
import { cardLabel } from '../cards/names.ts'
import { prettify, typeLabel } from '../cards/labels.ts'

export function importProblem(message: string | Message | AmbiguousCard, { t, translate, card, list }: Language) {
  if (message instanceof AmbiguousCard) {
    const choices = message.choices.map(c =>
      cardLabel(card(c).title) + ' (' + c.code + ') — ' + typeLabel(c.type, t) + ' · ' + t(catalogKey(setNames[c.set] ?? prettify(c.set))))
    return t('Several cards share this name. Add a printing code in parentheses. {choices}', { choices: display(list(choices, 'disjunction')) })
  }
  return typeof message === 'string' ? t(catalogKey(message)) : translate(message)
}
