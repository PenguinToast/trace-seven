import { createContext, useCallback, useContext } from 'react'
import type { DeckLabelColor, LabelColors, Organization } from '../deckOrganization.ts'

export type OrganizationEdit = (prev: Organization) => Organization
export type LabelEdit = (from: string, to: string | null, color: DeckLabelColor) => void
export const DeckOrganization = createContext<readonly [
  Organization, (edit: OrganizationEdit) => void, LabelColors, LabelEdit,
]>([{}, () => {}, {}, () => {}])

export const useDeckOrganization = () => useContext(DeckOrganization)

export function useLabelSettings() {
  const [, , colors, edit] = useDeckOrganization()
  return [colors, edit] as const
}

export function useRecentDeck() {
  const [, update] = useDeckOrganization()
  return useCallback((id: string) => {
    const recent = Date.now()
    update(prev => ({ ...prev, [id]: { ...prev[id], recent } }))
  }, [update])
}
