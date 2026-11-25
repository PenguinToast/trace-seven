import assert from 'node:assert/strict'
import { spawn, type ChildProcess } from 'node:child_process'
import { once } from 'node:events'
import { mkdtemp, readdir, readlink, rm, stat } from 'node:fs/promises'
import { request } from 'node:http'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'
import { setTimeout as delay } from 'node:timers/promises'
import { WebSocket } from 'ws'
import { initializeDatabase } from '../../server/initialize.ts'
import { testDB } from './testServer.ts'

const origin = 'https://table.example.org'
const headers = { host: 'table.example.org', origin, 'x-forwarded-proto': 'https', 'x-real-ip': '192.0.2.1' }

async function call(target: number | string, path: string, body?: object, cookie = '') {
  const req = request({
    ...(typeof target === 'number' ? { host: '127.0.0.1', port: target } : { socketPath: target }),
    path, method: body ? 'POST' : 'GET', headers: { ...headers, cookie, 'content-type': 'application/json' },
  })
  const response = once(req, 'response')
  req.end(body && JSON.stringify(body))
  const [res] = await response
  let text = ''
  for await (const part of res) text += part
  return { status: res.statusCode, text, cookie: res.headers['set-cookie']?.[0].split(';')[0] }
}

async function until(check: () => Promise<boolean>, message: string) {
  const end = Date.now() + 6000
  while (!await check()) {
    assert.ok(Date.now() < end, message)
    await delay(25)
  }
}

test('two pods relay to one writer across a graceful handoff and a writer crash', {
  timeout: 60000,
  skip: process.platform === 'win32' && 'Requires POSIX sockets and signals',
}, async t => {
  const directory = await mkdtemp(join(tmpdir(), 'nr-roll-'))
  const socket = join(directory, 'writer.sock')
  const processes = new Set<ChildProcess>()
  async function stop(proc: ChildProcess, signal: NodeJS.Signals = 'SIGTERM') {
    const exit = once(proc, 'exit')
    proc.kill(signal)
    return exit
  }
  t.after(async () => {
    await Promise.all([...processes].map(p => stop(p)))
    await rm(directory, { recursive: true, force: true })
  })
  const { url, db } = await testDB(t)
  await initializeDatabase(db, (await db.query('SELECT current_user AS role')).rows[0].role)
  async function boot() {
    const proc = spawn(process.execPath, ['--experimental-strip-types', 'server.ts'], {
      env: { ...process.env, HOST: '127.0.0.1', PORT: '0', GAME_WRITER_SOCKET: socket,
        DATABASE_URL: url, DB: '', PUBLIC_ORIGIN: origin, PUBLIC_REGISTRATION: '1' },
      stdio: ['ignore', 'pipe', 'inherit'],
    })
    processes.add(proc)
    proc.once('exit', () => processes.delete(proc))
    const [line] = await Promise.race([once(proc.stdout, 'data'), once(proc, 'exit').then(() => { throw Error('Pod failed preflight') })])
    const port = Number(String(line).match(/Netrunner relay • http:\/\/127\.0\.0\.1:(\d+)/)?.[1])
    assert.ok(port)
    assert.equal((await call(port, '/healthz')).text, 'ok')
    return { proc, port }
  }
  const old = await boot()
  const before = await readlink(socket)
  const candidate = await boot()
  const privateName = (await readdir(directory)).find(n => n !== before && /^writer-.+\.sock$/.test(n))!
  assert.equal((await call(join(directory, privateName), '/api/register', { username: 'denied', password: 'station nineteen' })).status, 503)
  assert.equal((await db.query('SELECT count(*)::int AS n FROM accounts')).rows[0].n, 0)
  const account = await call(candidate.port, '/api/register', { username: 'pilot', password: 'station nineteen' })
  assert.equal(account.status, 200)
  const cookie = account.cookie!
  assert.equal(JSON.parse((await call(old.port, '/api/account', undefined, cookie)).text).user, 'pilot')
  const player = new WebSocket('ws://127.0.0.1:' + candidate.port, { origin, headers: { ...headers, cookie } })
  await once(player, 'open')
  const hello = once(player, 'message')
  player.send(JSON.stringify({ op: 'hello', protocol: 1, user: 'pilot' }))
  assert.ok(JSON.parse(String((await hello)[0])).hello)
  assert.equal(await readlink(socket), before)
  const closed = once(player, 'close')
  let handoff: Promise<any[]>
  let oldRead: ReturnType<typeof call>
  let createDuringHandoff: ReturnType<typeof call>
  await db.query('BEGIN')
  try {
    // Hold an accepted account read to make the brief handoff observable.
    await db.query('LOCK TABLE accounts IN ACCESS EXCLUSIVE MODE')
    oldRead = call(old.port, '/api/account', undefined, cookie)
    await until(async () => !!(await db.query("SELECT 1 FROM pg_locks WHERE relation='accounts'::regclass AND NOT granted")).rowCount,
      'Incumbent did not accept the account read')
    handoff = stop(old.proc)
    await until(async () => !(await stat(socket).catch(() => undefined)), 'Incumbent still accepting connections')
    createDuringHandoff = call(candidate.port, '/api/register', { username: 'copilot', password: 'station twenty' })
    await delay(100)
    assert.equal(await readlink(socket), before)
  } finally {
    await db.query('ROLLBACK')
  }
  assert.equal(JSON.parse((await oldRead).text).user, 'pilot')
  assert.equal((await closed)[0], 1012)
  assert.deepEqual(await handoff, [0, null])
  assert.equal((await createDuringHandoff).status, 200)
  assert.equal((await db.query('SELECT count(*)::int AS n FROM accounts')).rows[0].n, 2)
  assert.notEqual(await readlink(socket), before)
  assert.equal(JSON.parse((await call(candidate.port, '/api/account', undefined, cookie)).text).user, 'pilot')

  const discarded = await boot()
  const incumbent = await readlink(socket)
  assert.deepEqual(await stop(discarded.proc), [0, null])
  assert.equal(await readlink(socket), incumbent)
  const successor = await boot()
  await stop(candidate.proc, 'SIGKILL')
  await until(async () => await readlink(socket) !== incumbent, 'Replacement did not recover the crashed writer')
  assert.ok(!(await readdir(directory)).includes(incumbent))
  assert.equal(JSON.parse((await call(successor.port, '/api/account', undefined, cookie)).text).user, 'pilot')
})
