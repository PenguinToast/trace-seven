// Order a pair of effects, then follow the suspended choice through nested
// instructions on both seats. Check outcomes as well as public vs private info.
import assert from 'node:assert/strict'
import { counters, credit, owns, remotes, rezzed, start, turnStart, virus } from './nativeTable.mjs'
import { browser, runTable } from './runTable.mjs'

const panel = s => s.p.locator('.task').innerText()
const chooser = s => s.p.locator('dialog[open]')
const commit = s => s.click(s.p.locator('[data-commit-picks]:visible').last())
async function resolve(g, width, play) {
  const t = await runTable(g, width)
  try { await play(t) } finally { await t.close() }
}

async function recover(width) {
  const g = start({
    side: 'corp', corp: { identity: 'haas_bioroid_precision_design', hand: ['seamless_launch', 'hedge_fund'] },
    servers: remotes([counters('longevity_serum', 'advancement', 3)]),
  })
  const [recover, shuffle] = g.corp.hand
  const before = g.corp.deck
  g.pick(a => a.kind === 'score')
  await resolve(g, width, async ({corp, runner}) => {
    assert.equal(corp.view().reaction?.ordering, undefined)
    assert.match(await panel(runner), /Resolving Longevity Serum/i)
    for (const p of [recover, shuffle]) await corp.press('.hand .face[data-uid="' + p.uid + '"]')
    await commit(corp)
    assert.match(await panel(runner), /Resolving Longevity Serum/i)
    assert.doesNotMatch(await panel(runner), /Seamless Launch|Hedge Fund/)
    await corp.press(chooser(corp).locator('.pickCard').filter({hasText: 'Hedge Fund'}))
    await commit(corp)
    assert.match(await panel(runner), /Resolving Precision Design/i)
    await corp.pick(a => a.card === recover.uid)
    assert.equal(g.corp.deck, before + 1)
    assert(owns(g.corp.hand, recover))
    assert.equal(corp.view().reaction, undefined)
  })
}

async function threshold(width, pool) {
  const g = turnStart('corp', {
    servers: remotes([{ ...credit('nico_campaign', 9), rezzed: true }, rezzed('bladderwort')]),
    corp: { credits: pool }, runner: { hand: ['cleaver'] },
  })
  const damage = g.server('remote2').root[0]
  await resolve(g, width, async ({corp}) => {
    if (pool === 3) {
      assert.match(await panel(corp), /1 net damage/)
      await corp.click('.face[data-uid="' + damage.uid + '"]')
    }
    assert.equal(corp.view().phase, 'action')
    assert.equal(g.corp.credits, pool + 4)
    assert.equal(g.runner.hand.length, pool === 3 ? 0 : 1)
  })
}

// Interleave eligible payouts, a final installment, conditional damage and
// optional draws on sixteen remotes. Resolve the turn from start to finish.
async function crowded(width) {
  const roots = []
  for (let i = 0; i < 3; i++) {
    roots.push(credit('nico_campaign', 9 - i * 3), rezzed('refuge_campaign'), rezzed('csr_campaign'),
      counters('ubiquitous_vig', 'advancement', i + 1), counters('clearinghouse', 'advancement', i + 1))
  }
  roots.push(rezzed('bladderwort'))
  const g = turnStart('corp', {
    servers: remotes(roots.map(slot => ({ ...slot, rezzed: true }))),
    corp: { credits: 3 }, runner: { hand: Array(5).fill('sure_gamble') },
  })
  const installed = id => g.project('corp').servers.flatMap(s => s.root).filter(f => f.id === id)
  const nico = installed('nico_campaign'), clearing = installed('clearinghouse')
  const [damage] = installed('bladderwort')
  await resolve(g, width, async ({corp, runner}) => {
    const row = card => corp.p.locator('.commands [data-aim-card="' + card.uid + '"][data-action]')
    assert.match(await panel(corp), /16 pending/i)
    assert.match(await panel(corp), /8 payouts/i)
    assert.match(await panel(corp), /stops the damage/)
    await corp.click(row(damage))
    assert.equal(g.runner.hand.length, 4)
    const source = row(nico[1])
    if (width === 1440) {
      await source.hover()
      assert(await corp.p.locator('.face[data-uid="' + nico[1].uid + '"][data-aimed-card]').count())
    }
    await corp.click(source)
    assert.equal(installed('nico_campaign')[0].counters.credit, 9)
    assert.equal(installed('nico_campaign')[1].counters.credit, 3)
    assert.match(await panel(corp), /7 payouts/i)
    await corp.click('[data-collect]')
    assert.equal(g.corp.credits, 22)
    for (const s of [corp, runner]) {
      const payouts = (await s.receipts()).slice(-7)
      const gains = payouts.map(text => Number(text.match(/\+(\d+)₡/)?.[1]))
      assert.deepEqual(gains.sort(), [1, 2, 2, 2, 2, 3, 3])
    }
    assert.equal(installed('nico_campaign')[0].counters.credit, 6)
    assert(owns(installed('nico_campaign'), nico[2]))
    assert.match(await panel(corp), /7 pending/i)
    await corp.click(row(clearing[2]))
    assert.match(await panel(corp), /3 meat damage/)
    await corp.press('.reactionPath summary')
    assert.match(await panel(corp), /CSR Campaign ×3/i)
    assert.equal(runner.view().reaction?.pending, undefined)
    await corp.pick(a => a.answer)
    assert.equal(g.runner.hand.length, 1)
    await corp.click(row(nico[2]))
    assert(owns(g.corp.discard, nico[2]))
    for (const p of clearing.slice(0, 2)) {
      await corp.click(row(p))
      await corp.pick(a => a.answer === false)
    }
    for (const draw of [true, false, true]) await corp.pick(a => a.answer === draw)
    assert.equal(g.corp.credits, 25)
    assert.equal(g.corp.hand.length, 3)
    assert.equal(corp.view().phase, 'action')
  })
}

