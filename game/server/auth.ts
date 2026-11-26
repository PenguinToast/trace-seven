import { randomBytes, createHash, scrypt, timingSafeEqual } from 'node:crypto'
import type { IncomingMessage, ServerResponse } from 'node:http'
import pg from 'pg'
import { WebSocket } from 'ws'
import { cards, formats } from '../catalog.ts'
import { chapterCount } from '../story/index.ts'
import { minPasswordLength, maxPasswordLength } from '../protocol.ts'
import { accountSchema } from './schema.ts'
import { authClusterSchema } from './authClusterSchema.ts'
import { clusterChannel } from './clusterEvents.ts'
import { verifiedEmail } from './accessIdentity.ts'
import { accountOrigin, clientAddress, publicOrigin } from './network.ts'
import { budget, send } from './transport.ts'
import { limits } from './limits.ts'
import { Invalid as LimitError, plain } from './validation.ts'

class Invalid extends Error {
  status: number
  constructor(status: number, message: string) {
    super(message)
    this.status = status
  }
}
const secret = () => randomBytes(32).toString('base64url')
const digest = (s: string) => createHash('sha256').update(s).digest('hex')
const tokenOK = (s: unknown): s is string => typeof s === 'string' && /^[a-f0-9]{64}$/.test(s)
const object = (x: unknown): x is Record<string, any> => !!x && typeof x === 'object' && !Array.isArray(x)
const sessionSecs = 14 * 86400
const sessionLimit = 8
const registration = !publicOrigin || process.env.PUBLIC_REGISTRATION === '1'
const emailSignupOrigin = process.env.CLOUDFLARE_ACCESS_ORIGIN || undefined
if (emailSignupOrigin) {
  const url = new URL(emailSignupOrigin)
  if (url.protocol !== 'https:' || url.origin !== emailSignupOrigin)
    throw Error('CLOUDFLARE_ACCESS_ORIGIN must be a canonical HTTPS origin without a trailing slash.')
}
const signedOut = publicOrigin ? { user: null, requiresAccount: true, registration } : { user: null }
const cookie = publicOrigin ? '__Host-netrunner' : 'netrunner'
// A session issued through Access also requires the same verified identity on
// HTTP and WebSocket requests. Existing local and tailnet tokens retain their format.
const sessionId = (value: string, email?: string) =>
  digest((publicOrigin ? publicOrigin + '\0' : '') + (email ? email + '\0' : '') + value)
function credential(req: IncomingMessage, email?: string) {
  const parts = req.headers.cookie
    ?.split(';')
    .map((x) => x.trim())
    .filter((x) => x.startsWith(cookie + '='))
  if (parts?.length !== 1) return
  const value = parts[0].slice(cookie.length + 1)
  if (/^[\w-]{43}$/.test(value)) return sessionId(value, email)
}
function setSession(res: ServerResponse, value: string) {
  res.setHeader(
    'Set-Cookie',
    cookie +
      '=' +
      value +
      '; Path=/; SameSite=Strict; HttpOnly; Max-Age=' +
      (value ? sessionSecs : 0) +
      (publicOrigin ? '; Secure' : ''),
  )
}

