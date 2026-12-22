// From game/ after building trace7-engine:
// ./with-bun bun bench/paymentParity.mjs rust/target/release/libtrace7_engine.dylib
import { spawnSync } from 'node:child_process'
import { resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

function collect(library) {
  const child = spawnSync(process.execPath, [fileURLToPath(import.meta.url), '--collect'], {
    env: { ...process.env, TRACE7_NATIVE_ENGINE: library }, encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'inherit'], maxBuffer: 16 * 1024 * 1024,
  })
  if (child.error) throw child.error
  if (child.status !== 0) throw Error('Payment scenarios failed')
  return child.stdout.trim().split('\n')
}

const [path] = process.argv.slice(2)
if (!path) throw Error('Supply a compiled trace7-engine library')
if (path !== '--collect') {
  // Bind just one implementation in each worker, including nested payment
  // decisions and the callbacks triggered by an atomic debit.
  const expected = collect('')
  const actual = collect(resolve(path))
  for (let i = 0; i < Math.max(actual.length, expected.length); i++) {
    if (actual[i] !== expected[i])
      throw Error('Payment mismatch at case ' + i + '\nTypeScript ' + expected[i] + '\nRust ' + actual[i])
  }
  console.log(expected.length + ' price, funding plan and payment cases matched')
} else {
  const { nativePayments } = await import('../engine/native.ts')
  if (!!nativePayments !== !!process.env.TRACE7_NATIVE_ENGINE) throw Error('Wrong payment implementation')
  const { quotePrice } = await import('../engine/priceDetails.ts')
  const { orderedFundingPlan } = await import('../engine/fundingPlan.ts')
  let seed = 27410
  const pick = limit => {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0
    return seed % limit
  }
  for (let i = 0; i < 5000; i++) {
    const base = pick(11)
    const parts = Array.from({ length: 1 + pick(8) }, (_, j) => ({
      source: pick(3) ? String(j) : null, amount: pick(11) - 6,
    }))
    console.log(JSON.stringify(['price', i, quotePrice(base, parts, pick(base + 1))]))

    const sources = Array.from({ length: 1 + pick(18) }, (_, j) => ({
      kind: 'card', uid: String(j), total: pick(7) + 1,
    }))
    const assigned = pick(sources.length)
    let cost = 0
    const plan = sources.flatMap((source, j) => {
      const amount = pick(source.total + 1)
      cost += amount
      if (j >= assigned) return [{ source: source.uid, amount }]
      source.assigned = amount
      return []
    }).reverse()
    switch (pick(9)) {
      case 0: plan.push({ ...plan[0] }); break
      case 1: plan[0].amount = -1; break
      case 2: plan[0].amount = NaN; break
      case 3: plan[0].source = 'unknown'; break
      case 4: plan[0].amount = '1'; break
      case 5: plan.pop(); break
    }
    console.log(JSON.stringify(['plan', i, orderedFundingPlan({ cost, sources }, plan)]))
  }

  const { fixture, put, run, play, next } = await import('../tests/rulings/rigCases.ts')
  for (const version of [6, 7, 8, 9]) for (const pool of [0, 1, 2, 10]) for (const temporary of [0, 1, 2])
    for (const amount of [1, 2, 3]) for (const card of ['penrose', 'unity']) for (const rewards of [false, true]) {
      const g = fixture()
      const banks = ['mantle', 'touchstone', 'trickster_taka'].map(id => put(g, id))
      const target = put(g, card)
      if (rewards) for (const id of ['the_twinning', 'keiko', 'the_back']) put(g, id)
      g.runner.credits = pool
      g.serial++
      delete g.flags.companion
      g.timingVersion = version
      banks[1].counters.credit = 2
      banks[2].counters.credit = 3
      run(g).credits = temporary
      const questions = []
      play(g.fund('runner', amount, { purpose: 'ability', target }), d => {
        questions.push([d.funding, d.options.map(o => o.mode)])
        return d.funding ? pick(d.options.length) : next(d)
      })
      console.log(JSON.stringify(['payment', version, pool, temporary, amount, card, rewards, questions,
        banks.map(p => p.counters.credit), g.runner.credits, g.run.credits, g.flags, g.run.flags]))
    }
}
