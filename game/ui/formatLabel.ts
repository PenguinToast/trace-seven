import { formats, formatSpec } from '../catalog.ts'
import type { HistoryList, HistoryPool } from '../formatHistory.ts'
import { catalogKey, type Translate } from './i18n/messages.ts'
import { display } from './i18n/slots.ts'

export const tournamentFamilies = ['standard', 'startup', 'eternal'] as const

// The glossary keeps the English term too. A picker only needs the local name.
export function familyLabel(id: string, t: Translate) {
  const key = id === 'eternal' ? 'Eternal' : formats[id]
  return display(t(key).replace(/\s*[(（](?:Startup|Standard|Eternal)[)）]$/i, ''))
}

export function poolLabel(pool: HistoryPool, t: Translate) {
  return display(t(catalogKey(pool.name)))
}

export function listLabel(list: HistoryList | undefined, t: Translate) {
  if (!list) return display(t('No list'))
  if (list.kind === 'mwl') return display('MWL ' + list.version)
  if (list.kind === 'sunset') return display('Sunset ' + list.version + ' · ' + t('Experimental'))
  if (list.kind === 'points' && list.version === '1.0') return display(list.version + ' · ' + t('Experimental'))
  return display(list.version)
}

// Library and room summaries show the saved versions, never a moving "latest".
export function formatLabel(id: string, t: Translate) {
  const spec = formatSpec(id)
  if (!spec || id === 'open' || id === 'unlimited') return familyLabel(id, t)
  const { pool, list } = spec
  return display([familyLabel(pool.family, t), poolLabel(pool, t), listLabel(list, t)].join(' · '))
}
