import assert from 'node:assert/strict'
import { choiceMatch } from './choiceMatch.mjs'
import { responsive, reachable } from './responsive.mjs'

// One run includes a reversed trace, secret bids and stacked costs to steal.
async function encounter(server, t) {
  const match = await choiceMatch(server, t, 'reverse', {
    corp: { credits: 14, hand: ['surveillance_sweep'] },
    runner: { credits: 12 },
    servers: [{
      id: 'remote1', root: ['hostile_takeover', 'caprice_nisei', 'red_herrings', 'strongbox'], ice: ['shadow'],
    }],
    rig: [],
  }, undefined, undefined, 'unlimited')
  const { corp, runner, view, move } = match
  for (let i = 0; i < 24; i++) {
    const peer = (await view(corp)).decision === 'corp' ? corp : runner
    const v = await view(peer)
    if (v.traceBid) {
      assert.equal(v.side, 'runner')
      assert.ok(v.traceBid.runnerFirst)
      return match
    }
    const find = (kind, id) => v.actions.find(a => a.kind === kind && (!id || a.id === id))
    const next = find('rez') || find('play', 'surveillance_sweep') ||
      v.actions.find(a => a.kind === 'run' && a.server === 'remote1') ||
      find('continue') || find('end-turn') || find('credit')
    assert.ok(next, v.phase + ' · ' + v.actions.map(a => a.label))
    await move(peer, next.key)
  }
  assert.fail('Trace did not start')
}

responsive('Reverse trace, psi game and steal costs', async ({ server, open, press, choose, t }) => {
  const { corp, runner, id, view, move } = await encounter(server, t)
  const [r, c] = await Promise.all([runner, corp].map(peer => open('/match/' + id, peer)))

  async function at(peer, predicate) {
    let v
    for (let n = 0; n < 140; n++) {
      v = await view(peer)
      if (predicate(v)) return v
      await new Promise(resolve => setTimeout(resolve, 75))
    }
    assert.fail(v.phase + ' · ' + v.actions.map(a => a.label))
  }

  for (const page of [r, c]) {
    const step = page.locator('.traceStep')
    await step.waitFor()
    const bid = page.locator('.traceBid')
    const spend = bid.locator('.primary')
    const plus = step.getByRole('button', { name: 'Spend one more' })
    const minus = step.getByRole('button', { name: 'Spend one less' })
    const verdict = bid.locator('.traceVerdict')
    await reachable(plus)
    await press(plus)
    await reachable(minus)
    await press(minus)
    if (page === c) assert.match(await verdict.innerText(), /Runner evades/)
    for (let n = 0; n < (page === r ? 4 : 3); n++) await press(plus)
    assert.match(await verdict.innerText(), page === r ? /Corp bids next/ : /Trace successful/)
    await reachable(spend)
    await choose(spend)
  }
  await c.locator('.traceBid').waitFor({ state: 'hidden' })
  await at(runner, v => v.runner.tags === 1)

  const control = (page, key) => page.locator('[data-action="' + key + '"]:visible').last()
  for (const [peer, page] of [[corp, c], [runner, r]]) {
    const v = await at(peer, x => x.actions.some(a => a.pickPurpose === 'psiBid'))
    await page.locator('.psiPanel').waitFor()
    const bid = control(page, v.actions.find(a => a.mode === 1).key)
    await reachable(bid)
    if (peer === runner) assert.match(await page.locator('.psiRule').innerText(), /sealed/)
    await choose(bid)
  }
  // On passing the last ice, Caprice resolves before the jack-out window.
  await at(runner, v => v.phase === 'movement')
  await move(runner, 'continue')
  await move(corp, 'continue')
  const pick = await at(runner, x => x.actions.some(a => a.label.includes('root 1')))
  await move(runner, pick.actions.find(a => a.label.includes('root 1')).key)
  const before = await view(runner), steal = before.actions.find(a => a.access === 'steal')
  const button = control(r, steal.key)
  await reachable(button)
  assert.match(await button.innerText(), /1 click.*5₡/s)
  await choose(button)
  await at(runner, x => x.runner.credits === before.runner.credits - 5 && x.runner.clicks === before.runner.clicks - 1)
})
