import { familyName, formatSpec, usesLists } from '../catalog.ts'
import type { HistoryList, HistoryPool } from '../formatHistory.ts'
import { catalogKey, type Translate } from './i18n/messages.ts'
import { display } from './i18n/slots.ts'

// The glossary keeps the English term too. A picker only needs the local name.
export function familyLabel(id: string, t: Translate) {
  const key = familyName(id)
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

export function editionLabel({ pool, list }: { pool: HistoryPool; list?: HistoryList }, t: Translate) {
  return display(poolLabel(pool, t) + (usesLists(pool) ? ' · ' + listLabel(list, t) : ''))
}

// Library and room summaries show the saved versions, never a moving "latest".
export function formatLabel(id: string, t: Translate) {
  const spec = formatSpec(id)
  if (!spec) return familyLabel(id, t)
  return display(familyLabel(spec.pool.family, t) + ' · ' + editionLabel(spec, t))
}
