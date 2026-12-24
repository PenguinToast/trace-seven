// From game/: node rust/checkHosted.mjs [--debug] [--init-only]
// Build trace7-init and trace7-server in the same profile. Unlike nativeTest,
// do not use ./postgres. A throwaway cluster lets us test real login roles,
// including inherited privileges, without attaching to any existing database.
import assert from 'node:assert/strict'
import { version28 } from '../deploy/upgrade-fixture.mjs'
import { spawn, spawnSync } from 'node:child_process'
import { createHash, randomBytes, randomUUID } from 'node:crypto'
import { once } from 'node:events'
import { accessSync, appendFileSync, constants, existsSync, mkdtempSync, readFileSync, realpathSync, rmSync } from 'node:fs'
import http from 'node:http'
import { createRequire } from 'node:module'
import { join, resolve } from 'node:path'
import { brotliDecompressSync, inflateSync } from 'node:zlib'

const game = process.cwd()
const flags = new Set(process.argv.slice(2))
if ([...flags].some(f => f !== '--debug' && f !== '--init-only') || !existsSync('rust/database/src/native.rs'))
  throw Error('Run node rust/checkHosted.mjs [--debug] [--init-only] from game/')
if (['DATABASE_URL', 'PGHOST', 'PGHOSTADDR', 'PGSERVICE', 'PGDATA'].some(key => process.env[key]))
  throw Error('Unset DATABASE_URL and PostgreSQL connection settings. This drill only runs its own private cluster.')
if (process.getuid?.() === 0) throw Error('Run as an unprivileged OS user')

const require = createRequire(resolve('package.json'))
const WebSocket = require('ws')
const { Client } = require('pg')
const bin = resolve('rust/target', flags.has('--debug') ? 'debug' : 'release')
const init = join(bin, 'trace7-init')
const server = join(bin, 'trace7-server')
accessSync(init, constants.X_OK)
if (!flags.has('--init-only')) accessSync(server, constants.X_OK)

const path = process.env.PATH
const postgres = invoke('pg_config', ['--bindir'], { env: { PATH: path } })
assert.ok(postgres.startsWith('/'), 'Expected pg_config --bindir to return a local binary directory')
const root = realpathSync(mkdtempSync('/tmp/trace7-hosted-'))
const data = join(root, 'data')
// No inherited database, mail, OAuth, push, service, proxy or TLS settings.
const env = { PATH: '/usr/bin:/bin', HOME: root, LC_ALL: 'C' }
const owner = 'hosted_owner'
const runtime = 'hosted_runtime'
const host = 'game.test'
const alias = 'mirror.test'
const port = '55432' // Unix socket name inside a unique, private directory
const dsn = (role, database = 'drill') => 'postgresql://' + role + '@localhost:' + port + '/' + database + '?host=' + encodeURIComponent(root)
const serve = {
  ...env, DATABASE_URL: dsn(runtime),
  HOST: '127.0.0.1', PORT: '0', PUBLIC_ORIGIN: 'https://' + host, PUBLIC_ORIGIN_ALIASES: 'https://' + alias,
  GAME_MULTI_ACTIVE: '1', GAME_RELEASE_NUMBER: '1', GAME_COMMIT_SHA: 'a'.repeat(40),
}

function invoke(binary, args, options, rejected) {
  const result = spawnSync(binary, args, { encoding: 'utf8', timeout: 30_000, ...options })
  if (result.error) throw result.error
  if (rejected) {
    assert.ok(result.status > 0, 'Expected startup to fail closed')
    assert.match(result.stderr, rejected)
  } else if (result.status !== 0) {
    throw Error(binary + ' failed: ' + result.stderr.trim())
  }
  return result.stdout.trim()
}

function pg(binary, args, input) {
  return invoke(join(postgres, binary), args, { cwd: root, env, input })
}

function sql(query, role = owner, db = 'drill') {
  return pg('psql', ['-XqAtw', '-v', 'ON_ERROR_STOP=1', '-h', root, '-p', port, '-U', role, '-d', db], query)
}

function initialize(login = runtime, rejected, database = 'drill') {
  invoke(init, [], { cwd: game, env: { ...env, DATABASE_URL: dsn(owner, database), GAME_RUNTIME_ROLE: login } }, rejected)
}

