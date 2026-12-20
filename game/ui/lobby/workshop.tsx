import { useState, type ComponentProps } from 'react'
import { fixedList } from '../../catalog.ts'
import { rpc, type Connection } from '../client.ts'
import { Editor } from '../decks.tsx'
import type { DeckSeat } from '../deckDraft.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useRecentDeck } from '../useDeckOrganization.ts'

// A room URL can load before the lobby. Wait for our seat, then keep the
// draft pinned to it even if another tab swaps sides or leaves the room.
export function RoomWorkshop({ id, conn, back, ...editor }: Omit<ComponentProps<typeof Editor>, 'room'> & {
  id: string; conn: Connection; back: () => void
}) {
  const { t } = useLanguage()
  const rememberDeck = useRecentDeck()
  const live = conn.lobby.rooms.find(r => r.id === id && r.side && !r.match && !fixedList(r.format))
  const [seat, pin] = useState<DeckSeat>()
  if (!seat && live?.side) pin({ side: live.side, format: live.format })
  const blocked = !conn.online ? 'Reconnecting…' : !conn.lobbyReady ? 'Loading…'
    : !live || live.side !== seat?.side || live.format !== seat?.format
      ? 'Your seat or room changed. Return to the room to choose a deck.' : undefined
  if (!seat) return <main className="onlineGate">
    <p role="status">{t(blocked ?? 'Loading…')}</p>
    <button onClick={back}>{t('Return to room')}</button>
  </main>
  return <Editor {...editor} room={{ ...seat, id, back, blocked,
    choose: async (deck, key) => {
      await rpc<void>('deck', { room: id, deck })
      rememberDeck(key)
    },
  }} />
}
