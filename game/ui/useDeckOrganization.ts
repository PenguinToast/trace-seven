import { createContext, useCallback, useContext } from 'react'
import type { DeckLabelColor, DeckPrefs, LabelCatalog, Organization } from '../deckOrganization.ts'

export type OrganizationEdit = (prev: Organization) => Organization
export type LabelEdit = (id: string, name: string | null | undefined, color?: DeckLabelColor) => void
export type PreferenceEdit = (prev: DeckPrefs) => DeckPrefs
export const DeckOrganization = createContext<readonly [
  Organization, (edit: OrganizationEdit) => void, LabelCatalog, LabelEdit, (edit: PreferenceEdit) => void,
  string[] | undefined,
]>([{}, () => {}, {}, () => {}, () => {}, undefined])

export const useDeckOrganization = () => useContext(DeckOrganization)

export function useRecentDeck() {
  const [, update] = useDeckOrganization()
  return useCallback((id: string) => {
    const recent = Date.now()
    update(prev => ({ ...prev, [id]: { ...prev[id], recent } }))
  }, [update])
}
