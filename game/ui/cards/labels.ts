import type { Translate } from '../i18n/messages.ts'

export const factions: Record<string, string> = {
  anarch: 'Anarch',
  criminal: 'Criminal',
  shaper: 'Shaper',
  haas_bioroid: 'Haas-Bioroid',
  jinteki: 'Jinteki',
  nbn: 'NBN',
  weyland_consortium: 'Weyland',
}

export const factionName = (id: string) => factions[id] ?? 'Neutral'
export const prettify = (s: string) => s === 'ai' || s === 'ap' ? s.toUpperCase()
  : s.replaceAll('_', ' ').replace(/\b\w/g, ch => ch.toUpperCase())

// Subtype keys are lowercase. "ai" describes an icebreaker while
// "AI" is the computer opponent.
export function typeLabel(type: string, t: Translate) {
  const label = t(type)
  return label === type ? prettify(type) : label
}