// Keep a genuine frozen opening under a synthetic guest seat. A refused
// upgrade must preserve the exact bytes, including the private starting hand.
async function priorGuest(db) {
  const fixtures = JSON.parse(brotliDecompressSync(readFileSync(new URL('../tests/recovery/positions.br', import.meta.url))))
  const { frames, match } = fixtures.find(sample => sample.line === 'smc' && sample.frames)
  const frame = Buffer.from(frames[0], 'base64')
  assert.equal(frame.subarray(0, 3).toString('hex'), '543703')
  const opening = JSON.parse(inflateSync(frame.subarray(3)))
  assert.equal(opening.playback.kind, 'opening')
  assert.ok(opening.delta[0].facts.board.corp.hand.length > 0)
  const owner = randomBytes(32).toString('hex')
  const at = Date.now()
  const data = {
    id: 'guest', at, title: 'Skirmish', head: 0, revision: 0, branch: 0, seed: match.seed,
    version: opening.build, guestExpiresAt: at + 86400000, openExpiresAt: at + 86400000,
    seats: { corp: { owner, name: 'Guest', account: false }, runner: { owner: 'AI', name: 'Operator' } },
  }
  await db.query("INSERT INTO matches(id,c,r,data) VALUES ('guest',$1,'AI',$2)", [owner, JSON.stringify(data)])
  await db.query("INSERT INTO steps(id,rev,parent,frame) VALUES ('guest',0,-1,$1)", [frame])
}

// Exercise the last managed Rust schema with original storage. No prior
// installation is modified in place.
async function writerTransition(database, populated) {
  sql('CREATE DATABASE ' + database + ' OWNER hosted_owner', 'bootstrap', 'postgres')
  sql('ALTER SCHEMA public OWNER TO hosted_owner; REVOKE CREATE ON SCHEMA public FROM PUBLIC', 'bootstrap', database)
  const inspect = query => sql(query, owner, database)
  inspect(version28(runtime))
  const prior = new Client({ user: runtime, database, host: root, port: Number(port), ssl: false })
  await prior.connect()
  try {
    assert.equal(sql(`
      SELECT count(*)=28 AND max(version)=28 AND max(minimum_runtime)=27
        AND has_table_privilege('native_archives','INSERT')
        AND has_table_privilege('choice_signing','SELECT')
        AND NOT has_table_privilege('choice_signing','UPDATE')
        AND has_function_privilege('puzzle_contribution(matches)','EXECUTE')
        AND EXISTS (SELECT FROM native_bootstrap WHERE task='rooms')
        AND EXISTS (SELECT FROM puzzle_catalog)
      FROM netrunner_migrations`, runtime, database), 't')
    if (populated) {
      await prior.query("INSERT INTO rooms(id,data) VALUES ('unverified','{}')")
      await priorGuest(prior)
    }
    const fingerprint = () => inspect(`
      SELECT max(version), (SELECT xmin FROM choice_signing WHERE id AND octet_length(secret)=32),
             (SELECT count(*) FROM rooms), (SELECT count(*) FROM matches), (SELECT count(*) FROM steps),
             (SELECT sha256(frame) FROM steps WHERE id='guest' AND rev=0)
      FROM netrunner_migrations`)
    const before = fingerprint()
    const keyVersion = before.split('|')[1]
    assert.ok(keyVersion)
    const lease = "SELECT pg_advisory_lock_shared(hashtext('netrunner'),hashtext(current_schema()))"
    await prior.query(lease)
    initialize(runtime, /Stop the active Netrunner writer/, database)
    assert.equal(fingerprint(), before)
    if (!flags.has('--init-only')) rejected(dsn(runtime, database), /Run trace7-init/)
    await prior.query('SELECT pg_advisory_unlock_all()')
    if (populated) {
      initialize(runtime, /Verify the archive conversion and recovery drill/, database)
      assert.equal(fingerprint(), before)
      return
    }
    initialize(runtime, undefined, database)
    assert.equal(inspect('SELECT minimum_runtime FROM netrunner_migrations WHERE version=29'), '29')
    assert.equal(inspect('SELECT xmin FROM choice_signing WHERE id AND octet_length(secret)=32'), keyVersion)
    assert.equal(sql(`SELECT to_regclass('matches') IS NULL AND to_regclass('rooms') IS NULL
      AND to_regclass('steps') IS NULL AND to_regclass('decisions') IS NULL
      AND to_regclass('puzzle_snapshots') IS NULL
      AND has_table_privilege('native_archives','SELECT')
      AND NOT has_table_privilege('native_archives','INSERT,DELETE,TRUNCATE')
      AND has_column_privilege('native_archives','replay_links','UPDATE')
      AND NOT has_column_privilege('native_archives','payload','UPDATE')`, runtime, database), 't')
    // Both production entrypoints must refuse a rollback past the writer floor.
    inspect("INSERT INTO netrunner_migrations VALUES (30,30,'future')")
    initialize(runtime, /requires a newer game release/, database)
    if (!flags.has('--init-only')) rejected(dsn(runtime, database), /requires a newer game release/)
    assert.equal(inspect('SELECT max(version) FROM netrunner_migrations'), '30')
  } finally {
    await prior.end()
  }
}

