import assert from 'node:assert/strict'
import { library } from '../../lists.ts'
import { choiceMatch } from './choiceMatch.mjs'
import { responsive, reachable } from './responsive.mjs'

// Bring all seven historically ambiguous cards to the same turn. Both
// modes must be available for the choice of signed action to matter.
responsive('Competing actions on Corp assets', async ({ server, open, press, choose, touch, mixedPrimary, t }) => {
  const mca = 'mca_austerity_policy',
    ngo = 'ngo_front',
    mark = 'mark_yale',
    it = 'it_department',
    vault = 'sealed_vault',
    j = 'jackson_howard',
    s = 'shannon_claire',
    n = 'nisei_mk_ii'
  const roots = ['cybernetics_court', mca, ngo, mark, it, vault, j, s, n]
  const { id, corp, runner, view, move } = await choiceMatch(
    server,
    t,
    'assetModes',
    {
      corp: { credits: 40, discard: ['offworld_office'], readyIce: 'hq' },
      servers: [{ id: 'hq', ice: ['ice_wall'] }, ...roots.map((p, i) => ({ id: 'remote' + (i + 1), root: [p] }))],
      runner: {},
      rig: [],
    },
    undefined,
    library['starter-corp'],
    'unlimited',
  )
  const find = async (id, kind, label) => {
    const v = await view(corp)
    const a = v.actions.find(a => (!id || a.id === id) && (!kind || a.kind === kind) && (!label || label.test(a.label)))
    assert.ok(a, [id, kind, label, v.actions.map(a => a.label)])
    return a
  }
  async function prep(id, kind, label) {
    await move(corp, (await find(id, kind, label)).key)
  }
  for (const card of roots.slice(0, -1)) await prep(card, 'rez')
  async function priority() {
    for (let i = 0; i < 10; i++) {
      const v = await view(corp)
      const pass = v.actions.find(a => a.label === 'Pass priority')
      if (!pass) return
      await move(corp, pass.key)
    }
    assert.fail('Unexpected priority loop')
  }
  await priority()
  for (const stage of [1, 2, 3]) {
    await prep(mca, 'ability', /Power counters/)
    for (let i = 0; i < 2; i++) await prep(stage === 3 ? ngo : n, 'advance')
    if (stage === 2) await prep(n, 'score')
    await move(corp, 'end-turn')
    await priority()
    for (let i = 0; i < 3; i++) {
      await move(runner, 'credit')
      await priority()
    }
    await move(runner, 'end-turn')
    await priority()
  }
  const [c, r] = await Promise.all([open('/match/' + id, corp), open('/match/' + id, runner)])
  for (const page of [c, r]) await page.addLocatorHandler(page.locator('[data-dismiss-tip]'), press)
  await c.locator('.table').waitFor()
  await c.evaluate(() => {
    localStorage.language = 'de'
    localStorage.actionHand = JSON.stringify('left')
  })
  await c.reload()
  await c.locator('html[lang=de] .table').waitFor()
  const wait = (page, n) => page.waitForFunction(n => +document.querySelector('.table')?.dataset.revision >= n, n)
  async function mode(id, pattern) {
    const a = await find(id, 'ability', pattern)
    const revision = Number(a.key.split('.')[0])
    await wait(c, revision)
    const face = c.locator('.face[data-uid="' + a.card + '"]').first()
    const shortcut = await face.getAttribute('data-action')
    if (shortcut) {
      if (!touch) await face.hover()
      await press(face.locator('..').locator('.peek'))
    } else await press(face)
    const others = (await view(corp)).actions.filter(x => x.card === a.card && x.kind === 'ability')
    assert.equal(new Set(others.map(a => a.key)).size, others.length)
    const command = a => c.locator('.commands [data-action="' + a.key + '"]')
    for (const x of others) await reachable(command(x))
    // A mouse opening the next menu leaves the synthetic touch pointer
    // on that same row. Separate unrelated taps past the double-tap window.
    if (mixedPrimary) await c.waitForTimeout(520)
    await choose(command(a))
    await wait(c, revision + 1)
  }
  const before = (await view(corp)).corp.credits
  await mode(mca, /Gain 4/)
  assert.equal((await view(runner)).corp.clicks, 6)
  await mode(ngo, /Gain 8/)
  await mode(mark, /agenda counter/)
  await mode(mark, /Trash/)
  await mode(it, /Add/)
  await mode(it, /boost/)
  await mode(vault, /Place/)
  await prep(null, null, /^7$/)
  await mode(vault, /click/)
  await prep(null, null, /^2$/)
  await mode(vault, /Trash/)
  await prep(null, null, /^4$/)
  await mode(j, /Draw/)
  await mode(s, /Draw/)
  await mode(s, /Trash/)
  await prep(null, null, /Archives/)
  await mode(j, /Shuffle/)
  await prep(s)
  await prep(null, null, /Decline/)
  const v = await view(corp)
  await wait(r, Number(v.actions[0].key.split('.')[0]))
  assert.equal((await view(runner)).corp.credits, before + 11)
  assert.equal(v.corp.clicks, 2)
  assert.equal(v.corp.points, 2)
})