// Memory-bound asynchronous hashing. Cap the number of concurrent KDFs so
// logins cannot starve gameplay or the file-serving thread pool.
let hashing = 0
async function derive(pass: string, salt = secret(), version = 's2') {
  if (hashing >= 2) throw new Invalid(429, 'Too many sign-in attempts. Try again shortly.')
  hashing++
  try {
    const key = await new Promise<Buffer>((resolve, reject) => {
      scrypt(pass, salt, 64, { N: 131072, r: 8, p: 1, maxmem: 160 * 1024 * 1024 }, (err, key) =>
        err ? reject(err) : resolve(key),
      )
    })
    return version + '.' + salt + '.' + key.toString('hex')
  } finally {
    hashing--
  }
}
function newPassword(value: unknown, name: string) {
  const lengthMessage = `Use a password of ${minPasswordLength}–${maxPasswordLength} characters.`
  if (typeof value !== 'string' || value.length > 1024 || /[\uD800-\uDFFF]/u.test(value))
    throw new Invalid(400, lengthMessage)
  const pass = value.normalize('NFC')
  const length = [...pass].length
  if (length < minPasswordLength || length > maxPasswordLength) throw new Invalid(400, lengthMessage)
  // Reject predictable whole passwords, without imposing composition rules.
  const lower = pass.trim().toLowerCase()
  const common = [name, 'password', 'netrunner', 'letmein', 'qwertyuiop', 'correct horse battery staple']
  if (
    !lower ||
    /^(\S{1,8})\1+$/u.test(lower) ||
    ['0123456789', '9876543210', 'abcdefghijklmnopqrstuvwxyz', 'qwertyuiopasdfghjklzxcvbnm']
      .some((pattern) => pattern.repeat(14).includes(lower)) ||
    common.some((word) => lower.startsWith(word) && /^[\p{N}\p{P}\s]*$/u.test(lower.slice(word.length)))
  )
    throw new Invalid(400, 'This password is easy to guess. Try a longer, unique passphrase.')
  return pass
}
function equal(a: string, b: string) {
  return a.length === b.length && timingSafeEqual(Buffer.from(a), Buffer.from(b))
}
function username(value: unknown) {
  if (typeof value !== 'string' || !/^[a-zA-Z0-9_]{3,24}$/.test(value))
    throw new Invalid(400, 'Use 3–24 letters, numbers or underscores for your username.')
  return value.toLowerCase()
}

async function gatewayEmail(req: IncomingMessage) {
  if (!publicOrigin) return undefined
  try {
    return await verifiedEmail(req)
  } catch {
    throw new Invalid(401, 'Your gateway sign-in could not be verified. Sign in again.')
  }
}

async function body(req: IncomingMessage, save: boolean) {
  if (!/^application\/json(?:;|$)/i.test(req.headers['content-type'] || ''))
    throw new Invalid(415, 'Expected JSON.')
  const chunks: Buffer[] = []
  const limit = save ? 1024 * 1024 : 8192
  const oversized = () => new Invalid(413, save ? 'Save is too large (maximum 1 MB).' : 'Request is too large.')
  if (Number(req.headers['content-length']) > limit) throw oversized()
  let size = 0
  for await (const part of req.iterator({ destroyOnReturn: false })) {
    size += part.length
    if (size > limit) throw oversized()
    chunks.push(part)
  }
  try {
    const data = JSON.parse(Buffer.concat(chunks).toString('utf8'))
    if (object(data)) return data
  } catch {}
  throw new Invalid(400, 'Invalid JSON.')
}

// Saves are client-owned, never a source of match authority. Deck drafts may
// be incomplete, but references must be safe to render on a second device.
function profile(data: unknown) {
  if (!object(data)) throw new Invalid(400, 'Missing save data.')
  const { custom, campaign } = data
  const only = (x: object, fields: string[]) => Object.keys(x).every((k) => fields.includes(k))
  if (custom !== undefined) {
    if (!object(custom) || Object.keys(custom).length > 500) throw new Invalid(400, 'Invalid deck library.')
    for (const [id, d] of Object.entries(custom)) {
      if (
        !tokenOK(id) ||
        !object(d) ||
        !only(d, ['name', 'plan', 'identity', 'side', 'format', 'cards']) ||
        !plain(d.name, 256) ||
        (d.plan !== undefined && !plain(d.plan, 8192, true)) ||
        typeof d.format !== 'string' ||
        !Object.hasOwn(formats, d.format) ||
        !['corp', 'runner'].includes(d.side) ||
        typeof d.identity !== 'string' ||
        cards[d.identity]?.type !== 'identity' ||
        cards[d.identity].side !== d.side ||
        !object(d.cards) ||
        !Object.entries(d.cards).every(([k, n]) => cards[k] && Number.isInteger(n) && n >= 0 && n <= 99)
      )
        throw new Invalid(400, 'A saved deck has invalid cards or format.')
    }
  }
  if (campaign !== undefined) {
    const c = campaign
    const strings = (x: unknown) =>
      object(x) && Object.keys(x).length <= 128 && Object.entries(x).every(([k, v]) =>
        /^[\w-]{1,64}$/.test(k) && !Object.hasOwn(Object.prototype, k) && plain(v, 1024),
      )
    if (
      !object(c) ||
      !only(c, ['edition', 'id', 'number', 'line', 'phase', 'flags', 'outcomes']) ||
      !plain(c.id, 128) ||
      (c.edition !== undefined && !plain(c.edition, 128)) ||
      !Number.isInteger(c.number) ||
      c.number < 1 ||
      c.number > chapterCount ||
      !Number.isSafeInteger(c.line) ||
      c.line < 0 ||
      !['opening', 'brief', 'closing', 'choice', 'response', 'end'].includes(c.phase) ||
      !strings(c.flags) ||
      (c.outcomes !== undefined && !strings(c.outcomes))
    )
      throw new Invalid(400, 'Invalid campaign progress.')
  }
  const json = JSON.stringify({ custom, campaign })
  if (Buffer.byteLength(json) > 1024 * 1024) throw new Invalid(413, 'Save is too large (maximum 1 MB).')
  return json
}