async function prepare() {
  pg('initdb', ['-D', data, '--locale=C', '--encoding=UTF8', '--username=bootstrap',
    '--auth-local=trust', '--auth-host=scram-sha-256'])
  // Trust is private to this user. There is no TCP listener and the socket
  // cannot share a path with the checkout or an existing database.
  assert.match(root, /^\/(?:private\/)?tmp\/trace7-hosted-[A-Za-z0-9]+$/)
  appendFileSync(join(data, 'postgresql.conf'), [
    '', "listen_addresses = ''", "unix_socket_directories = '" + root + "'",
    'unix_socket_permissions = 0700', 'port = ' + port, '',
  ].join('\n'))
  pg('pg_ctl', ['-D', data, '-l', join(root, 'log'), '-w', '-t', '15', 'start'])
  assert.equal(sql("SELECT current_setting('data_directory') WHERE inet_server_addr() IS NULL AND current_setting('listen_addresses')=''", 'bootstrap', 'postgres'), data)
  sql('CREATE ROLE hosted_owner LOGIN; CREATE ROLE hosted_runtime LOGIN; CREATE ROLE unsafe_member NOLOGIN; ' +
      'GRANT unsafe_member TO hosted_runtime; CREATE DATABASE drill OWNER hosted_owner;', 'bootstrap', 'postgres')
  sql('ALTER SCHEMA public OWNER TO hosted_owner; REVOKE CREATE ON SCHEMA public FROM PUBLIC; ' +
      'REVOKE CONNECT ON DATABASE drill FROM PUBLIC; CREATE SCHEMA empty AUTHORIZATION hosted_owner;', 'bootstrap')
  sql('GRANT USAGE ON SCHEMA empty TO hosted_runtime; GRANT CREATE ON SCHEMA public TO unsafe_member')
  initialize(runtime, /dedicated runtime login/)
  assert.equal(sql("SELECT to_regclass('netrunner_migrations') IS NULL"), 't')
  sql('REVOKE CREATE ON SCHEMA public FROM unsafe_member')
  initialize(owner, /dedicated runtime login/)
  initialize()
  const fingerprint = () => sql("SELECT count(*), max(version), md5(string_agg(checksum, ',' ORDER BY version))," +
    " (SELECT xmin FROM choice_signing WHERE id AND octet_length(secret)=32) FROM netrunner_migrations")
  const first = fingerprint()
  assert.match(first, /^29\|29\|[0-9a-f]{32}\|[0-9]+$/)
  initialize()
  assert.equal(fingerprint(), first, 'A second init changed the ledger or signing row')
  await writerTransition('populated', true)
  await writerTransition('upgrade', false)
  console.log('A live writer and unverified originals blocked retirement. Empty storage upgraded and rejected rollback.')
  assert.equal(sql(`
    SELECT current_user='hosted_runtime'
      AND NOT has_database_privilege(current_database(),'CREATE')
      AND NOT has_schema_privilege('public','CREATE')
      AND NOT has_table_privilege('choice_signing','UPDATE')
      AND NOT has_table_privilege('netrunner_migrations','INSERT')
      AND has_table_privilege('native_bootstrap','SELECT')
      AND has_table_privilege('native_bootstrap','INSERT')
      AND NOT has_table_privilege('native_bootstrap','UPDATE,DELETE')
      AND has_table_privilege('native_archives','SELECT')
      AND NOT has_table_privilege('native_archives','INSERT')
      AND has_column_privilege('native_archives','claimed_name','UPDATE')
      AND has_column_privilege('native_archives','abandoned','UPDATE')
      AND has_column_privilege('native_archives','replay_links','UPDATE')
      AND has_column_privilege('archived_matches','replay_links','SELECT')
      AND NOT has_column_privilege('native_archives','metadata','UPDATE')
      AND NOT has_column_privilege('native_archives','payload','UPDATE')
      AND has_table_privilege('archived_matches','SELECT')
      AND NOT has_table_privilege('archived_matches','INSERT,UPDATE,DELETE')
      AND to_regclass('rooms') IS NULL AND to_regclass('matches') IS NULL
      AND to_regclass('steps') IS NULL AND to_regclass('decisions') IS NULL
      AND to_regclass('puzzle_snapshots') IS NULL
      AND NOT has_table_privilege('native_archives','DELETE,TRUNCATE')
      AND NOT has_table_privilege('native_steps','TRUNCATE')
      AND NOT has_column_privilege('bug_reports','description','SELECT')
      AND has_column_privilege('bug_reports','reporter','SELECT')
      AND has_table_privilege('native_matches','INSERT')
      AND has_table_privilege('native_steps','UPDATE')
  `, runtime), 't')
  sql('GRANT UPDATE ON choice_signing TO unsafe_member')
  initialize(runtime, /excessive runtime database privileges/)
  sql('REVOKE UPDATE ON choice_signing FROM unsafe_member')
  sql('GRANT DELETE ON native_bootstrap TO unsafe_member')
  initialize(runtime, /excessive runtime database privileges/)
  sql('REVOKE DELETE ON native_bootstrap FROM unsafe_member')
  sql('GRANT UPDATE(payload) ON native_archives TO unsafe_member')
  initialize(runtime, /excessive runtime database privileges/)
  sql('REVOKE UPDATE(payload) ON native_archives FROM unsafe_member')
  console.log('Managed bootstrap twice, stable key, role inheritance and minimum grants passed')
}

