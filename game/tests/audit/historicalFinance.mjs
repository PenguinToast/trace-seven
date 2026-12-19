import assert from 'node:assert/strict'
import { library } from '../../lists.ts'
import { choiceMatch } from './choiceMatch.mjs'
import { responsive, reachable } from './responsive.mjs'

// Play through the same match as both seats. Ghosttongue cannot reduce
// Student Loans. Interest only pays if the deposit has already resolved.
responsive(
  'Additional play costs and C.I. Fund trigger order',
  async ({ server, t, open, choose, press, touch, viewport }) => {
    const roots = ['c_i_fund', 'student_loans', 'cybernetics_court', 'shell_corporation']
    const { id, corp, runner, view, move } = await choiceMatch(
      server,
      t,
      'interest',
      {
        corp: { credits: 20 },
        runner: { hand: ['easy_mark', 'easy_mark'] },
        rig: ['ghosttongue'],
        servers: roots.map((p, i) => ({ id: 'remote' + (i + 1), root: [p] })),
      },
      undefined,
      library['starter-corp'],
      'unlimited',
    )
    async function prep(seat, filter) {
      const v = await view(seat),
        next = v.actions.find(filter)
      assert.ok(
        next,
        v.actions.map(a => a.label),
      )
      await move(seat, next.key)
    }
    async function priority() {
      for (let i = 0; i < 10; i++) {
        const pass = (await view(corp)).actions.find(a => a.label === 'Pass priority')
        if (!pass) return
        await move(corp, pass.key)
      }
      assert.fail('Unexpected priority loop')
    }
    for (const id of roots) await prep(corp, a => a.id === id && a.kind === 'rez')
    await priority()
    await prep(corp, a => a.label === '3')
    const shell = a => a.id === 'shell_corporation' && a.kind === 'ability'
    await prep(corp, a => shell(a) && /Place/.test(a.label))
    for (let i = 0; i < 2; i++) await move(corp, 'credit')
    await move(corp, 'end-turn')
    await priority()
    const event = a => a.id === 'easy_mark' && a.kind === 'play'
    await prep(runner, event)
    await priority()
    const [c, r] = await Promise.all([open('/match/' + id, corp), open('/match/' + id, runner)])
    for (const page of [c, r]) await page.addLocatorHandler(page.locator('[data-dismiss-tip]'), press)
    const wait = (page, n) => page.waitForFunction(n => +document.querySelector('.table')?.dataset.revision >= n, n)
    const run = await view(runner),
      a = run.actions.find(event)
    const rev = Number(a.key.split('.')[0])
    await wait(r, rev)
    const face = r.locator('.face[data-uid="' + a.card + '"]').first()
    if (await face.getAttribute('data-action')) {
      if (!touch) await face.hover()
      await press(face.locator('..').locator('.peek'))
    } else await press(face)
    const command = r.locator('.commands [data-action="' + a.key + '"]')
    await reachable(command)
    await choose(command)
    await wait(c, rev + 1)
    assert.equal((await view(corp)).runner.credits, run.runner.credits + 1)
    await priority()
    for (let i = 0; i < 2; i++) {
      await move(runner, 'credit')
      await priority()
    }
    await move(runner, 'end-turn')
    await priority()
    const order = await view(corp)
    assert.deepEqual(
      order.actions.map(a => a.trigger),
      ['fundDeposit', 'fundInterest'],
    )
    await wait(c, Number(order.actions[0].key.split('.')[0]))
    const buttons = c.locator('.resolveTrigger')
    assert.equal(await buttons.count(), 2)
    for (const button of await buttons.all()) await reachable(button)
    assert.notEqual(
      await buttons.first().getAttribute('aria-description'),
      await buttons.last().getAttribute('aria-description'),
    )
    const reverse = viewport.width > viewport.height
    if (reverse) await press(c.locator('.triggerNumber').last())
    await choose(c.getByRole('button', { name: /Use shown order/ }))
    await wait(c, Number(order.actions[0].key.split('.')[0]) + 1)
    await prep(corp, a => a.label === '3')
    await priority()
    const end = await view(corp)
    assert.equal(end.servers.flatMap(site => site.root).find(a => a.id === 'c_i_fund').counters.credit, reverse ? 6 : 8)
    const bank = end.actions.find(a => shell(a) && /Take/.test(a.label))
    assert.ok(bank)
    const revBank = Number(bank.key.split('.')[0])
    await wait(c, revBank)
    await press(c.locator('.face[data-uid="' + bank.card + '"]').first())
    for (const a of end.actions.filter(shell)) await reachable(c.locator('.commands [data-action="' + a.key + '"]'))
    await choose(c.locator('.commands [data-action="' + bank.key + '"]'))
    await wait(r, revBank + 1)
    assert.equal((await view(runner)).corp.credits, end.corp.credits + 3)
  },
)
