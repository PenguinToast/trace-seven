import type { TestContext } from 'node:test'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { randomUUID } from 'node:crypto'
import { WebSocket, type RawData } from 'ws'
import pg from 'pg'
import { createEmailProof } from '../../server/accounts/email.ts'
import type { Snapshot, HistoryPoint } from '../../protocol.ts'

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

export async function localServer(t: TestContext, env: Record<string, string> = {}, database?: Awaited<ReturnType<typeof testDB>>, preload?: string) {
  const { db, url, beforeDrop } = database ?? await testDB(t)
  beforeDrop.push(async () => {
    if (server?.proc.exitCode === null && !server.proc.killed) await stop()
  })
  const boot = async () => {
    const proc = spawn('bun', ['--no-env-file', '--no-install', ...(preload ? ['--preload', preload] : []), 'server.ts'], {
      env: {
        ...process.env,
        PORT: '0',
        AI_DELAY: '20',
        DATABASE_URL: url,
        DB: '',
        PUBLIC_ORIGIN: '',
        PUBLIC_REGISTRATION: '',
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
  async function connect(token: string, user?: string, cookie?: string) {
    const ws = new WebSocket(server.url, {
      origin: env.PUBLIC_ORIGIN || origin(),
      headers: {
        ...(env.PUBLIC_ORIGIN && {
          host: new URL(env.PUBLIC_ORIGIN).host,
          'x-forwarded-proto': 'https',
          'x-real-ip': '192.0.2.1',
        }),
        ...(cookie && { cookie }),
      },
    })
    await once(ws, 'open')
    let lobby: any
    const replies = new Map<string, (msg: any) => void>()
    ws.on('message', (s) => {
      const msg = JSON.parse(String(s))
      if (msg.lobby) lobby = msg.lobby
      if (msg.games) lobby = { ...lobby, games: msg.games }
      if (msg.rooms) lobby = { ...lobby, rooms: msg.rooms }
      if (msg.id) replies.get(msg.id)?.(msg)
    })
    ws.send(JSON.stringify({ op: 'hello', protocol: 1, user, token: token.repeat(64) }))
    return {
      token,
      ws,
      lobby: () => lobby,
      send: (op: string, data: any = {}, id: string = randomUUID()) =>
        new Promise<any>((ok, fail) => {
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
    peer: (token: string) => connect(token),
    browserGuest: (cookie: string, token = '') => connect(token, undefined, cookie),
    signed: (user: string, cookie: string) => connect('', user, cookie),
    db,
    url: origin,
    restart: async () => {
      await stop()
      server = await boot()
    },
  }
}

export type Peer = Awaited<ReturnType<Awaited<ReturnType<typeof localServer>>['peer']>>
// Wait for unsolicited delivery to the other pod, without issuing a watch
// that could fetch the state directly from PostgreSQL and mask a lost notice.
export function nextRevision(ws: WebSocket, match: string, revision: number) {
  return new Promise<Snapshot>(resolve => {
    function receive(data: RawData) {
      const snapshot: Snapshot | undefined = JSON.parse(data.toString()).snapshot
      if (snapshot?.brief.id !== match || snapshot.brief.revision !== revision) return
      ws.off('message', receive)
      resolve(snapshot)
    }
    ws.on('message', receive)
  })
}

export function session(match: string) {
  const watch = (p: Peer): Promise<Snapshot> => p.send('watch', { match })
  const history = async (p: Peer): Promise<HistoryPoint[]> => (await p.send('history', { match })).history
  const stamp = (s: Snapshot) => ({ match, revision: s.brief.revision, branch: s.brief.branch })
  const move = async (p: Peer, kind: string) => {
    const state = await watch(p)
    const key = state.view.actions.find((a) => a.kind === kind)?.key || kind
    return p.send('move', { ...stamp(state), key })
  }
  return { watch, history, stamp, move }
}
