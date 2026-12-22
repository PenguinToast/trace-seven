import type { GameSocket, Request, Reply } from './channel.ts'
import pg from 'pg'
import { connectPrimary } from './primary.ts'
import { pipeline } from './pipeline.ts'
import { WebSocket } from 'ws'
import { annotateStep, authQueueWait, traceException, traceOwner, traceStep, traceSync } from './tracing.ts'
import { accountOperation } from './accounts/operations.ts'
import { digest, hashNewPassword, secret, storageId, verifyPassword, verifyRecoveryCode } from './accounts/credentials.ts'
import { AccountError as Invalid, readBody, tokenOK, username } from './accounts/input.ts'
import { createEmailProof, emailAddress, emailVerification, readEmailProof, sendVerification } from './accounts/email.ts'
import { googleProviders, type GoogleIdentity } from './accounts/google.ts'
import { playerRewards } from './rewards.ts'
import { claimProfileTip, replayPreference, serializeProfile } from './accounts/profile.ts'
import { identifier, isRecord } from './validation.ts'
import { accountSchema, adminSchema, attemptSchema, emailSchema, joinPushSchema, replaySharingSchema, roomDefaultsSchema, sessionSignInSchema, timingDefaultsSchema } from './schema.ts'
import { authClusterSchema } from './authClusterSchema.ts'
import { clusterChannel } from './clusterEvents.ts'
import { accountOrigin, clientNetwork, publicOrigin } from './network.ts'
import { budget, expireSocket, extendSocket, send, sessionUnexpired, socketActive } from './transport.ts'
import { takeAttempt } from './limits.ts'
import { authorizedReaders, type SocketIdentity } from './session.ts'
import { authorizeReceipt } from './receipts.ts'
import type { MatchRow } from './saveMatch.ts'
import { renameLiveSeats } from './seatNames.ts'
import { claimGuestGames } from './replayRetention.ts'

export type CheckedSockets = { allowed: ReadonlySet<GameSocket>; active(): Set<GameSocket> }

const sessionSecs = 90 * 86400
const renewWithinSecs = sessionSecs - 86400
// Older sessions had a fixed lifetime of 30 × 24 hours, even across DST.
const signedInAt = "coalesce(signed_in_at, expires - interval '720 hours')"

const sessionLimit = 8
const registration = !publicOrigin || process.env.PUBLIC_REGISTRATION === '1'
const methods = { ...(emailVerification && { emailVerification: true }), ...(googleProviders && { googleLogin: true }) }
const signedOut = { user: null, ...(publicOrigin && { registration }), ...methods }
const cookie = publicOrigin ? '__Host-netrunner' : 'netrunner'
const guestCookie = '__Host-trace7-guest'
const guestSeconds = 365 * 86400
const acceptsProfile = (url: string) => url === '/api/profile' || url === '/api/register' || url === '/api/email'
// Public sessions are bound to the origin that issued the cookie.
const sessionId = (value: string, origin: string) =>
  digest((publicOrigin ? origin + '\0' : '') + value)
function readCookie(req: Request, name: string) {
  const parts = req.headers.cookie
    ?.split(';')
    .map((x) => x.trim())
    .filter((x) => x.startsWith(name + '='))
  if (parts?.length !== 1) return
  const value = parts[0].slice(name.length + 1)
  if (/^[\w-]{43}$/.test(value)) return value
}
function credential(req: Request, origin: string) {
  if ('body' in req) return req.client.access.session
  const value = readCookie(req, cookie)
  return value && sessionId(value, origin)
}
function setCookie(res: Reply, name: string, value: string, seconds: number) {
  const existing = res.getHeader('Set-Cookie') ?? []
  res.setHeader('Set-Cookie', [...(Array.isArray(existing) ? existing : [String(existing)]),
    name + '=' + value + '; Path=/; SameSite=Strict; HttpOnly; Max-Age=' + seconds + (publicOrigin ? '; Secure' : '')])
}
function publicGuestOwner(req: Request, origin: string) {
  if ('body' in req) return req.client.access.guest
  const token = readCookie(req, guestCookie)
  return token && digest('guest\0' + origin + '\0' + token)
}

type Account = {
  owner: string
  username: string
  password: string | null
  email: string | null
  recovery: string
  profile: string
  auto_share_replay: boolean | null
  version: number
  google_subject: string | null
  legacy_storage_name: string | null
}

// Gmail addresses aren't reassigned. Workspace and other domains can
// change hands, even when Google verifies the current mailbox owner.
function googleLinkChallenge(account: Account & { admin?: boolean }, google: GoogleIdentity) {
  if (account.google_subject) return
  if (account.admin === false && google.authoritative && google.email.endsWith('@gmail.com') &&
      google.email === account.email) return
  return account.password ? 'password' : 'unavailable'
}

