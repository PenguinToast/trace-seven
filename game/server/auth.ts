import { randomBytes, createHash, scrypt, timingSafeEqual } from 'node:crypto'
import type { IncomingMessage, ServerResponse } from 'node:http'
import pg from 'pg'
import { WebSocket } from 'ws'
import { cards, formats } from '../catalog.ts'
import { chapterCount } from '../story/index.ts'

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
const external = process.env.PUBLIC_ORIGIN
if (external && (!external.startsWith('https://') || new URL(external).origin !== external))
  throw Error('PUBLIC_ORIGIN must be a canonical HTTPS origin with no trailing slash')
const cookie = external ? '__Host-netrunner' : 'netrunner'
function origin(req: IncomingMessage) {
  const host = req.headers.host || ''
  if (external) return new URL(external).host === host ? external : undefined
  return /^(localhost|127\.0\.0\.1)(:\d+)?$/.test(host) &&
    ['127.0.0.1', '::1', '::ffff:127.0.0.1'].includes(req.socket.remoteAddress || '')
    ? 'http://' + host
    : undefined
}
function credential(req: IncomingMessage) {
  const part = req.headers.cookie
    ?.split(';')
    .map((x) => x.trim())
    .find((x) => x.startsWith(cookie + '='))
  return part && digest(part.slice(cookie.length + 1))
}
function setSession(res: ServerResponse, value: string) {
  res.setHeader(
    'Set-Cookie',
    cookie +
      '=' +
      value +
      '; Path=/; SameSite=Strict; HttpOnly; Max-Age=' +
      (value ? sessionSecs : 0) +
      (external ? '; Secure' : ''),
  )
}

// Memory-bound asynchronous hashing. Cap the number of concurrent KDFs so
// logins cannot starve gameplay or the file-serving thread pool.
let hashing = 0
async function derive(pass: unknown, salt = secret()) {
  if (typeof pass !== 'string' || [...pass].length < 12 || [...pass].length > 128)
    throw new Invalid(400, 'Use a password of 12–128 characters.')
  if (hashing >= 2) throw new Invalid(429, 'Too many sign-in attempts. Try again shortly.')
  hashing++
  try {
    const key = await new Promise<Buffer>((resolve, reject) => {
      scrypt(pass, salt, 64, { N: 131072, r: 8, p: 1, maxmem: 160 * 1024 * 1024 }, (err, key) =>
        err ? reject(err) : resolve(key),
      )
    })
    return 's1.' + salt + '.' + key.toString('hex')
  } finally {
    hashing--
  }
}
function equal(a: string, b: string) {
  return a.length === b.length && timingSafeEqual(Buffer.from(a), Buffer.from(b))
}
function username(value: unknown) {
  if (typeof value !== 'string' || !/^[a-zA-Z0-9_]{3,24}$/.test(value))
    throw new Invalid(400, 'Use 3–24 letters, numbers or underscores for your username.')
  return value.toLowerCase()
}

