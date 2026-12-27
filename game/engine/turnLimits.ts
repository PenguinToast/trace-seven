import type { Card } from '../catalog.ts'

export const isRunEvent = (card?: Card) => card?.type === 'event' && card.subtypes.includes('run')
export const firstRunEvent = (card: Card | undefined, ordinal: number) => ordinal === 1 && isRunEvent(card)
