import { createContext, useCallback, useContext } from 'react'
import type { Organization } from '../deckOrganization.ts'

export type OrganizationEdit = (prev: Organization) => Organization
export const DeckOrganization = createContext<readonly [Organization, (edit: OrganizationEdit) => void]>([{}, () => {}])

export const useDeckOrganization = () => useContext(DeckOrganization)

export function useRecentDeck() {
  const [, update] = useDeckOrganization()
  return useCallback((id: string) => {
    const recent = Date.now()
    update(prev => ({ ...prev, [id]: { ...prev[id], recent } }))
  }, [update])
}
