import type { Language } from '../i18n/translator.ts'
import { AmbiguousCard } from '../deckText.ts'
import type { Message } from '../../engine/messages.ts'
import { prettify, typeLabel } from '../cards/labels.ts'

export function importProblem(message: string | Message | AmbiguousCard, { t, translate, card, list }: Language) {
  if (message instanceof AmbiguousCard) {
    const choices = message.choices.map(c =>
      card(c).title + ' (' + c.code + ') — ' + typeLabel(c.type, t) + ' · ' + t(prettify(c.set)))
    return t('Several cards share this name. Add a printing code in parentheses. {choices}', { choices: list(choices, 'disjunction') })
  }
  return typeof message === 'string' ? t(message) : translate(message)
}