async function body(req: IncomingMessage) {
  if (!/^application\/json(?:;|$)/i.test(req.headers['content-type'] || ''))
    throw new Invalid(415, 'Expected JSON.')
  const chunks: Buffer[] = []
  let size = 0
  for await (const part of req.iterator({ destroyOnReturn: false })) {
    size += part.length
    if (size > 1024 * 1024) throw new Invalid(413, 'Save is too large (maximum 1 MB).')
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
  if (custom !== undefined) {
    if (!object(custom)) throw new Invalid(400, 'Invalid deck library.')
    for (const [id, d] of Object.entries(custom)) {
      if (
        !tokenOK(id) ||
        !object(d) ||
        typeof d.name !== 'string' ||
        (d.plan !== undefined && typeof d.plan !== 'string') ||
        !Object.hasOwn(formats, d.format) ||
        !['corp', 'runner'].includes(d.side) ||
        cards[d.identity]?.side !== d.side ||
        !object(d.cards) ||
        !Object.entries(d.cards).every(([k, n]) => cards[k] && Number.isInteger(n) && n >= 0 && n <= 99)
      )
        throw new Invalid(400, 'A saved deck has invalid cards or format.')
    }
  }
  if (campaign !== undefined) {
    const c = campaign
    const strings = (x: unknown) => object(x) && Object.values(x).every((v) => typeof v === 'string')
    if (
      !object(c) ||
      typeof c.id !== 'string' ||
      !Number.isInteger(c.number) ||
      c.number < 1 ||
      c.number > chapterCount ||
      !Number.isInteger(c.line) ||
      c.line < 0 ||
      !['opening', 'brief', 'closing', 'choice', 'response', 'end'].includes(c.phase) ||
      !strings(c.flags) ||
      (c.outcomes !== undefined && !strings(c.outcomes))
    )
      throw new Invalid(400, 'Invalid campaign progress.')
  }
  return JSON.stringify({ custom, campaign })
}

type Player = { owner: string; user: string | null; session?: string }
type Account = {
  owner: string
  username: string
  password: string
  recovery: string
  profile: string
  version: number
}
function present(account: Account) {
  return { user: account.username, data: JSON.parse(account.profile), version: account.version }
}

export async function accounts(game: pg.Client) {
  await game.query(`
    CREATE TABLE IF NOT EXISTS accounts (
      owner text PRIMARY KEY, username text UNIQUE NOT NULL, password text NOT NULL,
      recovery text NOT NULL, profile text NOT NULL, version integer NOT NULL DEFAULT 1,
      created timestamptz NOT NULL DEFAULT now()
    );
    CREATE TABLE IF NOT EXISTS sessions (
      token text PRIMARY KEY, owner text NOT NULL REFERENCES accounts(owner) ON DELETE CASCADE,
      expires timestamptz NOT NULL
    );
    CREATE INDEX IF NOT EXISTS sessions_owner ON sessions(owner);
    CREATE INDEX IF NOT EXISTS sessions_expiry ON sessions(expires);
    DELETE FROM sessions WHERE expires <= now()
  `)
  const db = new pg.Client({ connectionString: process.env.DATABASE_URL })
  db.on('error', () => {
    console.error('PostgreSQL session connection lost. Restart to recheck player sessions.')
    process.exit(1)
  })
  await db.connect()
  // Independent of game transactions. Serialize handshakes with session
  // revocation so an in-flight upgrade cannot resurrect a signed-out seat.
  let queue: Promise<unknown> = Promise.resolve()
  function ordered<T>(fn: () => Promise<T>) {
    const answer = queue.then(fn)
    queue = answer.catch(() => {})
    return answer
  }
  const sockets = new Map<WebSocket, Player>()
  function revoke(shouldClose: (p: Player) => boolean) {
    for (const [ws, p] of sockets) if (shouldClose(p)) ws.close(4001, 'Session changed')
  }
  async function active(session?: string) {
    if (!session) return
    const result = await db.query<Account & { ttl: number }>(
      `
      SELECT a.*, extract(epoch from (expires-now()))::float AS ttl
      FROM sessions JOIN accounts a USING(owner) WHERE token=$1 AND expires>now()`,
      [session],
    )
    return result.rows[0]
  }
  function hello(ws: WebSocket, req: IncomingMessage, p: Record<string, unknown>) {
    return ordered(async () => {
      const reject = (auth: 'claimed' | 'changed', error: string) => {
        ws.send(JSON.stringify({ auth, error }))
        ws.close(4001, 'Session changed')
        return undefined
      }
      const session = credential(req)
      if (session && (!origin(req) || req.headers.origin !== origin(req)))
        return reject('changed', 'Invalid account connection.')
      const signed = await active(session)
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
      const expiry = signed && setTimeout(() => ws.close(4001, 'Session expired'), signed.ttl * 1000).unref()
      ws.once('close', () => {
        clearTimeout(expiry)
        sockets.delete(ws)
      })
      return player
    })
  }
  const attempts = new Map<string, { until: number; count: number }>()
  function limit(key: string, max: number) {
    const now = Date.now()
    for (const [k, item] of attempts) {
      if (item.until > now) break
      attempts.delete(k)
    }
    const item = attempts.get(key) ?? { until: now + 10 * 60 * 1000, count: 0 }
    if (attempts.size >= 10000 || item.count++ >= max)
      throw new Invalid(429, 'Too many attempts. Try again in ten minutes.')
    attempts.set(key, item)
  }
  async function handle(req: IncomingMessage, res: ServerResponse) {
    const url = req.url!.split('?')[0]
    const session = credential(req)
    const host = origin(req)
    if (url === '/api/account' && req.method === 'GET') {
      if (!host) return { user: null }
      const signed = await ordered(() => active(session))
      return signed ? present(signed) : { user: null }
    }
    if (
      req.method !== 'POST' ||
      !['register', 'login', 'password', 'logout', 'profile', 'code', 'recover'].some(
        (op) => url === '/api/' + op,
      )
    )
      throw new Invalid(404, 'Unknown operation.')
    if (!host || req.headers.origin !== host)
      throw new Invalid(403, 'Accounts require a local connection or the configured HTTPS origin.')
    const p = await body(req)
    async function requireAccount() {
      const signed = await active(session)
      if (!signed || signed.username !== p.user)
        throw new Invalid(401, 'Your session changed. Sign in again.')
      return signed
    }
    if (url === '/api/profile')
      return ordered(async () => {
        const signed = await requireAccount()
        if (p.version !== signed.version) {
          res.statusCode = 409
          return { error: 'Your save changed on another device.', ...present(signed) }
        }
        const data = profile(p.data)
        if (data === signed.profile) return { version: signed.version }
        const version = signed.version + 1
        await db.query('UPDATE accounts SET profile=$2,version=$3 WHERE owner=$1', [
          signed.owner,
          data,
          version,
        ])
        for (const [ws, player] of sockets)
          if (ws.readyState === WebSocket.OPEN && player.user === signed.username)
            ws.send(JSON.stringify({ profileVersion: version }))
        return { version }
      })
    if (url === '/api/logout')
      return ordered(async () => {
        await requireAccount()
        await db.query('DELETE FROM sessions WHERE token=$1', [session])
        revoke((player) => player.session === session)
        setSession(res, '')
        return { user: null }
      })
    const register = url === '/api/register'
    const reset = url === '/api/recover'
    const change = url === '/api/password'
    const renew = url === '/api/code'
    const name = username(change || renew ? p.user : p.username)
    const address = req.socket.remoteAddress
    limit('ip:' + address, 120)
    limit('name:' + name + ':' + address, 15)
    const lookup = async () => {
      if (change || renew) return requireAccount()
      if (await active(session)) throw new Invalid(409, 'Sign out before switching accounts.')
      return (await db.query<Account>('SELECT * FROM accounts WHERE username=$1', [name])).rows[0]
    }
    const old = await ordered(lookup)
    const denied = new Invalid(
      401,
      reset ? 'Username or recovery key is incorrect.' : 'Username or password is incorrect.',
    )
    if (register) {
      if (!tokenOK(p.token)) throw new Invalid(400, 'Missing guest seat.')
      if (old) throw new Invalid(409, 'That username is taken.')
    } else if (reset) {
      if (!old || typeof p.code !== 'string' || !equal(digest(p.code.trim()), old.recovery)) throw denied
    } else {
      const hash = await derive(p.password, old?.password.split('.')[1])
      if (!old || !equal(hash, old.password)) throw denied
    }
    const password =
      register || reset || change ? await derive(register ? p.password : p.newPassword) : undefined
    const code = register || reset || renew ? secret() : undefined
    return ordered(async () => {
      // A second request may have changed the password or consumed the
      // recovery key while the password hash was being computed.
      let account = await lookup()
      if (!register && (!account || account.password !== old.password || account.recovery !== old.recovery))
        throw denied
      if (renew) {
        await db.query('UPDATE accounts SET recovery=$1 WHERE owner=$2', [digest(code!), account.owner])
        return { ...present(account), code }
      }
      const token = secret()
      await db.query('BEGIN')
      try {
        if (register) {
          const created = await db.query<Account>(
            `
            INSERT INTO accounts(owner,username,password,recovery,profile) VALUES($1,$2,$3,$4,$5)
            ON CONFLICT DO NOTHING RETURNING *`,
            [digest(p.token), name, password, digest(code!), profile(p.data)],
          )
          if (!created.rowCount) throw new Invalid(409, 'Username or guest seat already claimed.')
          account = created.rows[0]
        }
        if (change || reset) {
          await db.query('UPDATE accounts SET password=$1,recovery=$2 WHERE owner=$3', [
            password,
            code ? digest(code) : account.recovery,
            account.owner,
          ])
          await db.query('DELETE FROM sessions WHERE owner=$1', [account.owner])
        }
        await db.query('DELETE FROM sessions WHERE expires<=now()')
        await db.query("INSERT INTO sessions VALUES($1,$2,now()+$3*interval '1 second')", [
          digest(token),
          account.owner,
          sessionSecs,
        ])
        await db.query('COMMIT')
      } catch (error) {
        await db.query('ROLLBACK')
        throw error
      }
      if (register || change || reset) revoke((player) => player.owner === account.owner)
      setSession(res, token)
      return { ...present(account), code }
    })
  }
  async function http(req: IncomingMessage, res: ServerResponse) {
    res.setHeader('Content-Type', 'application/json')
    res.setHeader('Cache-Control', 'no-store')
    res.setHeader('X-Content-Type-Options', 'nosniff')
    res.setHeader('X-Frame-Options', 'DENY')
    try {
      res.end(JSON.stringify(await handle(req, res)))
    } catch (error) {
      if (error instanceof Invalid) {
        res.statusCode = error.status
        res.end(JSON.stringify({ error: error.message }))
      } else {
        console.error('Account request failed:', (error as { code?: string })?.code ?? 'internal error')
        res.statusCode = 500
        res.end(JSON.stringify({ error: 'Unable to update the account. Please retry.' }))
      }
    }
  }
  return { http, hello, user: (ws: WebSocket) => sockets.get(ws)?.user }
}
