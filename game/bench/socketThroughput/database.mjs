// Like rust/checkHosted, the benchmark never opens an existing database. A
// private socket and dedicated runtime role allow normal proxy rate limits.
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdtempSync, realpathSync, rmSync } from 'node:fs'
import { join } from 'node:path'
import pg from 'pg'
import { initializeDatabase } from '../../server/initialize.ts'

export async function disposable(t, init) {
  if (process.getuid?.() === 0 || ['TEST_DATABASE_URL', 'DATABASE_URL', 'PGHOST', 'PGHOSTADDR', 'PGSERVICE', 'PGDATA'].some(k => process.env[k]))
    throw Error('Run without PostgreSQL connection settings as an unprivileged user. The benchmark starts a throwaway cluster.')
  const path = process.env.PATH
  const bin = execFileSync('pg_config', ['--bindir'], { env: { PATH: path }, encoding: 'utf8' }).trim()
  assert(bin.startsWith('/'))
  const dir = realpathSync(mkdtempSync('/tmp/trace7-throughput-'))
  assert.match(dir, /^\/(private\/)?tmp\/trace7-throughput-\w+$/)
  const env = { PATH: '/usr/bin:/bin', HOME: dir, LC_ALL: 'C' }
  const data = join(dir, 'data'), port = '55432'
  const call = (tool, args, input) => execFileSync(join(bin, tool), args, { env, input, encoding: 'utf8', timeout: 30_000 })
  const dsn = role => 'postgresql://' + role + '@localhost:' + port + '/bench?host=' + encodeURIComponent(dir)
  const owner = dsn('bench_owner'), url = dsn('bench_runtime')
  const beforeDrop = []
  const db = new pg.Client({ connectionString: owner })
  let started = false, closed = false
  async function close() {
    if (closed) return
    closed = true
    try {
      await Promise.all(beforeDrop.map(stop => stop()))
    } finally {
      await db.end()
      if (started) call('pg_ctl', ['-D', data, '-m', 'fast', '-w', 'stop'])
      rmSync(dir, { recursive: true })
    }
  }
  t.after(close)
  call('initdb', ['-D', data, '--locale=C', '--encoding=UTF8', '--username=bootstrap',
    '--auth-local=trust', '--auth-host=scram-sha-256'])
  call('pg_ctl', ['-D', data, '-l', join(dir, 'log'), '-w', '-t', '15', '-o',
    "-c listen_addresses='' -c unix_socket_directories=" + dir + " -c unix_socket_permissions=0700 -p " + port, 'start'])
  started = true
  const sql = (name, input) => call('psql', ['-XqAtw', '-v', 'ON_ERROR_STOP=1', '-h', dir, '-p', port, '-U', 'bootstrap', '-d', name], input)
  assert.equal(sql('postgres', "SELECT current_setting('data_directory') WHERE inet_server_addr() IS NULL AND current_setting('listen_addresses')=''").trim(), data)
  sql('postgres', 'CREATE ROLE bench_owner LOGIN; CREATE ROLE bench_runtime LOGIN; CREATE DATABASE bench OWNER bench_owner;')
  sql('bench', 'ALTER SCHEMA public OWNER TO bench_owner; REVOKE CREATE ON SCHEMA public FROM PUBLIC; REVOKE CONNECT ON DATABASE bench FROM PUBLIC;')
  await db.connect()
  if (init) {
    execFileSync(init, [], { env: { ...env, DATABASE_URL: owner, GAME_RUNTIME_ROLE: 'bench_runtime' }, timeout: 30_000 })
  } else {
    await initializeDatabase(db, 'bench_runtime', { dedicatedRole: true })
  }
  return { db, url, owner, beforeDrop, env, close }
}
