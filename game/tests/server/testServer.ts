import { decodeLiveFrame } from '../../ui/liveMessages.ts'
import type { TestContext } from 'node:test'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { randomUUID } from 'node:crypto'
import { WebSocket, type RawData } from 'ws'
import pg from 'pg'
import { digest, secret } from '../../server/accounts/credentials.ts'
import { createEmailProof } from '../../server/accounts/email.ts'
import { english } from '../../engine/messages.ts'
import type { HistoryPoint, LobbyChatLine, RoomInfo, Snapshot, SpectatorRoom } from '../../protocol.ts'

// The test mailbox issues the same single-use database proof as a delivery
// accepted by the transactional mail service. No external messages are sent.
export async function verifiedSignup(db: pg.Client, username: string, email = username.toLowerCase() + '@example.org') {
  return { username, email, emailToken: await createEmailProof(db, {
    email, purpose: 'verify', owner: null, google_subject: null,
  }) }
}

export async function testDB(t: TestContext) {
  const url = new URL(process.env.TEST_DATABASE_URL || process.env.DATABASE_URL!)
  const schema = 'nr_test_' + randomUUID().replaceAll('-', '')
  url.searchParams.set('options', '-csearch_path=' + schema)
  const db = new pg.Client({ connectionString: url.href })
  await db.connect()
  await db.query('CREATE SCHEMA ' + schema)
  const beforeDrop: (() => Promise<void>)[] = []
  t.after(async () => {
    try {
      await Promise.all(beforeDrop.map(stop => stop()))
      await db.query('DROP SCHEMA ' + schema + ' CASCADE')
    } finally {
      await db.end()
    }
  })
  return { db, url: url.href, beforeDrop }
}

export function peerSeat(key: string) {
  return { owner: digest('test-peer:' + key), name: key.length < 3 ? 'Player_' + key : key, account: true, ready: true }
}

export async function localServer(t: TestContext, env: Record<string, string> = {}, database?: Awaited<ReturnType<typeof testDB>>, preload?: string) {
  const { db, url, beforeDrop } = database ?? await testDB(t)
  beforeDrop.push(async () => {
    if (server?.proc.exitCode === null && !server.proc.killed) await stop()
  })
  const boot = async () => {
    const native = process.env.TRACE7_SERVER
    const proc = spawn(native || 'bun', native ? [] : ['--no-env-file', '--no-install', ...(preload ? ['--preload', preload] : []), 'server.ts'], {
      env: {
        ...process.env,
        TRACE7_TEST_PRELOAD: native ? preload : undefined,
        PORT: '0',
        AI_DELAY: '20',
        DATABASE_URL: url,
        DB: '',
        PUBLIC_ORIGIN: '',
        PUBLIC_ORIGIN_ALIASES: '',
        PUBLIC_REGISTRATION: '',
        BUG_REPORT_EMAIL: '',
        HOST: '127.0.0.1',
        ...env,
      },
      stdio: ['ignore', 'pipe', 'inherit'],
    })
    const [line] = await Promise.race([
      once(proc.stdout, 'data'),
      once(proc, 'exit').then(() => {
        throw Error('Test server failed to boot')
      }),
    ])
    return {
      proc,
      url: String(line)
        .match(/http:\/\/\S+/)![0]
        .replace('http', 'ws'),
    }
  }
  var server = await boot()
  async function stop() {
    const p = once(server.proc, 'exit')
    server.proc.kill()
    await p
  }
  const origin = () => server.url.replace(/^ws/, 'http')
  async function connect(token: string, user: string | undefined, cookie: string, address = '192.0.2.1') {
    const ws = new WebSocket(server.url, {
      origin: env.PUBLIC_ORIGIN || origin(),
      headers: {
        ...(env.PUBLIC_ORIGIN && {
          host: new URL(env.PUBLIC_ORIGIN).host,
          'x-forwarded-proto': 'https',
          'x-real-ip': address,
        }),
        ...(cookie && { cookie }),
      },
    })
    await once(ws, 'open')
    let lobby: any
    const replies = new Map<string, (msg: any) => void>()
    ws.once('close', code => {
      for (const reply of replies.values()) reply({ error: `Test socket closed (${code}) before reply` })
    })
    ws.on('message', (s) => {
      const msg = decodeLiveFrame(JSON.parse(String(s)))
      if (msg.lobby) lobby = msg.lobby
      if (msg.games) lobby = { ...lobby, games: msg.games }
      if (msg.rooms) lobby = { ...lobby, rooms: msg.rooms }
      if (msg.lobbyChat) lobby = { ...lobby, chat: msg.lobbyChat }
      if (msg.id) replies.get(msg.id)?.(msg)
    })
    ws.send(JSON.stringify({ op: 'hello', protocol: 1, user, token: user ? undefined : token.repeat(64) }))
    return {
      token,
      cookie,
      ws,
      lobby: () => lobby,
      send: (op: string, data: any = {}, id: string = randomUUID()) =>
        new Promise<any>((ok, fail) => {
          if (ws.readyState !== WebSocket.OPEN) return fail(Error(`Test socket closed before ${op}`))
          replies.set(id, (msg) => {
            replies.delete(id)
            if (msg.error) fail(Error(msg.error))
            else ok(msg.value)
          })
          ws.send(JSON.stringify({ op, ...data, id }))
        }),
    }
  }
  return {
    // Gameplay tests provision signed peers directly in their disposable
    // schema. Reconnecting with the same test key retains the same seats.
    peer: async (key: string) => {
      const { owner, name: user } = peerSeat(key)
      const token = secret()
      await db.query(`INSERT INTO accounts (owner, username, recovery, profile)
        VALUES ($1,$2,$3,'{}') ON CONFLICT (owner) DO NOTHING`, [owner, user, digest(secret())])
      const hash = digest((env.PUBLIC_ORIGIN ? env.PUBLIC_ORIGIN + '\0' : '') + token)
      await db.query("INSERT INTO sessions VALUES ($1,$2,now() + interval '1 hour')", [hash, owner])
      return connect(key, user, (env.PUBLIC_ORIGIN ? '__Host-netrunner=' : 'netrunner=') + token)
    },
    browserGuest: (cookie: string, token = '', address?: string) => connect(token, undefined, cookie, address),
    signed: (user: string, cookie: string) => connect('', user, cookie),
    db,
    url: origin,
    stop,
    restart: async () => {
      await stop()
      server = await boot()
    },
  }
}

