import type { Language } from '../i18n/translator.ts'
import { AmbiguousCard } from '../deckText.ts'
import { factionName, prettify, typeLabel } from '../cards/labels.ts'

export function deckIssue(message: string, { t, name, locale, known }: Language) {
  if (locale === 'en') return message
  if (known(message)) return t(message)
  // These slots are known card titles, even when the name is also a verb.
  const unavailable = /^(.+) is unavailable in this version\.$/.exec(message)
  if (unavailable) return t('{0} is unavailable in this version.', { 0: name(unavailable[1]) ?? unavailable[1] })
  const remove = /^Remove (.+) from your (corp|runner) deck\.$/.exec(message)
  if (remove) return t('Remove {0} from your {1} deck.', { 0: name(remove[1]) ?? remove[1], 1: t(prettify(remove[2])) })
  const ban = /^(.+) is banned by (Standard Ban List|Startup Balance Update) (.+)\.$/.exec(message)
  if (ban) return t('{0} is banned by {1}.', { 0: name(ban[1]) ?? ban[1], 1: t(ban[2]) + ' ' + ban[3] })
  const outside = /^(.+) is ineligible for (.+)\.$/.exec(message)
  if (outside) return t('{0} is ineligible for {1}.', { 0: name(outside[1]) ?? outside[1], 1: t(outside[2]) })
  const copies = /^(.+) requires a whole quantity of 1 to (\d+), or remove it\.$/.exec(message)
  if (copies) return t('{0} requires a whole quantity of 1 to {1}, or remove it.', { 0: name(copies[1]) ?? copies[1], 1: copies[2] })
  const locked = /^(.+) is faction-only\.$/.exec(message)
  if (locked) return t('{0} is faction-only.', { 0: name(locked[1]) ?? locked[1] })
  const faction = /^Ampère allows only two different (.+) agendas\.$/.exec(message)
  if (faction) return t('Ampère allows only two different {0} agendas.', { 0: t(factionName(faction[1].replaceAll(' ', '_'))) })
  if (message.startsWith('Unknown card ')) return t('Unknown card') + ' · ' + message.slice(13, -1)
  return t(message)
}

// Network errors share a second sentence. Keep pasted input and unknown
// printing codes literal, even if they contain a card or command name.
export function importProblem(message: string | AmbiguousCard, { t, name, locale, card, list }: Language) {
  if (message instanceof AmbiguousCard) {
    const choices = message.choices.map(c =>
      card(c).title + ' (' + c.code + ') — ' + typeLabel(c.type, t) + ' · ' + t(prettify(c.set)))
    return t('Several cards share this name. Add a printing code in parentheses. {choices}', { choices: list(choices, 'disjunction') })
  }
  if (locale === 'en') return message
  const unknown = /^(Unknown card|Unknown identity code) · (.*)$/.exec(message)
  if (unknown) return t(unknown[1]) + ' · ' + unknown[2]
  const fallback = 'On NetrunnerDB, export the deck as plain text and paste it here.'
  if (message.endsWith(fallback)) return t(message.slice(0, -fallback.length).trim()) + ' ' + t(fallback)
  const missing = /^Unavailable NetrunnerDB cards · (.+)\. Replace them before importing\.$/.exec(message)
  if (missing) {
    const codes = missing[1].replace(/ and (\d+) more$/, ' +$1')
    return t('Unavailable NetrunnerDB cards · {codes}. Replace them before importing.', { codes })
  }
  const check = /^Check (.+)\. Use 1 to 99 copies across all printings\.$/.exec(message)
  if (check) return t('Check {card}. Use 1 to 99 copies across all printings.', { card: name(check[1]) ?? check[1] })
  const quantity = /^(Add a quantity before|Check the quantity for) (.+)$/.exec(message)
  if (quantity) {
    const title = quantity[1] === 'Add a quantity before' ? quantity[2] : quantity[2].slice(0, -1)
    return t(quantity[1]) + ' ' + (name(title) ?? title)
  }
  return t(message)
}
