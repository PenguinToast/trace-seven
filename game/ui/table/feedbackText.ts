import { msg } from '../../engine/messages.ts'
import type { Language } from '../i18n/translator.ts'
import { displayLog } from '../i18n/log.ts'
import { identityName } from '../cards/names.ts'
import { cards } from '../../catalog.ts'
import { describeChange, destinationName, signedResource, type ChangeRow } from './changeSummary.ts'

// Receipts are built from the public projection. Keep them in their original
// form in history so they can be redisplayed when the language changes.
export function resourceLabel(delta: ChangeRow['deltas'][number], compact: boolean, language: Language) {
  const { t, locale } = language
  const { kind, amount, reason, bank } = delta
  if (locale === 'en') return signedResource(delta, compact)
  const value = (amount < 0 ? '−' : '+') + Math.abs(amount)
  if (kind === 'tags') return language.translate(msg(Math.abs(amount) === 1 ? '{0} tag' : '{0} tags', value))
  if (kind === 'badPub') return language.translate(msg('{0} bad publicity', value))
  const signed = value + '₡'
  if (reason === 'expired') return t('Expired') + ' ' + Math.abs(amount) + '₡'
  const bankName = delta.bankMessage ? language.translate(delta.bankMessage) : bank
  if (reason === 'paid' && !compact) {
    const source = bankName ?? t(kind === 'runCredits' ? 'Run credits' : 'Pool')
    return t('{0} from {1}', { 0: signed, 1: source })
  }
  if (kind === 'storedCredits')
    return !compact && bankName ? bankName + ' ' + signed : language.translate(msg('{0}₡ held', value))
  if (kind === 'runCredits') return t('Run') + ' ' + signed
  return signed
}

export function changeLabel(row: ChangeRow, language: Language, compact = false) {
  const identity = row.deltas[0]?.identity
  if (compact && identity && row.labelMessage)
    return identityName(language.translate(row.labelMessage), cards[identity].title)
  if (compact && row.compactMessage) return language.translate(row.compactMessage)
  if (row.logMessage) return displayLog(row.logMessage, language).map(part => part.text).join('')
  return row.labelMessage ? language.translate(row.labelMessage) : row.label
}

export function changeDescription(row: ChangeRow, language: Language) {
  if (language.locale === 'en') return describeChange(row)
  const faces = row.revealed?.map(id => language.card(cards[id]).title) ?? row.faces?.map(language.title) ?? []
  const parts = [changeLabel(row, language), ...faces, ...row.deltas.map(d => resourceLabel(d, false, language))]
  if (row.destination) parts.push(language.t(destinationName(row)))
  return language.text(parts.join(' · '))
}