function rejected(url, reason) {
  invoke(server, [], { cwd: game, env: { ...serve, DATABASE_URL: url }, timeout: 12_000 }, reason)
}

function startupChecks() {
  rejected(dsn(owner), /dedicated runtime login/)
  rejected(dsn(runtime) + '&options=-csearch_path%3Dempty', /Initialize the managed game database/)
  assert.equal(sql("SELECT to_regclass('empty.native_matches') IS NULL"), 't')
  sql('REVOKE UPDATE ON native_steps FROM hosted_runtime')
  rejected(dsn(runtime), /runtime database grants are incomplete/)
  sql('GRANT UPDATE ON native_steps TO hosted_runtime')
  sql('REVOKE INSERT ON native_bootstrap FROM hosted_runtime')
  rejected(dsn(runtime), /runtime database grants are incomplete/)
  sql('GRANT INSERT ON native_bootstrap TO hosted_runtime')
  sql('REVOKE SELECT ON archived_matches FROM hosted_runtime')
  rejected(dsn(runtime), /runtime database grants are incomplete/)
  sql('GRANT SELECT ON archived_matches TO hosted_runtime')
  for (const column of ['claimed_name', 'abandoned', 'replay_links']) {
    sql(`REVOKE UPDATE(${column}) ON native_archives FROM hosted_runtime`)
    rejected(dsn(runtime), /runtime database grants are incomplete/)
    initialize()
    assert.equal(sql(`SELECT has_column_privilege('native_archives','${column}','UPDATE')`, runtime), 't')
  }
  const check = (env, rejected) => invoke(server, ['--check-archives'], { cwd: game, env }, rejected)
  check({ ...serve, GAME_MULTI_ACTIVE: '' }, /Expected --check-archives on a managed database/)
  // Even a room with a plausible header must have an authentic recording.
  sql(`INSERT INTO native_archives(kind,id,metadata,payload)
    VALUES ('room','damaged','{"data":"{}","c":null,"r":null,"puzzle":null}',
            decode('54375201' || repeat('00',35),'hex'))`)
  check(serve, /Archive verification failed/)
  assert.equal(sql("SELECT count(*) FROM native_archives WHERE kind='room' AND id='damaged'"), '1')
  sql("DELETE FROM native_archives WHERE kind='room' AND id='damaged'")
  console.log('Server rejected owner login, empty schema and incomplete grants')
}

