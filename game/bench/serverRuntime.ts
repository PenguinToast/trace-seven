// Run from game/ with ./postgres run node --experimental-strip-types bench/serverRuntime.ts
// Node clients stay fixed. TEST_BUN selects the server executable.
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import test, { type TestContext } from 'node:test'
import { choose } from '../ai.ts'
import { library, constructedPairs, sparring } from '../lists.ts'
import { matchStore } from '../server/matchStore.ts'
import { accountNodes } from '../tests/server/publicServer.ts'
import { nextRevision, session } from '../tests/server/testServer.ts'

// Stop below the public request budget. Each trial uses fresh accounts,
// two replicas and its own temporary database schema.
async function trial(t: TestContext, seed: string, [cd, rd]: string[]) {
  const { db, left, right, a, b } = await accountNodes(t)
  const register = async (request: typeof a, username: string) => {
    const login = await request('register', { username, password: 'Disposable benchmark account' })
    assert.equal(login.status, 200)
    return login.cookie
  }
  const peers = {
    corp: await left.signed('north', await register(a, 'north')),
    runner: await right.signed('south', await register(b, 'south')),
  }
  const { rows } = await db.query('SELECT owner, username FROM accounts')
  const seat = (name: string, deck: string) => ({
    name, owner: rows.find(r => r.username === name).owner, account: true, ready: true, deck: library[deck],
  })
  const store = matchStore(db)
  const m = await store.create({
    corp: seat('north', cd), runner: seat('south', rd),
  }, 'Runtime trial', { room: 'benchmark', seed })
  const { watch, stamp } = session(m.id)
  const states = { corp: await watch(peers.corp), runner: await watch(peers.runner) }
  const memory = { corp: {}, runner: {} }
  const trace = createHash('sha256')
  const samples: number[] = []
  for (let i = 0; i < 100 && !states.corp.view.winner; i++) {
    const side = states.corp.view.decision
    const state = states[side]
    const key = choose(state.view, 'hard', memory[side])
    const revision = state.brief.revision + 1
    const start = performance.now()
    const [corp, runner, receipt] = await Promise.all([
      nextRevision(peers.corp.ws, m.id, revision), nextRevision(peers.runner.ws, m.id, revision),
      peers[side].send('move', { ...stamp(state), key }),
    ])
    samples.push(performance.now() - start)
    assert.equal(receipt, revision)
    trace.update(JSON.stringify([side, key, corp.view, runner.view]))
    states.corp = corp
    states.runner = runner
  }
  return { trace: trace.digest('hex'), samples }
}

test('compare committed moves delivered to both players', async t => {
  const bun = process.env.TEST_BUN
  assert.ok(bun, 'Set TEST_BUN to the path of a local Bun binary')
  const all = { node: [] as number[], bun: [] as number[] }
  for (const [index, pair] of constructedPairs(sparring).entries()) {
    const seed = [process.argv[2] ?? 'runtime', ...pair].join('/')
    const order = ['node', 'bun'] as const
    let expected: string | undefined
    for (const runtime of index % 2 ? [...order].reverse() : order) {
      await t.test(runtime + ' ' + seed, { timeout: 30000 }, async sub => {
        process.env.TEST_BUN = runtime === 'bun' ? bun : ''
        const { trace, samples } = await trial(sub, seed, pair)
        if (expected) assert.equal(trace, expected)
        expected = trace
        all[runtime].push(...samples)
      })
    }
  }
  for (const [runtime, samples] of Object.entries(all)) {
    samples.sort((a, b) => a - b)
    const percentile = (n: number) => samples[Math.ceil(n * samples.length) - 1]?.toFixed(2)
    console.log(runtime, { moves: samples.length, p50ms: percentile(0.5), p95ms: percentile(0.95) })
  }
})