export type Peer = Awaited<ReturnType<Awaited<ReturnType<typeof localServer>>['peer']>>

// Configure the same account-owned preference as the profile panel. Use
// after provisioning signed test peers and before finishing the match.
export async function optOutOfReplaySharing(db: pg.Client, ...players: Peer[]) {
  await db.query(`UPDATE accounts SET auto_share_replay=false
    WHERE owner=ANY($1::text[])`, [players.map(p => peerSeat(p.token).owner)])
}

type Push = {
  profileVersion?: number
  lobbyChat?: LobbyChatLine[]
  rooms?: RoomInfo[]
  roomPreview?: { id: string; value?: RoomInfo }
  spectatorRoom?: SpectatorRoom
  snapshot?: Snapshot
  viewingClosed?: string
}

// Wait for unsolicited delivery to the other pod, without issuing a watch
// that could fetch the state directly from PostgreSQL and mask a lost notice.
export function nextPush<T>(ws: WebSocket, select: (event: Push) => T | undefined) {
  return new Promise<T>(resolve => {
    function receive(data: RawData) {
      const value = select(decodeLiveFrame(JSON.parse(data.toString())))
      if (value === undefined) return
      ws.off('message', receive)
      resolve(value)
    }
    ws.on('message', receive)
  })
}

export function nextRevision(ws: WebSocket, match: string, revision: number) {
  return nextPush(ws, ({ snapshot }) =>
    snapshot?.brief.id === match && snapshot.brief.revision === revision ? snapshot : undefined)
}

export function viewingClosed(peer: Peer, match: string) {
  return nextPush(peer.ws, e => e.viewingClosed === match ? true : undefined)
}

export function session(match: string) {
  const watch = (p: Peer): Promise<Snapshot> => p.send('watch', { match })
  // Exercise the localized wire data even when the reference server also sends English.
  const history = async (p: Peer) => {
    const points: HistoryPoint[] = (await p.send('history', { match })).history
    return points.map(point => ({
      ...point, label: english(point.labelMessage),
      ...(point.eventMessage && { event: english(point.eventMessage.message) }),
    }))
  }
  const stamp = (s: Snapshot) => ({ match, revision: s.brief.revision, branch: s.brief.branch })
  const move = async (p: Peer, kind: string) => {
    const state = await watch(p)
    const key = state.view.actions.find((a) => a.kind === kind)?.key || kind
    return p.send('move', { ...stamp(state), key })
  }
  return { watch, history, stamp, move }
}
