import { useEffect, useState } from 'react'
import { useLanguage } from '../i18n/language.tsx'
import type { RoomInfo, SpectatorRoom } from '../../protocol.ts'
import type { Connection } from '../client.ts'
import type { Navigation } from '../navigation.ts'
import { Modal } from '../shared.tsx'
import { LobbyChat } from './chat.tsx'

// Watching a room never takes a seat. Only an open conversation follows
// the deal, and the server supplies any invite-only viewing key at that point.
export function RoomSpectators({ room, conn, nav, close }: {
  room: RoomInfo; conn: Connection; nav: Navigation; close: () => void
}) {
  const { t } = useLanguage()
  const [feed, receive] = useState<SpectatorRoom>()
  useEffect(() => conn.followSpectators(room.id, receive), [conn.lobbyReady, conn.user, room.id])
  useEffect(() => {
    if (feed?.match) nav.spectate({ match: feed.match, perspective: feed.publicFullInfo ? 'omni' : 'public', watchKey: feed.watchKey })
  }, [feed?.match])
  return <Modal menu label={t('Room chat')} close={close}>
    {feed?.closed ? <>
      <h2>{t('Room closed')}</h2>
      <p>{t('This room is no longer open to spectators.')}</p>
      <button onClick={close}>{t('Back')}</button>
    </> : <LobbyChat conn={conn} room={room} feed={feed} />}
  </Modal>
}