type Player = { owner: string; user: string | null; session?: string }
type Account = {
  owner: string
  username: string
  password: string | null
  email: string | null
  recovery: string
  profile: string
  version: number
}
function present(account: Account, identity?: string) {
  return {
    user: account.username, data: JSON.parse(account.profile), version: account.version,
    ...(account.email && { email: account.email, hasPassword: !!account.password }),
    ...(identity && { verifiedEmail: identity }),
  }
}

export async function accounts(game: pg.Client, verifiedSchema = false) {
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
  const db = new pg.Client({ connectionString: process.env.DATABASE_URL })
  db.on('error', () => {
    console.error('PostgreSQL session connection lost. Restart to recheck player sessions.')
    process.exit(1)
  })
  await db.connect()
  const { rows: [connection] } = await db.query('SELECT current_schema() AS schema, pg_backend_pid() AS pid')
  const channel = clusterChannel(connection.schema, 'account')
  if (publicOrigin) await db.query("SET statement_timeout = '15s'; SET lock_timeout = '5s'")
  const quota = limits(db)
  const saveBytes = budget(4 * 1024 * 1024, 256 * 1024)
  // Independent of game transactions. Serialize handshakes with session
  // revocation so an in-flight upgrade cannot resurrect a signed-out seat.
  let queue: Promise<unknown> = Promise.resolve()
  function ordered<T>(fn: () => Promise<T>) {
    const answer = queue.then(fn)
    queue = answer.catch(() => {})
    return answer
  }
  const sockets = new Map<WebSocket, Player>()
  // Password hashing and body parsing happen before taking this lock. Every
  // credential commit for one owner shares its order with game commands.
  function lockOwner(client: pg.Client, owner: string, shared = false) {
    const lock = shared ? 'pg_advisory_xact_lock_shared' : 'pg_advisory_xact_lock'
    return client.query(`SELECT ${lock}(hashtextextended(current_schema() || ':account:' || $1, 0))`, [owner])
  }
  async function transaction<T>(fn: () => Promise<T>) {
    await db.query('BEGIN')
    try {
      const result = await fn()
      await db.query('COMMIT')
      return result
    } catch (error) {
      await db.query('ROLLBACK')
      throw error
    }
  }
  async function notify(type: 'profile' | 'sessions', owner: string) {
    await db.query('SELECT pg_notify($1,$2)', [channel, type + ':' + owner])
  }
  // The database delivers these hints only after commit. Derive both
  // recipients and their authorization from local sockets and committed rows.
  async function refresh(owner: string, profileChanged: boolean) {
    const devices = [...sockets].filter(([, p]) => p.owner === owner)
    if (!devices.length) return
    const { rows } = await db.query<{version: number; token: string | null}>(`
      SELECT a.version, s.token FROM accounts a LEFT JOIN sessions s
        ON s.owner=a.owner AND s.expires>now() WHERE a.owner=$1`, [owner])
    const valid = new Set(rows.map(row => row.token))
    for (const [ws, p] of devices) {
      if (p.session ? !valid.has(p.session) : rows.length > 0) ws.close(4001, 'Session changed')
      else if (profileChanged && p.user) send(ws, { profileVersion: rows[0].version })
    }
  }
  db.on('notification', event => {
    if (event.channel !== channel || event.processId === connection.pid) return
    const parts = /^(profile|sessions):([a-f0-9]{64})$/.exec(event.payload ?? '')
    if (parts) void ordered(() => refresh(parts[2], parts[1] === 'profile')).catch(() => {
      console.error('Unable to recheck player sessions after an account change.')
      process.exit(1)
    })
  })
  await db.query('LISTEN ' + channel)
  // Reads and fanout use their existing repeatable-read snapshot so the
  // session decision and private game state refer to the same commit.
  async function authorizedSockets(candidates: WebSocket[], client: pg.Client) {
    const devices = candidates.flatMap(ws => {
      const player = sockets.get(ws)
      return player && ws.readyState === WebSocket.OPEN ? [{ ws, player }] : []
    })
    const allowed = new Set<WebSocket>()
    if (!devices.length) return allowed
    const { rows } = await client.query<{ index: number }>(`
      SELECT (p.ordinality - 1)::integer AS index
      FROM unnest($1::text[], $2::text[]) WITH ORDINALITY AS p(owner,token,ordinality)
      WHERE (p.token IS NULL AND NOT EXISTS (SELECT 1 FROM accounts a WHERE a.owner=p.owner))
         OR EXISTS (SELECT 1 FROM sessions s WHERE s.owner=p.owner AND s.token=p.token AND s.expires>now())`,
      [devices.map(d => d.player.owner), devices.map(d => d.player.session ?? null)])
    for (const row of rows) allowed.add(devices[row.index].ws)
    for (const { ws } of devices) if (!allowed.has(ws)) ws.close(4001, 'Session changed')
    return allowed
  }
  async function authorize(ws: WebSocket, client: pg.Client) {
    const p = sockets.get(ws)
    if (!p || ws.readyState !== WebSocket.OPEN) return false
    await lockOwner(client, p.owner, true)
    const valid = p.session
      ? (await client.query('SELECT 1 FROM sessions WHERE owner=$1 AND token=$2 AND expires>now()', [p.owner, p.session])).rowCount
      : !(await client.query('SELECT 1 FROM accounts WHERE owner=$1', [p.owner])).rowCount
    if (!valid) ws.close(4001, 'Session changed')
    return !!valid
  }
  async function active(session?: string, full = true) {
    if (!session) return
    const result = await db.query<Account & { expires: Date }>(
      `
      SELECT ${full ? 'a.*' : 'a.owner, a.username'}, expires
      FROM sessions JOIN accounts a USING(owner) WHERE token=$1 AND expires>now()`,
      [session],
    )
    return result.rows[0]
  }
  async function hello(ws: WebSocket, req: IncomingMessage, p: Record<string, unknown>) {
    const reject = (auth: 'claimed' | 'changed', error: string) => {
      send(ws, { auth, error })
      ws.close(4001, 'Session changed')
      return undefined
    }
    const origin = accountOrigin(req)
    if (!origin || req.headers.origin !== origin)
      return reject('changed', 'Invalid account connection.')
    let identity
    try {
      identity = await gatewayEmail(req)
    } catch {
      return reject('changed', 'Your gateway sign-in could not be verified.')
    }
    return ordered(async () => {
      const session = credential(req, identity)
      const signed = await active(session, false)
      if (!signed && publicOrigin) return reject('changed', 'Sign in to play on this server.')
      if ((signed?.username ?? null) !== (p.user ?? null))
        return reject('changed', 'Session changed. Reconnect to continue.')
      let player: Player
      if (signed) {
        player = { owner: signed.owner, user: signed.username, session }
      } else {
        if (!tokenOK(p.token)) {
          ws.close(1008, 'Invalid guest')
          return
        }
        const owner = digest(p.token)
        if ((await db.query('SELECT 1 FROM accounts WHERE owner=$1', [owner])).rowCount)
          return reject('claimed', 'Sign in to recover this seat.')
        player = { owner, user: null }
      }
      if (ws.readyState !== WebSocket.OPEN) return
      sockets.set(ws, player)
      let expiry: NodeJS.Timeout | undefined
      if (signed) {
        const expiresAt = signed.expires.getTime()
        const checkExpiry = () => {
          const remaining = expiresAt - Date.now()
          // Node timeouts accept at most a signed 32-bit millisecond delay.
          if (remaining > 0) expiry = setTimeout(checkExpiry, Math.min(remaining, 2 ** 31 - 1)).unref()
          else ws.close(4001, 'Session expired')
        }
        checkExpiry()
      }
      ws.once('close', () => {
        clearTimeout(expiry)
        sockets.delete(ws)
      })
      return player
    })
  }
  async function limit(key: string, max: number) {
    const allowed = await ordered(() => transaction(async () => {
      // Keep a bounded set of counters across all pods. This lock covers
      // only the short counter update, never a credential check.
      await db.query("SELECT pg_advisory_xact_lock(hashtextextended(current_schema() || ':account-attempts',0))")
      await db.query('DELETE FROM account_attempts WHERE expires<=now()')
      return (await db.query(`INSERT INTO account_attempts(bucket,expires,attempts)
        SELECT $1, now()+interval '10 minutes', 1
        WHERE EXISTS(SELECT 1 FROM account_attempts WHERE bucket=$1)
          OR NOT EXISTS(SELECT 1 FROM account_attempts OFFSET 9999 LIMIT 1)
        ON CONFLICT (bucket) DO UPDATE SET attempts=account_attempts.attempts+1
        WHERE account_attempts.attempts < $2 RETURNING 1`, [digest(key), max])).rowCount
    }))
    if (!allowed) throw new Invalid(429, 'Too many attempts. Try again in ten minutes.')
  }
  async function clearAttempts(...keys: string[]) {
    await db.query('DELETE FROM account_attempts WHERE bucket = ANY($1::text[])', [keys.map(digest)])
  }
  async function registrationRoom() {
    if (!publicOrigin) return
    await quota.write()
    if ((await db.query('SELECT 1 FROM accounts LIMIT 1 OFFSET 499')).rowCount)
      throw new Invalid(403, 'Account creation is closed. This server is full.')
  }
  async function handle(req: IncomingMessage, res: ServerResponse) {
    const url = req.url!.split('?')[0]
    const host = accountOrigin(req)
    const site = req.headers['sec-fetch-site']
    if (!host || (req.headers.origin && req.headers.origin !== host) ||
        (site && site !== 'none' && site !== 'same-origin'))
      throw new Invalid(403, 'Use the same origin to access your account.')
    const identity = await gatewayEmail(req)
    const session = credential(req, identity)
    async function signedOutState() {
      if (!identity) return publicOrigin && emailSignupOrigin ? { ...signedOut, emailSignupOrigin } : signedOut
      const linked = await db.query('SELECT 1 FROM accounts WHERE email=$1', [identity])
      return { ...signedOut, verifiedEmail: identity, emailRegistered: !!linked.rowCount }
    }
    if (url === '/api/account' && req.method === 'GET') {
      return ordered(async () => {
        const signed = await active(session)
        return signed ? present(signed, identity) : signedOutState()
      })
    }
    if (
      req.method !== 'POST' ||
      !['register', 'login', 'email', 'link-email', 'password', 'logout', 'profile', 'code', 'recover'].some(
        (op) => url === '/api/' + op,
      )
    )
      throw new Invalid(404, 'Unknown operation.')
    if (req.headers.origin !== host)
      throw new Invalid(403, 'Accounts require a local connection or the configured HTTPS origin.')
    const emailSignIn = url === '/api/email'
    const link = url === '/api/link-email'
    if ((emailSignIn || link) && !identity) throw new Invalid(401, 'Sign in through the email gateway first.')
    if (!session && ['/api/profile', '/api/logout', '/api/password', '/api/code', '/api/link-email'].includes(url))
      throw new Invalid(401, 'Your session changed. Sign in again.')
    const p = await body(req, url === '/api/profile' || (url === '/api/register' && !publicOrigin))
    const register = url === '/api/register' || (emailSignIn && p.username !== undefined)
    if (register && !registration) throw new Invalid(403, 'Account creation is closed on this server.')
    if (register && p.email !== undefined && p.email !== '') {
      if (!identity || typeof p.email !== 'string' || p.email.trim().toLowerCase() !== identity)
        throw new Invalid(403, 'Sign in through the email gateway with this address before registering it.')
    }
    async function requireAccount() {
      const signed = await active(session)
      if (!signed || signed.username !== p.user)
        throw new Invalid(401, 'Your session changed. Sign in again.')
      return signed
    }
    async function signedMutation<T>(fn: (signed: Account) => Promise<T>) {
      const owner = (await requireAccount()).owner
      return transaction(async () => {
        await lockOwner(db, owner)
        return fn(await requireAccount())
      })
    }
    if (url === '/api/profile')
      return ordered(async () => {
        let changed: string | undefined
        const result = await signedMutation(async signed => {
          if (p.version !== signed.version) {
            res.statusCode = 409
            return { error: 'Your save changed on another device.', ...present(signed, identity) }
          }
          const data = profile(p.data)
          if (data === signed.profile) return { version: signed.version }
          if (publicOrigin && !saveBytes(signed.owner, Buffer.byteLength(data)))
            throw new Invalid(429, 'Large saves are arriving too quickly. Wait a few seconds and retry sync.')
          await quota.write()
          const version = signed.version + 1
          await db.query('UPDATE accounts SET profile=$2,version=$3 WHERE owner=$1', [signed.owner, data, version])
          await notify('profile', signed.owner)
          changed = signed.owner
          return { version }
        })
        if (changed) await refresh(changed, true)
        return result
      })
    if (url === '/api/logout')
      return ordered(async () => {
        const owner = await signedMutation(async signed => {
          await db.query('DELETE FROM sessions WHERE token=$1', [session])
          await notify('sessions', signed.owner)
          return signed.owner
        })
        await refresh(owner, false)
        setSession(res, '')
        return signedOutState()
      })
    const reset = url === '/api/recover'
    const change = url === '/api/password'
    const renew = url === '/api/code'
    const name = emailSignIn && !register ? identity! : username(change || renew || link ? p.user : p.username)
    const address = clientAddress(req)
    await limit('ip:' + address, 60)
    if (register && publicOrigin) await limit('register:' + address, 5)
    if (emailSignIn && !register && session) {
      const signed = await ordered(() => active(session))
      if (signed && signed.email === identity) return present(signed, identity)
    }
    const lookup = async (full = false) => {
      if (change || renew || link) return requireAccount()
      if (await active(session, false)) throw new Invalid(409, 'Sign out before switching accounts.')
      if (register) await registrationRoom()
      const fields = full ? '*' : 'owner,email,password,recovery'
      const column = emailSignIn && !register ? 'email' : 'username'
      return (await db.query<Account>(`SELECT ${fields} FROM accounts WHERE ${column}=$1`, [name])).rows[0]
    }
    const old = await ordered(lookup)
    // Distributed guesses share a name budget. Exhausting the login budget
    // does not block recovery or password changes from a signed-in session.
    const attempt = (reset ? 'recovery:' : change || renew || link ? 'settings:' : 'login:') + name
    if (!register) await limit(attempt, 12)
    const denied = new Invalid(
      401,
      reset ? 'Username or recovery key is incorrect.' : 'Username or password is incorrect.',
    )
    if (register) {
      if (!publicOrigin && !emailSignIn && !tokenOK(p.token)) throw new Invalid(400, 'Missing guest seat.')
      if (old) throw new Invalid(409, 'That username is taken.')
    } else if (reset) {
      if (!old || typeof p.code !== 'string' || !equal(digest(p.code.trim()), old.recovery)) throw denied
    } else if (emailSignIn) {
      if (!old) throw new Invalid(404, 'Choose a display name to create your account.')
    } else if (!((change || renew) && identity && old?.email === identity)) {
      if (typeof p.password !== 'string' || p.password.length > 1024) throw denied
      const [version, salt] = old?.password?.split('.') ?? ['s2']
      // Legacy passwords were hashed byte for byte. Never normalize them.
      const pass = version === 's1' ? p.password : p.password.normalize('NFC')
      if (!pass.length || (version !== 's1' && /[\uD800-\uDFFF]/u.test(pass))) throw denied
      const hash = await derive(pass, salt, version)
      if (!old?.password || !equal(hash, old.password)) throw denied
    }
    if (link && old.email && old.email !== identity) throw new Invalid(409, 'This account already has a verified email.')
    const data = register ? profile(p.data ?? {}) : undefined
    const password =
      (register && !emailSignIn) || reset || change ? await derive(newPassword(register ? p.password : p.newPassword, name)) : null
    const code = register || reset || change || renew ? secret() : undefined
    return ordered(async () => {
      const owner = register ? digest(publicOrigin || emailSignIn ? secret() : p.token) : old.owner
      const token = secret()
      const result = await transaction(async () => {
        if (publicOrigin && register)
          await db.query("SELECT pg_advisory_xact_lock(hashtextextended(current_schema() || ':registrations',0))")
        await lockOwner(db, owner)
        // Recheck credential and session proofs after acquiring the owner's
        // guard. A peer may have consumed a recovery code during hashing.
        let account = await lookup(true)
        if (!register && (!account || account.owner !== owner || account.password !== old.password ||
            account.recovery !== old.recovery || account.email !== old.email)) throw denied
        if (link) {
          try {
            account = (await db.query<Account>('UPDATE accounts SET email=$1 WHERE owner=$2 RETURNING *', [identity, owner])).rows[0]
          } catch (error) {
            if ((error as pg.DatabaseError).code === '23505') throw new Invalid(409, 'This email is already linked to another account.')
            throw error
          }
          await clearAttempts(attempt)
          return present(account, identity)
        }
        if (renew) {
          await db.query('UPDATE accounts SET recovery=$1 WHERE owner=$2', [digest(code!), owner])
          await clearAttempts(attempt, 'recovery:' + name)
          return { ...present(account, identity), code }
        }
        if (register) {
          const created = await db.query<Account>(
            `
            INSERT INTO accounts(owner,username,password,recovery,profile,email) VALUES($1,$2,$3,$4,$5,$6)
            ON CONFLICT DO NOTHING RETURNING *`,
            [owner, name, password, digest(code!), data, identity ?? null],
          )
          if (!created.rowCount) throw new Invalid(409, identity ? 'Email or display name already in use.' : 'Username or guest seat already claimed.')
          account = created.rows[0]
        }
        if (change || reset) {
          await db.query('UPDATE accounts SET password=$1,recovery=$2 WHERE owner=$3', [
            password,
            digest(code!),
            account.owner,
          ])
          await db.query('DELETE FROM sessions WHERE owner=$1', [account.owner])
          account.password = password
        }
        await db.query('DELETE FROM sessions WHERE owner=$1 AND expires<=now()', [owner])
        if (!register && !change && !reset) {
          await db.query(
            `DELETE FROM sessions WHERE token IN
              (SELECT token FROM sessions WHERE owner=$1 ORDER BY expires DESC, token OFFSET $2)`,
            [account.owner, sessionLimit - 1],
          )
        }
        await db.query("INSERT INTO sessions VALUES($1,$2,now()+$3*interval '1 second')", [
          sessionId(token, identity),
          account.owner,
          sessionSecs,
        ])
        await notify('sessions', owner)
        await clearAttempts(attempt, ...(register || change || reset ? ['login:' + name, 'recovery:' + name, 'settings:' + name] : []))
        return { ...present(account, identity), code: emailSignIn ? undefined : code }
      })
      if (!link && !renew) {
        setSession(res, token)
        await refresh(owner, false)
      }
      return result
    })
  }
  let pending = 0
  let saves = 0
  async function http(req: IncomingMessage, res: ServerResponse) {
    res.setHeader('Content-Type', 'application/json')
    res.setHeader('Cache-Control', 'no-store')
    res.setHeader('X-Content-Type-Options', 'nosniff')
    res.setHeader('X-Frame-Options', 'DENY')
    // Bound buffered bodies and pending database work, even when callers
    // disconnect while a credential check is still running.
    const url = req.url!.split('?')[0]
    const save = url === '/api/profile' || (url === '/api/register' && !publicOrigin)
    pending++
    if (save) saves++
    try {
      if (pending > 32 || (save && saves > 8))
        throw new Invalid(429, 'The account service is busy. Try again shortly.')
      res.end(JSON.stringify(await handle(req, res)))
    } catch (error) {
      if (!req.complete) res.setHeader('Connection', 'close')
      if (error instanceof Invalid || error instanceof LimitError) {
        res.statusCode = error instanceof Invalid ? error.status : 507
        res.end(JSON.stringify({ error: error.message }))
      } else {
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
    http, hello, authorize, authorizedSockets,
    user: (ws: WebSocket) => sockets.get(ws)?.user,
    close: () => ordered(() => db.end()),
  }
}