async function enableDraw(width) {
  const g = turnStart('runner', { rig: [virus('fermenter', 1), 'the_nihilist'] })
  await resolve(g, width, async ({corp, runner}) => {
    assert.equal(runner.view().reaction?.ordering, undefined)
    assert.equal(g.rig[0].counters.virus ?? 0, 2)
    assert.match(await panel(runner), /Spend 2 counters/i)
    await runner.pick(a => a.answer === true)
    assert.equal(g.rig[0].counters.virus ?? 0, 0)
    assert.match(await panel(corp), /let runner draw/i)
    await corp.pick(a => a.answer === false)
    assert.equal(g.runner.hand.length, 2)
  })
}

async function nestedDraw(width) {
  const g = start({
    rig: ['zenit_chip_jz_2mj', 'the_class_act'],
    runner: { hand: ['sure_gamble', 'joy_ride'], deck: ['unity', 'cleaver', ...Array(6).fill('sure_gamble')] },
  })
  g.pick(a => a.id === 'joy_ride')
  const grip = g.runner.hand.length
  await resolve(g, width, async ({runner, corp}) => {
    await runner.pick(a => a.kind === 'continue')
    assert.match(await panel(runner), /Draw 5 cards/)
    assert.match(await panel(runner), /first draw only/)
    await runner.pick(a => a.id === 'joy_ride')
    const detail = await chooser(runner).innerText()
    assert.match(detail, /Joy Ride/)
    assert.match(detail, /The Class Act/)
    assert.match(detail, /Pending · Zenit Chip/)
    assert.match(detail, /Draw the other 5 cards/)
    assert.doesNotMatch(await panel(corp), /Cleaver|Unity/)
    await runner.pick(a => a.id === 'unity')
    assert(!g.runner.hand.some(f => f.id === 'unity'))
    assert(g.runner.hand.some(f => f.id === 'cleaver'))
    assert.equal(g.runner.hand.length, grip + 6)
    const draws = corp.view().events.filter(e => e.kind === 'draw').slice(-2)
    assert.deepEqual(draws.map(e => [e.count, e.source]), [[5, 'joy_ride'], [1, 'zenit_chip_jz_2mj']])
  })
}

// Preventing the first stop with Lucky Charm should close the interrupt
// window. Trying Shred first can leave the Charm for the next barrier.
async function stopRun(width, useCharm) {
  const remote = 'remote1'
  const g = start({
    rig: ['lucky_charm'], flags: { 'success:hq': 1 },
    servers: [{ id: remote, root: ['regolith_mining_license'], ice: ['palisade', 'palisade'] }],
    runner: { hand: ['shred'] }, corp: { hand: ['hedge_fund'] },
  })
  const [inner] = g.server(remote).ice, [hidden] = g.corp.hand, [charm] = g.rig, [shred] = g.runner.hand
  const pass = a => a.kind === 'continue'
  g.pick(a => a.id === 'shred')
  await resolve(g, width, async ({corp, runner}) => {
    await runner.pick(a => a.mode === remote)
    await runner.pick(pass)
    assert.match(await panel(runner), /1 random card from HQ/)
    assert.doesNotMatch(await panel(runner), /Hedge Fund|Regolith/)
    await runner.pick(a => a.id === (useCharm ? charm.id : shred.id))
    if (useCharm) await runner.pick(a => a.answer)
    else await corp.pick(a => a.answer === false)
    assert(owns(g.corp.hand, hidden))
    await runner.pick(pass)
    assert.equal(g.run.ice, inner.uid)
    assert.match(await runner.p.locator('.relayEffect').innerText(), /Shred won’t apply again/i)
    await runner.pick(pass)
    if (useCharm) {
      assert.equal(g.run, undefined)
      assert(owns(g.corp.hand, hidden))
    } else {
      assert.equal(runner.view().focus?.id, charm.id)
      await runner.pick(a => a.answer)
      assert(g.run)
    }
    assert(owns(g.runner.other, charm))
  })
}

try {
  await Promise.all([1440, 390, 568].map(async w => {
    await crowded(w)
    await recover(w)
    await threshold(w, 3)
    await threshold(w, 4)
    await nestedDraw(w)
    await enableDraw(w)
    await stopRun(w, true)
    await stopRun(w, false)
    console.log(w, 'both seats resolved chains')
  }))
} finally { await browser.close() }