const children = new Set()

async function within(task, label, ms = 15_000) {
  let timeout
  try {
    return await Promise.race([task, new Promise((_, reject) => {
      timeout = setTimeout(() => reject(Error('Timeout waiting for ' + label)), ms)
    })])
  } finally {
    clearTimeout(timeout)
  }
}

async function start(registration) {
  const proc = spawn(server, [], {
    cwd: game, env: { ...serve, PUBLIC_REGISTRATION: registration ? '1' : '0' }, stdio: ['ignore', 'pipe', 'pipe'],
  })
  children.add(proc)
  const exit = once(proc, 'exit')
  proc.once('exit', () => children.delete(proc))
  let error = ''
  proc.stderr.on('data', chunk => { error = (error + chunk).slice(-2048) })
  const [ready] = await within(Promise.race([
    once(proc.stdout, 'data'),
    exit.then(() => { throw Error('Server failed to start. ' + error) }),
  ]), 'server readiness')
  const local = String(ready).match(/http:\/\/127\.0\.0\.1:(\d+)/)
  assert.ok(local, 'Server must listen on loopback')
  return {
    port: Number(local[1]),
    async stop() {
      assert.ok(proc.kill('SIGTERM'), 'Replica died before shutdown')
      const [code] = await within(exit, 'clean replica shutdown')
      assert.equal(code, 0)
    },
  }
}

// Only the headers model the proxy. Never resolve or connect to those hostnames.
function forwarded(overrides) {
  const headers = { host, origin: 'https://' + host, 'x-forwarded-proto': 'https', 'x-real-ip': '192.0.2.7', ...overrides }
  for (const key in headers) if (headers[key] === null) delete headers[key]
  return headers
}

async function request(replica, path, { headers, payload, status = 200, duringUpload } = {}) {
  const encoded = payload && JSON.stringify(payload)
  const method = encoded ? 'POST' : 'GET'
  const req = http.request({
    host: '127.0.0.1', port: replica.port, path, method, agent: false,
    headers: forwarded({ ...headers, ...(duringUpload && { expect: '100-continue' }),
      ...(encoded && { 'content-type': 'application/json', 'content-length': Buffer.byteLength(encoded) }) }),
  })
  req.setTimeout(flags.has('--debug') ? 60_000 : 15_000, () => req.destroy(Error('Timeout on ' + path)))
  const receive = once(req, 'response')
  async function send() {
    if (!duringUpload) return req.end(encoded)
    // Hyper sends Continue when the handler polls the body. Flush all but
    // the final brace before signalling the process, so this POST is already
    // admitted but cannot yet be queued with the account dispatcher.
    await within(Promise.race([
      once(req, 'continue'),
      receive.then(([res]) => { throw Error('Expected 100 Continue, got ' + res.statusCode) }),
    ]), 'account upload admission')
    await new Promise((resolve, reject) =>
      req.write(encoded.slice(0, -1), error => error ? reject(error) : resolve()))
    await duringUpload()
    req.end(encoded.slice(-1))
  }
  const [[response]] = await Promise.all([receive, send()])
  const bytes = []
  for await (const chunk of response) bytes.push(chunk)
  assert.equal(response.statusCode, status, method + ' ' + path + ' returned ' + response.statusCode)
  const text = Buffer.concat(bytes).toString('utf8')
  return {
    body: status === 200 && path.startsWith('/api/') ? JSON.parse(text) : text,
    cookies: response.headers['set-cookie'] ?? [],
  }
}

function cookie(response, name, clearing = false) {
  const lines = response.cookies.filter(line => line.startsWith(name + '='))
  assert.equal(lines.length, 1, 'Expected one cookie for ' + name)
  const [pair, ...fields] = lines[0].split('; ')
  for (const field of ['Secure', 'HttpOnly', 'SameSite=Strict', 'Path=/'])
    assert.ok(fields.includes(field), name + ' missing cookie attribute ' + field)
  assert.ok(!fields.some(item => /^domain=/i.test(item)))
  assert.equal(fields.includes('Max-Age=0'), clearing)
  assert.ok(clearing ? pair === name + '=' : /^[A-Za-z0-9_-]{43}$/.test(pair.slice(name.length + 1)))
  return pair
}

