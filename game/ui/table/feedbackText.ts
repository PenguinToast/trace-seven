import type { Language } from '../i18n/translator.ts'
import { recordedCaption } from '../i18n/log.ts'
import { cards } from '../../catalog.ts'
import type { ResourceChange } from '../../types.ts'
import { describeChange, destinationName, signedResource, type ChangeRow } from './changeSummary.ts'

// Receipts are built from the public projection. Keep them in their original
// form in history so they can be redisplayed when the language changes.
export function feedbackLabel(label: string, language: Language): string {
  const { t, name, names, locale } = language
  if (locale === 'en') return label
  function part(value: string): string {
    const card = name(value)
    if (card) return card
    if (value === 'expired' || value === 'spent') return t(value === 'expired' ? 'Expired' : 'Spent')
    if (value === 'Hosted on facedown card') return t('Hosted on {0}', { 0: t('Facedown card') })
    const left = /^(\d+) clicks? left$/.exec(value)
    if (left) return t('{n} clicks left this turn', { n: left[1] })
    const run = /^([+−-]?\d+₡) run$/.exec(value)
    if (run) return t('Run') + ' ' + run[1]
    const formula = /^(\d+) base \+ (\d+) from (advancement|power spent)(?: ([−+]) (\d+) (?:prevented|extra))?$/.exec(value)
    if (formula) {
      const [, base, bonus, source, sign, amount] = formula
      const detail = source === 'advancement' ? t('advancement') : t('Power spent')
      return t('Base') + ' ' + base + ' + ' + detail + ' ' + bonus +
        (sign ? ' ' + sign + ' ' + t(sign === '−' ? 'Prevented' : 'Extra') + ' ' + amount : '')
    }
    const mark = /^(.*?)( (?:\(#[\d#, ]+\)|[#×+−]\d+))$/.exec(value)
    if (mark) return part(mark[1]) + mark[2]
    const action = /^(Draws|Revealed) (\d+) cards?$/.exec(value)
    if (action) return t(action[1]) + ' ' + language.quantity(Number(action[2]), 'card')
    const count = /^([+−-]?\d+) (power|advancement|virus)$/.exec(value)
    if (count) return t(value + (Math.abs(Number(count[1].replace('−', '-'))) === 1 ? ' counter' : ' counters'))
    if (/^Prevented (encounter ability on |.+ from ending the run)/.test(value)) return recordedCaption(value, language)
    const limit = /^(Limit|Hand limit|Memory limit|Trace hit|Evaded|Moved to|Shuffled|Scores|Steals|Forfeits|Installs|Plays|Prevented) (.+)$/.exec(value)
    if (limit) {
      const [, verb, target] = limit
      if (verb === 'Shuffled' && target.includes(' into ')) return t(value)
      return t(verb === 'Plays' ? 'Play' : verb) + ' ' + (name(target) ?? t(target))
    }
    const changed = /^(\d+ subroutines?) changed$/.exec(value)
    if (changed) return t('{0} changed', { 0: t(changed[1]) })
    const psi = /^Corp (\d+) ([=≠]) Runner (\d+)$/.exec(value)
    if (psi) return t('Corp') + ' ' + psi[1] + ' ' + psi[2] + ' ' + t('Runner') + ' ' + psi[3]
    if (value === 'Psi') return t('Psi game')
    if (value.includes(' / ')) return value.split(' / ').map(part).join(' / ')
    return names(t(value))
  }
  const revised = 'Bankhar · 1 net damage instead.'
  if (label === revised) return names(t(revised))
  if (label.endsWith(' · ' + revised))
    return feedbackLabel(label.slice(0, -revised.length - 3), language) + ' · ' + names(t(revised))
  const split = /^(Broke #[\d#, ]+ · \d+ live)(?: · (.+))?$/.exec(label)
  if (split) return t(split[1]) + (split[2] ? ' · ' + feedbackLabel(split[2], language) : '')
  if (/^(?:Revealed · \d+ of |Ice reordered · |.+ · No breach$)/.test(label)) return t(label)
  return label.split(' · ').map(value => value.split(' → ').map(part).join(' → ')).join(' · ')
}

export function resourceLabel(delta: ResourceChange, compact: boolean, language: Language) {
  const { t, locale } = language
  const { kind, amount, reason, bank } = delta
  if (locale === 'en') return signedResource(delta, compact)
  if (kind === 'tags' || kind === 'badPub') return t(signedResource(delta, compact))
  const signed = (amount < 0 ? '−' : '+') + Math.abs(amount) + '₡'
  if (reason === 'expired') return t('Expired') + ' ' + Math.abs(amount) + '₡'
  if (reason === 'paid' && !compact) {
    const source = bank ? feedbackLabel(bank, language) : t(kind === 'runCredits' ? 'Run credits' : 'Pool')
    return t('{0} from {1}', { 0: signed, 1: source })
  }
  if (kind === 'storedCredits')
    return !compact && bank ? feedbackLabel(bank, language) + ' ' + signed : t(signed + ' held')
  if (kind === 'runCredits') return t('Run') + ' ' + signed
  return signed
}

export function changeLabel(row: ChangeRow, language: Language, compact = false) {
  if (compact && row.compactLabel) return feedbackLabel(row.compactLabel, language)
  if (row.log) return recordedCaption(row.label, language)
  return feedbackLabel(row.label, language)
}

export function changeDescription(row: ChangeRow, language: Language) {
  if (language.locale === 'en') return describeChange(row)
  const faces = row.revealed?.map(id => language.card(cards[id]).title) ?? row.faces?.map(language.title) ?? []
  const parts = [changeLabel(row, language), ...faces, ...row.deltas.map(d => resourceLabel(d, false, language))]
  if (row.destination) parts.push(language.t(destinationName(row)))
  return language.text(parts.join(' · '))
}