function accountIdentity(account: Pick<Account, 'owner' | 'username'>) {
  return { user: account.username, accountId: storageId(account.owner) }
}
function present(account: Account) {
  const data = JSON.parse(account.profile)
  if (account.auto_share_replay != null) data.autoShareReplay = account.auto_share_replay
  return {
    ...accountIdentity(account), data, version: account.version,
    ...(account.legacy_storage_name && { legacyStorageName: account.legacy_storage_name }),
    hasPassword: !!account.password, ...(account.email && { email: account.email }), ...methods,
  }
}

export async function accounts(game: pg.Client, verifiedSchema = false, lost = () => process.exit(1)) {
  const initialized = verifiedSchema || (publicOrigin && (await game.query(
    `SELECT to_regclass('sessions') IS NOT NULL AND EXISTS (
       SELECT 1 FROM pg_attribute WHERE attrelid=to_regclass('accounts') AND attname='email' AND NOT attisdropped
     ) AS initialized`,
  )).rows[0].initialized)
  if (!initialized) {
    try {
      await game.query(accountSchema)
    } catch (error) {
      if ((error as pg.DatabaseError).code === '42501')
        throw Error('Run server/initDatabase.ts as the database owner to initialize or upgrade the account schema.')
      throw error
    }
  }
  if (!verifiedSchema && !(await game.query("SELECT to_regclass('account_attempts') IS NOT NULL AS ready")).rows[0].ready)
    await game.query(authClusterSchema)
  if (!verifiedSchema && !(await game.query(
    "SELECT 1 FROM pg_attribute WHERE attrelid='account_attempts'::regclass AND attname='pool' AND NOT attisdropped",
  )).rowCount) await game.query(attemptSchema)
  if (!verifiedSchema && !(await game.query("SELECT to_regclass('email_verifications') IS NOT NULL AS ready")).rows[0].ready)
    await game.query(emailSchema)
  if (!verifiedSchema && !(await game.query(
    "SELECT 1 FROM pg_attribute WHERE attrelid='accounts'::regclass AND attname='auto_share_replay' AND NOT attisdropped",
  )).rowCount) await game.query(replaySharingSchema)
  if (!verifiedSchema && !(await game.query(
    "SELECT 1 FROM pg_attribute WHERE attrelid='accounts'::regclass AND attname='timing_defaults' AND NOT attisdropped",
  )).rowCount) await game.query(timingDefaultsSchema)
  if (!verifiedSchema && !(await game.query(
    "SELECT 1 FROM pg_attribute WHERE attrelid='accounts'::regclass AND attname='room_defaults' AND NOT attisdropped",
  )).rowCount) await game.query(roomDefaultsSchema)
  if (!verifiedSchema && !(await game.query("SELECT to_regclass('join_push_deliveries') IS NOT NULL AS ready")).rows[0].ready)
    await game.query(joinPushSchema)
  if (!verifiedSchema && !(await game.query(
    "SELECT 1 FROM pg_attribute WHERE attrelid='sessions'::regclass AND attname='signed_in_at' AND NOT attisdropped",
  )).rowCount) await game.query(sessionSignInSchema)
  if (!verifiedSchema && !(await game.query(
    "SELECT to_regclass('admin_accounts') IS NOT NULL AND to_regclass('admin_reports') IS NOT NULL AS ready",
  )).rows[0].ready) await game.query(adminSchema)
  const db = await connectPrimary()
  db.on('error', lost)
  const { rows: [connection] } = await db.query('SELECT current_schema() AS schema, pg_backend_pid() AS pid')
  const channel = clusterChannel(connection.schema, 'account')
  if (publicOrigin) await db.query("SET statement_timeout = '15s'; SET lock_timeout = '5s'")
  const saveBytes = budget(4 * 1024 * 1024, 256 * 1024)
  // Independent of game transactions. Serialize handshakes with session
  // revocation so an in-flight upgrade cannot resurrect a signed-out seat.
  let queue: Promise<unknown> = Promise.resolve()
  let queued = 0
  function ordered<T>(fn: () => Promise<T>) {
    const endWait = authQueueWait(queued++)
    const answer = queue.then(() => {
      queued--
      endWait?.()
      return fn()
    })
    queue = answer.catch(() => {})
    return answer
  }
  const sockets = new Map<GameSocket, SocketIdentity>()
  // Password hashing and body parsing happen before taking this lock. Every
  // credential commit for one owner shares its order with game commands.
  function lockOwner(client: pg.Client, owner: string, shared = false) {
    const lock = shared ? 'pg_advisory_xact_lock_shared' : 'pg_advisory_xact_lock'
    return client.query(`SELECT ${lock}(hashtextextended(current_schema() || ':account:' || $1, 0))`, [owner])
  }
  function transaction<T>(fn: () => Promise<T>) {
    return traceStep('db.transaction', async () => {
      await db.query('BEGIN')
      try {
        const result = await fn()
        await traceStep('db.commit', () => db.query('COMMIT'))
        return result
      } catch (error) {
        await traceStep('db.rollback', () => db.query('ROLLBACK'))
        throw error
      }
    })
  }
  async function notify(type: 'profile' | 'sessions', owner: string) {
    await traceStep('db.notify', () => db.query('SELECT pg_notify($1,$2)', [channel, type + ':' + owner]))
  }
  // The database delivers these hints only after commit. Derive both
  // recipients and their authorization from local sockets and committed rows.
  async function refresh(owner: string, profileChanged: boolean) {
    const devices = [...sockets].filter(([, p]) => p.owner === owner)
    if (!devices.length) return
    const { rows } = await traceStep('db.refresh', () => db.query<{version: number; username: string; token: string | null; expires: Date | null}>(`
      SELECT a.version, a.username, s.token, s.expires FROM accounts a LEFT JOIN sessions s
        ON s.owner=a.owner AND s.expires>now() WHERE a.owner=$1`, [owner]))
    const valid = new Map(rows.map(row => [row.token, row.expires]))
    for (const [ws, p] of devices) {
      const expiry = p.session && valid.get(p.session)
      if (p.session ? !expiry || p.user !== rows[0]?.username : rows.length > 0) ws.close(4001, 'Session changed')
      else if (expiry) {
        extendSocket(ws, expiry.getTime())
        if (profileChanged) send(ws, { profileVersion: rows[0].version })
      }
    }
  }
  db.on('notification', event => {
    if (event.channel !== channel || event.processId === connection.pid) return
    const parts = /^(profile|sessions):([a-f0-9]{64})$/.exec(event.payload ?? '')
    if (parts) void ordered(() => refresh(parts[2], parts[1] === 'profile')).catch(() => {
      console.error('Unable to recheck player sessions after an account change.')
      lost()
    })
  })
  await db.query('LISTEN ' + channel)
  // Check sessions inside the read transaction or alongside the exact
  // match row that was just written. A stale row requires a fresh read.
  function checkSockets(candidates: GameSocket[], client: pg.Client): Promise<CheckedSockets>
  function checkSockets(candidates: GameSocket[], client: pg.Client, row: MatchRow): Promise<CheckedSockets | undefined>
  async function checkSockets(candidates: GameSocket[], client: pg.Client, row?: MatchRow): Promise<CheckedSockets | undefined> {
    const devices = candidates.flatMap(ws => {
      const player = sockets.get(ws)
      return player && ws.readyState === WebSocket.OPEN ? [{ ws, player }] : []
    })
    const indices = devices.length || row ? await authorizedReaders(client, devices.map(d => d.player), row) : []
    if (!indices) return
    const allowed = new Set(indices.map(i => devices[i].ws))
    // Board delivery waits for the read to commit before acting on its
    // results. Recheck the local socket deadline at that point as well.
    function active() {
      for (const { ws } of devices) {
        if (!allowed.has(ws)) ws.close(4001, 'Session changed')
        else if (!socketActive(ws)) allowed.delete(ws)
      }
      return allowed
    }
    return { allowed, active }
  }
  async function authorizedSockets(candidates: GameSocket[], client: pg.Client) {
    const readers = await checkSockets(candidates, client)
    return readers.active()
  }
  async function authorizeWrite(ws: GameSocket, client: pg.Client, id: string, finishStart = false) {
    const p = sockets.get(ws)
    if (!p || !socketActive(ws)) return
    const [, authorized] = await pipeline(client, lockOwner(client, p.owner, true),
      () => traceStep('db.receipt', () => authorizeReceipt(client, p, id)))
    if (!authorized) ws.close(4001, 'Session changed')
    // The frame arrived on an active socket. A close while waiting for
    // the account lock need not cancel a deduplicated start.
    else if (finishStart ? sessionUnexpired(ws) : socketActive(ws)) return authorized
  }
  async function active(session?: string, full = true) {
    if (!session) return
    const result = await traceStep('db.session', () => db.query<Account & { expires: Date; recent: boolean; due: boolean }>(
      `
      SELECT ${full ? 'a.*' : 'a.owner, a.username'}, expires,
        ${signedInAt} BETWEEN statement_timestamp() - interval '5 minutes' AND statement_timestamp() AS recent,
        expires <= statement_timestamp() + $2 * interval '1 second' AS due
      FROM sessions JOIN accounts a USING(owner) WHERE token=$1 AND expires>statement_timestamp()`,
      [session, renewWithinSecs],
    ))
    if (result.rows[0]) traceOwner(result.rows[0].owner)
    return result.rows[0]
  }
  async function hello(ws: GameSocket, req: Request, p: Record<string, unknown>) {
    const reject = (auth: 'claimed' | 'changed', error: string) => {
      send(ws, { auth, error })
      ws.close(4001, 'Session changed')
      return undefined
    }
    const origin = accountOrigin(req)
    if (!origin || req.headers.origin !== origin)
      return reject('changed', 'Invalid account connection.')
    return ordered(async () => {
      const session = credential(req, origin)
      const signed = await active(session, false)
      if ((signed?.username ?? null) !== (p.user ?? null) || (p.accountId !== undefined && (!signed || p.accountId !== storageId(signed.owner))))
        return reject('changed', 'Session changed. Reconnect to continue.')
      let player: SocketIdentity
      if (signed) {
        player = { owner: signed.owner, user: signed.username, session }
      } else {
        const owner = publicOrigin ? publicGuestOwner(req, origin) : tokenOK(p.token) ? digest(p.token) : undefined
        if (!owner) {
          if (publicOrigin) return reject('changed', 'Reload the game to start a guest session.')
          ws.close(1008, 'Invalid guest')
          return
        }
        if ((await db.query('SELECT 1 FROM accounts WHERE owner=$1', [owner])).rowCount)
          return reject('claimed', 'Sign in to recover this seat.')
        player = { owner, user: null }
      }
      if (ws.readyState !== WebSocket.OPEN) return
      if (signed) expireSocket(ws, signed.expires.getTime())
      if (!socketActive(ws)) return
      sockets.set(ws, player)
      ws.once('close', () => sockets.delete(ws))
      return player
    })
  }
  async function limit(key: string, max: number) {
    const allowed = await ordered(() => traceStep('auth.rate_limit', () =>
      transaction(() => traceStep('db.attempt', () => takeAttempt(db, key, max)))))
    if (!allowed) throw new Invalid(429, 'Too many attempts. Try again in ten minutes.')
  }
  async function clearAttempts(...keys: string[]) {
    await db.query('DELETE FROM account_attempts WHERE bucket = ANY($1::text[])', [keys.map(digest)])
  }
  async function handle(req: Request, res: Reply) {
    const url = req.url!.split('?')[0]
    const admitted = 'body' in req ? req.client.access : undefined
    const operation = admitted ? admitted.operation : accountOperation(req.method, url)
    const host = accountOrigin(req)
    if (!host) throw new Invalid(403, 'Use the same origin to access your account.')
    const googleOAuth = googleProviders?.get(host)
    const site = req.headers['sec-fetch-site']
    if (googleOAuth && operation === 'google_callback') {
      await limit('oauth:' + clientNetwork(req), 40)
      return traceStep('auth.google', () => googleOAuth.callback(req, res))
    }
    if (!admitted && ((req.headers.origin && req.headers.origin !== host) ||
        (site && site !== 'none' && site !== 'same-origin')))
      throw new Invalid(403, 'Use the same origin to access your account.')
    if (googleOAuth && operation === 'google_start') {
      await limit('oauth:' + clientNetwork(req), 40)
      return traceStep('auth.google', () => googleOAuth.start(req, res))
    }
    const google = googleOAuth ? await traceStep('auth.google', () => googleOAuth.identity(req)) : undefined
    const session = credential(req, host)
    const googleAccount = async ({ subject, email }: GoogleIdentity) => {
      // A linked Google ID takes precedence even if its email changes to
      // another player's. Only an email match can need a first link.
      const { rows } = await db.query<Account & { admin: boolean }>(`
        SELECT a.*, EXISTS (SELECT FROM admin_accounts WHERE owner=a.owner) AS admin
        FROM accounts a WHERE google_subject=$1 OR email=$2
        ORDER BY (google_subject=$1) DESC NULLS LAST LIMIT 1`, [subject, email])
      return rows[0]
    }
    const signedOutState = async (clearGoogle = false) => {
      if (publicOrigin) {
        const current = readCookie(req, guestCookie)
        const guest = publicGuestOwner(req, host)
        // Registration retires the guest seat across all replicas. A copied
        // cookie from before signup can only start a new anonymous profile.
        const claimed = guest && (await traceStep('db.guest', () =>
          db.query('SELECT 1 FROM accounts WHERE owner=$1', [guest]))).rowCount
        setCookie(res, guestCookie, current && guest && !claimed ? current : secret(), guestSeconds)
      }
      if (clearGoogle || !google) return signedOut
      const account = await traceStep('auth.lookup', () => googleAccount(google))
      return { ...signedOut, verifiedEmail: google.email, emailRegistered: !!account,
        needsGoogleLink: account && googleLinkChallenge(account, google),
        ...(!google.authoritative && account?.google_subject !== google.subject && { needsGoogleEmailVerification: true }) }
    }
    if (operation === 'account') {
      const params = new URLSearchParams(req.url!.split('?')[1])
      const identityOnly = params.has('refresh')
      return ordered(async () => {
        let signed = await active(session, !identityOnly)
        if (signed?.due && !params.has('passive')) {
          const owner = signed.owner
          const renewed = await transaction(async () => {
            await traceStep('db.lock', () => lockOwner(db, owner))
            // A concurrent visit, logout or expiry may have won the lock.
            const result = await db.query(`
              UPDATE sessions SET signed_in_at=${signedInAt}, expires=statement_timestamp() + $2 * interval '1 second'
              WHERE token=$1 AND expires>clock_timestamp() AND expires<=statement_timestamp() + $3 * interval '1 second'`,
              [session, sessionSecs, renewWithinSecs])
            if (result.rowCount) await notify('sessions', owner)
            return !!result.rowCount
          })
          if (renewed) {
            setCookie(res, cookie, readCookie(req, cookie)!, sessionSecs)
            await refresh(owner, false)
          } else signed = await active(session, !identityOnly)
        }
        if (identityOnly) return signed ? accountIdentity(signed) : { user: null }
        return signed ? present(signed) : signedOutState()
      })
    }
    if (req.method !== 'POST' || !operation || operation === 'other') throw new Invalid(404, 'Unknown operation.')
    if (!admitted && req.headers.origin !== host)
      throw new Invalid(403, 'Accounts require a local connection or the configured HTTPS origin.')
    const googleSignIn = url === '/api/email' ? google : undefined
    if (url === '/api/email' && !googleSignIn) throw new Invalid(401, 'Sign in with Google first.')
    if (!admitted && !session && ['/api/profile', '/api/logout', '/api/logout-all', '/api/password', '/api/code', '/api/display-name'].includes(url))
      throw new Invalid(401, 'Your session changed. Sign in again.')
    const p = await traceStep('http.read_body', () => readBody(req, acceptsProfile(url)))
    const register = url === '/api/register' || (!!googleSignIn && p.username !== undefined)
    if (register && !registration) throw new Invalid(403, 'Account creation is closed on this server.')
    async function requireAccount() {
      const signed = await active(session)
      if (!signed || signed.username !== p.user || (p.accountId !== undefined && p.accountId !== storageId(signed.owner)))
        throw new Invalid(401, 'Your session changed. Sign in again.')
      return signed
    }
    async function signedMutation<T>(fn: (signed: Account) => Promise<T>) {
      const owner = (await requireAccount()).owner
      return transaction(async () => {
        await traceStep('db.lock', () => lockOwner(db, owner))
        return fn(await requireAccount())
      })
    }
    const address = clientNetwork(req)
    if (url === '/api/verification-details') {
      const purpose = p.purpose
      if (purpose !== 'verify' && purpose !== 'google-email')
        throw new Invalid(400, 'Unknown verification purpose.')
      await limit('verify-ip:' + address, 60)
      return ordered(async () => {
        const proof = await traceStep('db.email_proof', () => readEmailProof(db, p.emailToken, purpose))
        if (purpose === 'google-email' && (!google || proof.google_subject !== google.subject || proof.email !== google.email))
          throw new Invalid(401, 'Sign in with the Google account that requested this link.')
        return { email: proof.email }
      })
    }
    if (url === '/api/request-verification') {
      if (!emailVerification) throw new Invalid(503, 'Email verification is unavailable on this server.')
      const email = emailAddress(p.email)
      await limit('send-ip:' + address, 10)
      await limit('send-email:' + email, 3)
      await limit('send-email-global', 100)
      const delivery = await ordered(() => transaction(async () => {
        const signed = await active(session)
        if (signed || p.user !== undefined) throw new Invalid(409, 'Sign out before requesting verification for another account.')
        if (!registration && !google) throw new Invalid(403, 'Account creation is closed on this server.')
        const googleMail = google && !google.authoritative && email === google.email
        if ((await db.query('SELECT 1 FROM accounts WHERE email=$1', [email])).rowCount && !googleMail)
          return { purpose: 'existing' } as const
        const purpose = googleMail ? 'google-email' : 'verify'
        const token = await traceStep('db.email_proof', () => createEmailProof(db, {
          email, owner: null, purpose, google_subject: googleMail ? google.subject : null,
        }))
        return { purpose, token } as const
      }))
      await traceStep('auth.send_email', () => sendVerification(email, host, delivery))
      return { verificationSent: true }
    }
    if (url === '/api/display-name') {
      const name = username(p.username)
      // A syntactically valid cookie is untrusted. Allocate only after the
      // session and submitted identity match, then recheck under lock below.
      const signed = await ordered(requireAccount)
      await limit('rename:' + signed.owner, 10)
      return ordered(async () => {
        const account = await signedMutation(async signed => {
          try {
            const { rows } = await db.query<Account>('UPDATE accounts SET username=$1 WHERE owner=$2 RETURNING *', [name, signed.owner])
            if (signed.username !== name) await renameLiveSeats(db, connection.schema, signed.owner, name)
            await notify('sessions', signed.owner)
            return rows[0]
          } catch (error) {
            if ((error as pg.DatabaseError).code === '23505') throw new Invalid(409, 'That display name is taken.')
            throw error
          }
        })
        await refresh(account.owner, false)
        return present(account)
      })
    }
    if (url === '/api/profile')
      return ordered(async () => {
        let changed: string | undefined
        const result = await signedMutation(async signed => {
          // Only the first device to claim this tip under the owner lock shows it.
          const claim = p.claimTip !== undefined
          if (!claim && p.version !== signed.version) {
            res.statusCode = 409
            return { error: 'Your save changed on another device.', ...present(signed) }
          }
          let data: string
          if (claim) {
            const match = p.match
            // Only the Discord invitation appears outside a match. Table
            // shortcuts still require a seat and skip lessons, including free play.
            if (p.claimTip === 'discord') {
              if (match !== undefined) return { claimed: false }
            } else if (!identifier(match) || !(await db.query(
              `SELECT 1 FROM matches WHERE id=$1 AND (c=$2 OR r=$2)
                AND data::json->>'lesson' IS NULL AND (data::json->>'runId') IS DISTINCT FROM 'lessons'
                AND (NOT $3::boolean OR (c='AI' OR r='AI') AND data::json->>'room' IS NULL)`,
              [match, signed.owner, p.claimTip === 'opponent-moves'])).rowCount) return { claimed: false }
            data = traceSync('auth.profile', () => claimProfileTip(p.claimTip, signed.profile))
          } else {
            const rewards = isRecord(p.data) && (p.data.cardAnimations || p.data.cardStyles)
              ? await playerRewards(db, signed.owner) : []
            data = traceSync('auth.profile', () => serializeProfile(p.data, signed.profile, rewards))
          }
          const autoShareReplay = claim ? signed.auto_share_replay : replayPreference(p.data, signed.auto_share_replay)
          const preferences = { autoShareReplay, ...(p.confirmArtwork === true && { artworkSaved: true }),
            ...(isRecord(p.data) && p.data.deckPrefs !== undefined && { deckPrefsSaved: true }),
            ...(isRecord(p.data) && p.data.printings !== undefined && { printingsSaved: true }),
            ...(isRecord(p.data) && p.data.cardAnimations !== undefined && { cardAnimationsSaved: true }) }
          if (data === signed.profile && autoShareReplay === signed.auto_share_replay)
            return claim ? { claimed: false } : { version: signed.version, ...preferences }
          if (publicOrigin && !saveBytes(signed.owner, Buffer.byteLength(data)))
            throw new Invalid(429, 'Large saves are arriving too quickly. Wait a few seconds and retry sync.')
          const version = signed.version + 1
          await traceStep('db.save', () => db.query(
            'UPDATE accounts SET profile=$2,version=$3,auto_share_replay=$4 WHERE owner=$1',
            [signed.owner, data, version, autoShareReplay]))
          if (!claim && isRecord(p.data) && p.data.portrait && p.data.portrait !== JSON.parse(signed.profile).portrait) {
            await db.query('SELECT pg_notify($1,$2)', [clusterChannel(connection.schema, 'game'),
              JSON.stringify({ portraitOwner: signed.owner })])
          }
          await notify('profile', signed.owner)
          changed = signed.owner
          return claim ? { claimed: true } : { version, ...preferences }
        })
        if (changed) await refresh(changed, true)
        return result
      })
    if (url === '/api/logout' || url === '/api/logout-all')
      return ordered(async () => {
        const owner = await signedMutation(async signed => {
          if (url === '/api/logout-all') await db.query('DELETE FROM sessions WHERE owner=$1', [signed.owner])
          else await db.query('DELETE FROM sessions WHERE token=$1', [session])
          await notify('sessions', signed.owner)
          return signed.owner
        })
        await refresh(owner, false)
        setCookie(res, cookie, '', 0)
        if (google) googleOAuth!.clear(res)
        return signedOutState(!!google)
      })
    const reset = url === '/api/recover'
    const change = url === '/api/password'
    const renew = url === '/api/code'
    await limit((googleSignIn ? 'provider-ip:' : 'ip:') + address, 60)
    if (register && publicOrigin) await limit('register:' + address, 5)
    const passwordSignup = register && !googleSignIn
    const displayName = register ? username(p.username) : ''
    const passwordIdentity = !register && !change && !renew && !googleSignIn
    if (passwordIdentity && p.email === undefined) throw new Invalid(401, 'Enter your account email.')
    const login = passwordIdentity ? emailAddress(p.email) : ''
    const lookup = async () => {
      if (change || renew) {
        const signed = await requireAccount()
        // Only a recent provider sign-in can add credentials. Recheck the
        // original sign-in time under the owner lock, even after renewal.
        if (!signed.password) {
          const provider = signed.email && googleOAuth && signed.google_subject
          if (!provider || !signed.recent)
            throw new Invalid(403, 'Sign out, sign back in with the same account, then try again within five minutes.')
        }
        return signed
      }
      if (await active(session, false)) throw new Invalid(409, 'Sign out before switching accounts.')
      if (register)
        return (await db.query<Account>('SELECT * FROM accounts WHERE lower(username)=lower($1)', [displayName])).rows[0]
      if (googleSignIn) return googleAccount(googleSignIn)
      return (await db.query<Account>('SELECT * FROM accounts WHERE email=$1', [login])).rows[0]
    }
    const old = await ordered(() => traceStep('auth.lookup', lookup))
    const name = register ? displayName : change || renew ? old.username : googleSignIn?.email ?? login
    const denied = new Invalid(401, reset ? 'Account or recovery key is incorrect.' : 'Account or password is incorrect.')
    const link = googleSignIn && !register && old ? googleLinkChallenge(old, googleSignIn) : undefined
    const needsPassword = (passwordIdentity && !reset) || link === 'password'
    let guestOwner: string | undefined
    const googleProof = googleSignIn && !googleSignIn.authoritative && (register || old?.google_subject !== googleSignIn.subject)
    async function mailbox(consume = false) {
      if (!passwordSignup && !googleProof) return undefined
      const proof = await traceStep('db.email_proof', () =>
        readEmailProof(db, p.emailToken, passwordSignup ? 'verify' : 'google-email', consume))
      if (googleProof && (proof.google_subject !== googleSignIn.subject || proof.email !== googleSignIn.email))
        throw new Invalid(403, 'This verification link belongs to another account.')
      return proof.email
    }
    const verified = await ordered(() => mailbox()) ?? googleSignIn?.email
    if (needsPassword && (typeof p.password !== 'string' || !p.password || p.password.length > 1024)) throw denied
    const attempt = reset ? 'recovery:' + login : change || renew ? 'settings:' + old.owner
      : 'login:' + address + ':' + name.toLowerCase()
    if (reset || change || renew || needsPassword) await limit(attempt, 12)
    if (register && (!verified || (p.email !== undefined && emailAddress(p.email) !== verified)))
      throw new Invalid(403, 'Verify the address you want to register.')
    if (register) {
      if (publicOrigin) {
        guestOwner = publicGuestOwner(req, host)
      } else if (!googleSignIn || p.token !== undefined) {
        if (!tokenOK(p.token)) throw new Invalid(400, 'Missing guest seat.')
        guestOwner = digest(p.token)
      }
      if (old) throw new Invalid(409, 'That display name is taken.')
    } else if (reset) {
      if (!old || !verifyRecoveryCode(p.code, old.recovery)) throw denied
    } else if (googleSignIn) {
      if (!old) throw new Invalid(404, 'Choose a display name to create your account.')
      if (link === 'unavailable') throw new Invalid(403, 'Use your recovery key to set a password, or contact the server operator.')
      if (link === 'password' && !(await traceStep('auth.verify_password', () => verifyPassword(p.password, old.password)))) throw denied
    } else if (!((change || renew) && !old.password)) {
      if (!(await traceStep('auth.verify_password', () => verifyPassword(p.password, old?.password)))) throw denied
    }
    const password = passwordSignup || reset || change
      ? await traceStep('auth.hash_password', () => hashNewPassword(register ? p.password : p.newPassword, name)) : null
    const code = register || reset || change || renew ? secret() : undefined
    return ordered(async () => {
      const owner = register ? guestOwner ?? digest(secret()) : old.owner
      traceOwner(owner)
      const token = secret()
      const result = await transaction(async () => {
        await traceStep('db.lock', () => lockOwner(db, owner))
        let account = await traceStep('auth.lookup', lookup)
        if (!register && (!account || account.owner !== owner || account.password !== old.password ||
            account.recovery !== old.recovery || account.email !== old.email || account.google_subject !== old.google_subject)) throw denied
        if (googleSignIn && !register && googleLinkChallenge(account, googleSignIn) !== link) throw denied
        await mailbox(true)
        if (renew) {
          await db.query('UPDATE accounts SET recovery=$1 WHERE owner=$2', [digest(code!), owner])
          await clearAttempts(attempt, 'recovery:' + (account.email ?? name).toLowerCase())
          return { ...present(account), code }
        }
        if (googleSignIn) {
          if (!(await traceStep('auth.google', () => googleOAuth!.identity(req)))) throw new Invalid(401, 'Sign in with Google again.')
          // Proof cookies expire after five minutes. Share redemptions between
          // replicas and roll back consumption if name selection/registration fails.
          const used = await db.query(`INSERT INTO account_attempts(bucket,expires,attempts)
            VALUES ($1,now()+interval '10 minutes',1) ON CONFLICT DO NOTHING RETURNING 1`, [digest('oauth-proof:' + googleSignIn.proofId)])
          if (!used.rowCount) throw new Invalid(401, 'Sign in with Google again.')
          if (!register && account.google_subject && account.google_subject !== googleSignIn.subject)
            throw new Invalid(409, 'This email belongs to a different Google identity.')
        }
        if (register) {
          const rewards = guestOwner ? await playerRewards(db, guestOwner) : []
          const data = traceSync('auth.profile', () => serializeProfile(p.data ?? {}, undefined, rewards, !!guestOwner))
          const created = await db.query<Account>(`
            INSERT INTO accounts(owner,username,password,recovery,profile,email,google_subject,auto_share_replay)
            VALUES($1,$2,$3,$4,$5,$6,$7,$8)
            ON CONFLICT DO NOTHING RETURNING *`,
            [owner, displayName, password, digest(code!), data, verified, googleSignIn?.subject ?? null, replayPreference(p.data)])
          if (!created.rowCount) throw new Invalid(409, 'Email, display name or guest seat already in use.')
          account = created.rows[0]
          if (guestOwner) await traceStep('db.claim_games', () => claimGuestGames(db, owner, account.username))
        } else if (googleSignIn && !account.google_subject) {
          try {
            await db.query('UPDATE accounts SET google_subject=$1 WHERE owner=$2', [googleSignIn.subject, account.owner])
          } catch (error) {
            if ((error as pg.DatabaseError).code === '23505') throw new Invalid(409, 'This Google identity is already linked.')
            throw error
          }
        }
        if (change || reset) {
          // Recovery removes the pinned ID. The next Google sign-in must
          // qualify for a first link against the current account email.
          await db.query(`UPDATE accounts SET password=$1, recovery=$2,
            google_subject=CASE WHEN $4 THEN NULL ELSE google_subject END WHERE owner=$3`,
            [password, digest(code!), account.owner, reset])
          await db.query('DELETE FROM sessions WHERE owner=$1', [account.owner])
          account.password = password
        }
        await db.query('DELETE FROM sessions WHERE owner=$1 AND expires<=now()', [owner])
        if (!register && !change && !reset) {
          await db.query(`DELETE FROM sessions WHERE token IN
            (SELECT token FROM sessions WHERE owner=$1 ORDER BY expires DESC, token OFFSET $2)`, [account.owner, sessionLimit - 1])
        }
        await traceStep('db.issue_session', () => db.query(`
          INSERT INTO sessions(token,owner,expires,signed_in_at) VALUES($1,$2,now()+$3*interval '1 second',now())`,
          [sessionId(token, host), account.owner, sessionSecs]))
        await notify('sessions', owner)
        const identifier = (account.email ?? account.username).toLowerCase()
        if (register || change || reset)
          await clearAttempts('login:' + address + ':' + identifier, 'recovery:' + identifier, 'settings:' + account.owner)
        else if (needsPassword) await clearAttempts(attempt)
        return { ...present(account), code: googleSignIn ? undefined : code }
      })
      if (!renew) {
        setCookie(res, cookie, token, sessionSecs)
        if (publicOrigin && register && guestOwner) setCookie(res, guestCookie, '', 0)
        if (google) googleOAuth!.clear(res)
        await refresh(owner, false)
      }
      return result
    })
  }
  let pending = 0
  let saves = 0
  async function http(req: Request, res: Reply) {
    res.setHeader('Content-Type', 'application/json')
    res.setHeader('Cache-Control', 'no-store')
    res.setHeader('X-Content-Type-Options', 'nosniff')
    res.setHeader('X-Frame-Options', 'DENY')
    // Bound buffered bodies and pending database work, even when callers
    // disconnect while a credential check is still running.
    const url = req.url!.split('?')[0]
    const save = acceptsProfile(url)
    pending++
    if (save) saves++
    try {
      if (pending > 32 || (save && saves > 8))
        throw new Invalid(429, 'The account service is busy. Try again shortly.')
      const result = await handle(req, res)
      res.end(traceSync('http.encode', () => JSON.stringify(result)))
    } catch (error) {
      if (!req.complete) res.setHeader('Connection', 'close')
      if (!(error instanceof Invalid) || error.status >= 500) traceException(error)
      if (error instanceof Invalid) {
        res.statusCode = error.status
        res.end(JSON.stringify({ error: error.message }))
      } else {
        annotateStep({ error_type: error instanceof pg.DatabaseError ? 'database' : 'internal' })
        console.error('Account request failed:', (error as { code?: string })?.code ?? 'internal error')
        res.statusCode = 500
        res.end(JSON.stringify({ error: 'Unable to update the account. Please retry.' }))
      }
    } finally {
      pending--
      if (save) saves--
    }
  }
  return {
    http, hello, authorizeWrite, authorizedSockets, checkSockets,
    socket: (ws: GameSocket) => socketActive(ws) ? sockets.get(ws) : undefined,
    close: () => ordered(() => db.end()),
  }
}
