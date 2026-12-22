import type pg from 'pg'
import { languages, translated } from '../ui/i18n/messages.ts'
import { lobby } from '../ui/i18n/lobby.ts'
import { digest, storageId } from './accounts/credentials.ts'
import { joinKey, seat, type Room } from './model.ts'
import { parsePushDevice, type loadWebPush, type PushDevice } from './webPush.ts'
import { check, isRecord, type Fields } from './validation.ts'

// An endpoint alone cannot identify or take over a device. The browser
// must also possess the subscription's encryption keys, including auth.
function fingerprint({ endpoint, keys }: PushDevice) {
  return digest(JSON.stringify([endpoint, keys.p256dh, keys.auth]))
}

export function joinPushDevice(owner: string, session: string | undefined, p: Fields) {
  check(session && p.accountId === storageId(owner), 'Your session changed. Sign in again.')
  const subscription = p.subscription === undefined ? undefined : parsePushDevice(p.subscription)
  return { subscription, device: subscription && fingerprint(subscription) }
}

export async function joinPushSettings(db: pg.Client, op: 'joinPushStatus' | 'setJoinPush',
  owner: string, session: string | undefined, p: Fields) {
  const { subscription, device } = joinPushDevice(owner, session, p)
  if (op === 'setJoinPush') check(typeof p.enabled === 'boolean')
  if (op === 'joinPushStatus' || !p.enabled) {
    // Explicit opt-out also works after browser permission was revoked.
    // A late opt-out must not affect a newer login on the same device.
    if (op === 'setJoinPush')
      await db.query('DELETE FROM join_push_devices WHERE session=$1 AND ($2::text IS NULL OR fingerprint=$2)', [session, device])
    const { rows: [saved] } = await db.query<{ matches: boolean | null }>(
      'SELECT fingerprint=$2 AND expires>now() AS matches FROM join_push_devices WHERE session=$1', [session, device])
    return { enabled: !!saved?.matches, stale: !!saved && !saved.matches }
  }
  check(subscription && isRecord(p.subscription))
  const expires = p.subscription.expirationTime
  check(expires == null || (typeof expires === 'number' && expires > Date.now() && expires <= 8.64e15))
  const locale = typeof p.locale === 'string' && Object.hasOwn(languages, p.locale) ? p.locale : 'en'
  // Serialize explicit opt-ins across accounts so two logins can safely
  // swap devices. Deleting an old binding also cancels its queued pushes.
  await db.query("SELECT pg_advisory_xact_lock(hashtextextended(current_schema() || ':push-opt-in',0))")
  await db.query(`DELETE FROM join_push_devices
    WHERE (fingerprint=$1 AND session<>$2) OR (session=$2 AND fingerprint<>$1)`, [device, session])
  await db.query(`INSERT INTO join_push_devices(fingerprint,session,subscription,locale,expires)
    VALUES ($1,$2,$3,$4,coalesce(to_timestamp($5::float8 / 1000),'infinity'))
    ON CONFLICT (fingerprint) DO UPDATE SET locale=excluded.locale, expires=excluded.expires`,
    [device, session, subscription, locale, expires])
  return { enabled: true, stale: false }
}

export async function mobileSeats(db: pg.Client, owners: string[]) {
  if (!owners.length) return new Set<string>()
  const { rows } = await db.query<{ owner: string }>(`
    SELECT DISTINCT owner FROM sessions s JOIN join_push_devices d ON d.session=s.token
    WHERE s.expires>now() AND d.expires>now() AND owner=ANY($1::text[])`, [owners])
  return new Set(rows.map(r => r.owner))
}

// Run under the room lock, in the seat/receipt transaction. A repeat join
// cannot ring the same device twice in five minutes. Bound total alerts
// per room too, even if several accounts take turns joining and leaving.
export async function queueJoinPush(db: pg.Client, room: string, recipient: string, sender: string) {
  const { rowCount } = await db.query(`
    INSERT INTO join_push_deliveries AS q(device,room,sender)
    SELECT fingerprint,$1,$2 FROM join_push_devices d JOIN sessions s ON s.token=d.session
    WHERE s.owner=$3 AND s.expires>now() AND d.expires>now()
      AND (SELECT count(*) FROM join_push_deliveries j WHERE j.device=d.fingerprint AND j.room=$1 AND j.expires>now())<4
    FOR KEY SHARE OF d
    ON CONFLICT (device,room,sender) DO UPDATE SET id=excluded.id,due=excluded.due,attempts=0,expires=excluded.expires
      WHERE q.expires<=now()`, [room, sender, recipient])
  return !!rowCount
}

type Send = Awaited<ReturnType<typeof loadWebPush>>['send']
type Delivery = {
  id: string; owner: string; sender: string; session: string; data: string | null
  device: string; subscription: PushDevice; locale: string; attempts: number
}

// Claim before sending. Never retry ambiguous outcomes (timeout or crash),
// since the provider may already have rung the device.
export async function deliverJoinPush(db: Pick<pg.Client, 'query'>, send: Send) {
  const { rows: [job] } = await db.query<Delivery>(`
    WITH ready AS (
      SELECT q.id FROM join_push_deliveries q JOIN join_push_devices d ON d.fingerprint=q.device
        JOIN sessions s ON s.token=d.session
      WHERE q.due<=now() AND q.expires>now() AND s.expires>now() AND d.expires>now()
      ORDER BY q.due LIMIT 1 FOR UPDATE OF q SKIP LOCKED
    ), claimed AS (
      UPDATE join_push_deliveries q SET due=NULL,attempts=attempts+1 FROM ready WHERE q.id=ready.id RETURNING q.*
    )
    SELECT c.id,c.device,c.sender,c.attempts,d.subscription,d.session,d.locale,s.owner,r.data
    FROM claimed c JOIN join_push_devices d ON d.fingerprint=c.device JOIN sessions s ON s.token=d.session
      LEFT JOIN rooms r ON r.id=c.room`)
  if (!job) return false
  if (!job.data) return true
  const room: Room = JSON.parse(job.data)
  if (job.owner === job.sender || !seat(room, job.owner) || !seat(room, job.sender)) return true
  const message = 'An opponent joined your room. Tap to return.'
  const body = lobby[message]?.[translated.findIndex(tag => tag === job.locale)] ?? message
  const status = await send(job.subscription, { token: joinKey(room.id, job.owner), body })
  if (status === 404 || status === 410)
    await db.query('DELETE FROM join_push_devices WHERE fingerprint=$1 AND session=$2', [job.device, job.session])
  else if ((status === 429 || status >= 500) && job.attempts < 3)
    await db.query("UPDATE join_push_deliveries SET due=now()+attempts * interval '30 seconds' WHERE id=$1", [job.id])
  else if (status >= 300) console.warn('Join alert rejected by push service', status)
  return true
}