async function upgrade(replica, headers) {
  const ws = new WebSocket('ws://127.0.0.1:' + replica.port + '/', {
    headers: forwarded(headers), handshakeTimeout: 10_000,
  })
  await once(ws, 'open')
  return ws
}

async function proxyChecks(replica) {
  assert.equal((await request(replica, '/healthz')).body, 'ok')
  assert.equal((await request(replica, '/healthz', { headers: { host: alias, origin: null } })).body, 'ok')
  for (const headers of [
    { host: 'invalid.test' }, { origin: 'https://' + alias }, { 'sec-fetch-site': 'cross-site' },
    { 'x-forwarded-proto': 'http' }, { 'x-real-ip': null }, { 'x-real-ip': '192.0.2.1,192.0.2.2' },
  ]) await request(replica, '/api/account', { headers, status: 403 })
  await request(replica, '/api/register', { headers: { origin: null }, payload: {}, status: 403 })
  for (const origin of [null, 'https://' + alias]) await assert.rejects(upgrade(replica, { origin }), /403/)
  console.log('Proxy admission and same-origin HTTP and WebSocket checks passed')
}

async function session(replica, cookie, identity = {}, denied = false) {
  const ws = await upgrade(replica, { cookie })
  const closed = once(ws, 'close')
  function expect(frame, accept, label) {
    const reply = new Promise((resolve, reject) => {
      function done() {
        ws.off('message', message)
        ws.off('close', close)
      }
      function close(code) {
        done()
        reject(Error('Unexpected close ' + code + ' during ' + label))
      }
      function message(data) {
        const response = JSON.parse(data)
        if (accept(response)) {
          done()
          resolve(response)
        }
      }
      ws.on('message', message)
      ws.on('close', close)
    })
    if (frame) ws.send(JSON.stringify(frame))
    return within(reply, label)
  }
  async function revoked() {
    const [code] = await within(closed, 'replicated session revocation', 8_000)
    assert.equal(code, 4001)
  }
  const hello = await expect({ op: 'hello', protocol: 1, ...identity }, m => m.auth || m.hello, 'hello')
  if (denied) {
    assert.ok(hello.auth && !hello.hello)
    return revoked()
  }
  assert.ok(hello.hello && hello.connectionId, 'No authenticated connection')
  return {
    ws, connectionId: hello.connectionId,
    async pauseForRestart() {
      await expect(null, m => m.restart === true, 'restart notice')
      ws.send(JSON.stringify({ restartAck: true }))
    },
    async restarted() {
      const [code] = await within(closed, 'service restart', 8_000)
      assert.equal(code, 1001)
    },
    revoked,
    async watchRunner(match) {
      // The Corp may still be choosing its opening hand on the first watch.
      // Subscribe before sending, then compare the stable human decision
      // across replicas, regardless of how fast registration completes.
      const id = randomUUID()
      const reply = await expect({ op: 'watch', match, id }, m =>
        m.id === id && (m.error || m.value?.view.decision === 'runner') ||
        m.snapshot?.brief.id === match && m.snapshot.view.decision === 'runner', 'Runner opening')
      assert.ok(!reply.error, 'watch was rejected')
      return reply.snapshot ?? reply.value
    },
    async command(op, fields, id = randomUUID()) {
      const reply = await expect({ op, id, ...fields }, m => m.id === id, op)
      assert.ok(!reply.error, op + ' was rejected')
      return reply.value
    },
  }
}

