import type { Client } from 'pg'
import { decks } from '../../catalog.ts'
import { digest, secret } from '../../server/accounts/credentials.ts'
import { matchStore } from '../../server/matchStore.ts'
import { id } from '../../server/model.ts'

// A guest could previously have occupied a multiplayer seat.
export async function legacyGuestSeats(db: Client, origin: string) {
  const token = secret()
  const owner = digest('guest\0' + origin + '\0' + token)
  const runner = { owner, name: 'Guest', deck: decks['starter-runner'], ready: false, account: false }
  const corp = { owner: digest('test-peer:North'), name: 'North', deck: decks['starter-corp'], ready: true, account: true }
  const store = matchStore(db)
  const room = id()
  const match = await store.create({ corp, runner }, 'Old game', { room, spectators: true })
  await store.saveRoom({ id: room, format: 'starter', title: 'Old table', seats: { corp, runner }, private: true, match: match.id })
  return { room, match: match.id, cookie: '__Host-trace7-guest=' + token, owner }
}
