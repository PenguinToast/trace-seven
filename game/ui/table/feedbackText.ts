import { display } from '../i18n/slots.ts'
import type { Face } from '../../types.ts'
import { cardAlias, signedValue, msg } from '../../engine/messages.ts'
import type { Language } from '../i18n/translator.ts'
import { displayLog } from '../i18n/log.ts'
import { identityName } from '../cards/names.ts'
import { cards, cardReference } from '../../catalog.ts'
import { describeChange, destinationName, paymentReceipt, signedResource, type ChangeRow } from './changeSummary.ts'

// Receipts are built from the public projection. Keep them in their original
// form in history so they can be redisplayed when the language changes.
export function resourceLabel(delta: ChangeRow['deltas'][number], compact: boolean, language: Language) {
  const { t, locale } = language
  const { kind, amount, reason, bank } = delta
  if (locale === 'en' && !language.reboot) return signedResource(delta, compact)
  const bankName = delta.bankMessage ? language.translate(delta.bankMessage)
    : bank && (language.reboot ? language.translate(cardAlias(bank)) : language.names(bank))
  if (locale === 'en') return signedResource({ ...delta, bank: bankName }, compact)
  const value = amount === 0 ? '+0' : signedValue(amount)
  if (kind === 'tags') return language.translate(msg(Math.abs(amount) === 1 ? '{0} tag' : '{0} tags', value))
  if (kind === 'badPub') return language.translate(msg('{0} bad publicity', value))
  const signed = value + '₡'
  if (reason === 'expired') return t('Expired') + ' ' + Math.abs(amount) + '₡'
  if (reason === 'paid' && !compact) {
    const source = bankName ?? t(kind === 'runCredits' ? 'Run credits' : 'Pool')
    return t('{0} from {1}', { 0: display(signed), 1: source })
  }
  if (kind === 'storedCredits')
    return !compact && bankName ? bankName + ' ' + signed : language.translate(msg('{0}₡ held', value))
  if (kind === 'runCredits') return t('Run') + ' ' + signed
  return signed
}

export function changeLabel(row: ChangeRow, language: Language, compact = false) {
  const identity = row.deltas[0]?.identity
  if (compact && identity && row.labelMessage)
    return identityName(language.title(cardReference(row.labelMessage) ?? { id: identity }), cards[identity])
  if (compact && row.compactMessage) return language.translate(row.compactMessage)
  if (row.logMessage) return displayLog(row.logMessage, language).map(part => part.text).join('')
  return row.labelMessage ? language.translate(row.labelMessage) : row.label
}

export function changeDescription(row: ChangeRow, language: Language) {
  if (language.locale === 'en' && !language.reboot) return describeChange(row)
  const faces = row.revealed?.map(id => language.card(cards[id]).title) ?? row.faces?.map(language.title) ?? []
  const parts = [changeLabel(row, language), ...faces, ...row.deltas.map(d => resourceLabel(d, false, language))]
  if (row.destination) parts.push(language.t(destinationName(row)))
  return language.text(parts.join(' · '))
}

export function receiptFaces(row: ChangeRow): Face[] | undefined {
  const award = row.award
  if (award?.points !== undefined) return [{ id: award.id, uid: award.uid ?? '' }]
  return row.revealed?.map((id, i) => ({ id, uid: 'reveal-' + i })) ?? row.faces
}

export function paymentText(row: ChangeRow, language: Language) {
  const payment = paymentReceipt(row)
  if (!payment) return
  const { shares, total } = payment
  const sources = shares.map(s => ({
    name: language.translate(s.message), message: s.message,
    price: shares.length > 1 ? ' ' + s.amount + '₡' : '',
  }))
  const names = sources.map(s => s.name + s.price).join(' + ')
  return { amount: '−' + total + '₡', from: language.t('from') + ' ' + names, sources }
}

// Search both printed names and the localized, compact amounts shown on screen.
export function receiptText(row: ChangeRow, language: Language) {
  const payment = paymentText(row, language)
  const parts = [changeDescription(row, language), ...(receiptFaces(row)?.map(language.title) ?? [])]
  if (payment) parts.push(payment.amount, payment.from)
  for (const d of row.deltas) if (!payment || d.reason !== 'paid') parts.push(resourceLabel(d, true, language))
  return language.text(parts.join(' '))
}
