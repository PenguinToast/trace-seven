import { cardLabel } from '../cards/names.ts'
import { display } from '../i18n/slots.ts'
import { cards } from '../../catalog.ts'
import { setupSelection, zoneTitle } from '../../puzzles/editorZones.ts'
import type { Puzzle, PuzzleCounter, PuzzleHost } from '../../puzzles/types.ts'
import { useLanguage } from '../i18n/language.tsx'
import type { Language } from '../i18n/translator.ts'

export const counterNames = {
  advancement: 'Advancement counters', agenda: 'Agenda counters', credit: 'Credits',
  power: 'Power counters', virus: 'Virus counters', badPub: 'Bad publicity',
} satisfies Record<PuzzleCounter, string>

export function zoneLabel(zone: string, hosts: PuzzleHost[], { t, card }: Language) {
  const base = zoneTitle(zone, t)
  if (!hosts.length) return base
  const path = hosts.map(h => (h.position ? '#' + h.position + ' ' : '') +
    (h.id ? cardLabel(card(cards[h.id]).title) : t('Any host'))).join(' › ')
  return base + ' · ' + t('Hosted on {0}', { 0: display(path) })
}

export function useZoneLabel(p: Puzzle) {
  const language = useLanguage()
  return (z: string) => zoneLabel(z.split('/')[0], setupSelection(p, z).hosts ?? [], language)
}