async function handoff(retiring, next, login, identity, match) {
  const headers = { cookie: login }
  const connect = replica => session(replica, login, { ...identity, handoff: true })
  const player = await connect(retiring)
  const marker = await connect(retiring)
  const { brief, view } = await player.watchRunner(match)
  const move = {
    match, revision: brief.revision, branch: brief.branch,
    key: view.actions.find(a => a.kind === 'keep').key, connectionId: player.connectionId,
  }
  const id = randomUUID()
  const { version } = (await request(retiring, '/api/account?passive=1', { headers })).body

  // A second tab observes shutdown while the player's inbound traffic is
  // paused. Let the signed move cross the notice on the wire. Resume reads
  // only after sending it, so restartAck follows the move in socket order.
  player.ws.pause()
  const uploading = Promise.withResolvers()
  const notice = marker.pauseForRestart()
  const closed = Promise.all([player.restarted(), marker.restarted()])
  const [revision, save, probe] = await Promise.all([
    notice.then(() => {
      const reply = player.command('move', move, id)
      player.ws.resume()
      return reply
    }),
    request(retiring, '/api/profile', {
      headers, payload: { ...identity, version, data: { cardBack: 'Koi' } },
      duringUpload() {
        uploading.resolve()
        // Slow HTTP must not hold up acknowledged sockets. Finish the POST
        // only once both have closed, with the dispatcher still live.
        return closed
      },
    }),
    notice.then(() => request(next, '/api/account?passive=1&refresh=1', { headers })),
    player.pauseForRestart(), closed,
    uploading.promise.then(() => retiring.stop()),
  ])
  assert.equal(probe.body.accountId, identity.accountId)
  assert.equal(save.body.version, version + 1)
  assert.equal(revision, brief.revision + 1)

  // Model a lost reply by retrying the exact request on the new connection.
  // A replay must return the original receipt even if the AI has moved on.
  const resumed = await connect(next)
  assert.notEqual(resumed.connectionId, move.connectionId)
  assert.equal(await resumed.command('move', move, id), revision)
  assert.equal(sql(`SELECT count(*) FROM receipts WHERE id='${id}'`), '1')
  const board = await resumed.command('watch', { match })
  assert.ok(!board.readOnly && board.brief.side === 'runner' && board.brief.revision >= revision)
  const profile = (await request(next, '/api/account?passive=1', { headers })).body
  assert.equal(profile.version, version + 1)
  assert.equal(profile.data.cardBack, 'Koi')
  console.log('SIGTERM preserved the active move, acknowledged restart, exact retry and in-flight profile save')
  return resumed
}

async function resumeGuest(first, second) {
  const guest = cookie(await request(first, '/api/account'), '__Host-trace7-guest')
  const a = await session(first, guest)
  const match = await a.command('solo', {
    side: 'corp', deck: JSON.parse(readFileSync('data/decks.json', 'utf8'))['starter-corp'],
    enemy: 'starter-runner', level: 1, opponentSteps: true,
  })
  const opened = await a.command('watch', { match })
  const b = await session(second, guest)
  const { brief, view, step, readOnly } = await b.command('watch', { match })
  assert.ok(!readOnly && brief.side === 'corp')
  assert.equal(step, opened.step)
  assert.deepEqual(view.corp.hand.map(c => c.id), opened.view.corp.hand.map(c => c.id))
  assert.ok(view.runner.hand.every(c => !c.id))
  const key = view.actions.find(o => o.kind === 'keep').key
  await b.command('move', { match, revision: brief.revision, branch: brief.branch, key })
  assert.ok((await a.command('watch', { match })).step > step)
  assert.equal(sql('SELECT count(*) FROM native_matches'), '1')
  console.log('The returning guest kept the same hand and played across two Rust replicas')
}

async function transfer(first, second) {
  const guestName = '__Host-trace7-guest'
  const loginName = '__Host-netrunner'
  const seen = await request(first, '/api/account')
  assert.equal(seen.body.user, null)
  assert.equal(seen.body.registration, false)
  const guest = cookie(seen, guestName)
  const headers = { cookie: guest }
  const renewed = await request(second, '/api/account', { headers })
  assert.equal(renewed.body.registration, true)
  assert.ok(cookie(renewed, guestName) === guest, 'Second replica lost the guest')

  await session(first, null, { token: 'a'.repeat(64) }, true)
  const visitor = await session(first, guest)
  const deck = JSON.parse(readFileSync('data/decks.json', 'utf8'))['starter-runner']
  const match = await visitor.command('solo', {
    side: 'runner', deck, enemy: 'starter-corp', level: 1, opponentSteps: true,
  })
  const before = await visitor.watchRunner(match)
  assert.equal(before.brief.side, 'runner')
  assert.equal(sql("SELECT count(*) FROM native_matches WHERE data ? 'guestExpiresAt'"), '2')

  const payload = { username: 'HostedPlayer', password: randomBytes(32).toString('base64url'), data: {} }
  await request(first, '/api/register', { headers, payload, status: 403 })
  await request(second, '/api/register', { headers, payload, status: 400 })
  // Inject one synthetic, expiring proof instead of invoking a mail provider.
  // Everything from its consumption to the session transition is real.
  const emailToken = randomBytes(32).toString('base64url')
  const hash = createHash('sha256').update(emailToken).digest('hex')
  sql(`INSERT INTO email_verifications(token,email,purpose,expires)
      VALUES ('${hash}','drill@example.org','verify',now()+interval '10 min')`)
  const created = await request(second, '/api/register', { headers, payload: { ...payload, emailToken } })
  await visitor.revoked()
  const { user, accountId } = created.body
  assert.equal(user, payload.username)
  assert.ok(/^[0-9a-f]{64}$/.test(accountId))
  const identity = { user, accountId }
  const login = cookie(created, loginName)
  cookie(created, guestName, true)
  assert.equal(sql('SELECT count(*) FROM email_verifications'), '0')
  assert.equal(sql(`SELECT count(*) FROM native_matches
      WHERE NOT (data ? 'guestExpiresAt') AND data#>>'{seats,runner,account}'='true'
        AND data#>>'{seats,runner,name}'='HostedPlayer'`), '1')
  await session(first, guest, {}, true)
  const replacement = await request(first, '/api/account', { headers })
  assert.ok(cookie(replacement, guestName) !== guest, 'Claimed guest credential was renewed')
  console.log('Closed and open registration, guest claim and cross-replica eviction passed')

  const refresh = '/api/account?refresh=1&passive=1'
  for (const replica of [first, second]) {
    const response = await request(replica, refresh, { headers: { cookie: login } })
    assert.equal(response.body.user, user)
    assert.ok(response.body.accountId === accountId)
  }
  for (const headers of [
    { cookie: login, host: alias, origin: 'https://' + alias },
    { cookie: login + '; ' + login },
  ]) {
    const response = await request(first, refresh, { headers })
    assert.equal(response.body.user, null)
  }

  const tabs = await Promise.all([first, second].map(replica => session(replica, login, identity)))
  for (const tab of tabs) {
    const state = await tab.command('watch', { match })
    assert.equal(state.brief.revision, before.brief.revision)
    assert.equal(state.brief.side, 'runner')
    assert.deepEqual(state.view.runner.hand.map(c => c.id), before.view.runner.hand.map(c => c.id))
    assert.ok(state.view.corp.hand.every(c => !c.id))
  }
  tabs.push(await handoff(await start(false), second, login, identity, match))
  await request(first, '/api/logout', { headers: { cookie: login }, payload: identity })
  await Promise.all(tabs.map(tab => tab.revoked()))
  await first.stop()
  const loggedOut = await request(second, refresh, { headers: { cookie: login } })
  assert.equal(loggedOut.body.user, null)
  await session(second, login, identity, true)
  await second.stop()
  console.log('Origin-bound sessions, private seat transfer and cross-replica logout passed')
}

function cleanup() {
  for (const proc of children) proc.kill('SIGKILL')
  if (existsSync(join(data, 'postmaster.pid')))
    pg('pg_ctl', ['-D', data, '-w', '-m', 'fast', 'stop'])
  rmSync(root, { recursive: true, force: true })
}
process.once('exit', cleanup)
process.once('SIGINT', () => process.exit(130))
process.once('SIGTERM', () => process.exit(143))

try {
  await prepare()
  if (!flags.has('--init-only')) {
    startupChecks()
    const first = await start(false)
    const second = await start(true)
    await proxyChecks(first)
    await resumeGuest(first, second)
    initialize()
    assert.equal(invoke(server, ['--check-archives'], { cwd: game, env: serve }),
      'Verified 0 match archives.\nVerified 0 room archives.')
    assert.equal(JSON.parse(invoke(server, ['--check-saves'], { cwd: game, env: serve })).blocked, 0)
    await transfer(first, second)
  }
} finally {
  process.off('exit', cleanup)
  cleanup()
}
