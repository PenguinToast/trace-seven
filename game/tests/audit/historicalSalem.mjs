import assert from 'node:assert/strict'
import { writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import { library } from '../../lists.ts'
import { choiceMatch } from './choiceMatch.mjs'
import { responsive, reachable } from './responsive.mjs'

// One named type has no match, one has two and one has a single
// mandatory target. The other seat should see the name and the loss.
responsive(
  'Salem names a type and inspects the grip',
  async ({ server, t, open, choose, press, viewport, feature }) => {
    const salem = 'ibrahim_salem'
    const { id, corp, runner, view, move } = await choiceMatch(
      server,
      t,
      'salem-name',
      {
        corp: { credits: 30 },
        runner: { hand: ['sure_gamble', 'easy_mark', 'corroder', 'astrolabe', 'daily_casts'] },
        rig: [],
        servers: ['cybernetics_court', salem, 'hostile_takeover'].map((id, i) => ({
          id: 'remote' + (i + 1),
          root: [id],
        })),
      },
      undefined,
      library['starter-corp'],
      'unlimited',
    )
    async function prep(id, kind) {
      const v = await view(corp),
        a = v.actions.find(a => a.id === id && (!kind || a.kind === kind))
      assert.ok(
        a,
        v.actions.map(o => o.label),
      )
      await move(corp, a.key)
    }
    const pass = async () => {
      for (let i = 0; i < 8; i++) {
        const a = (await view(corp)).actions.find(a => a.label === 'Pass priority')
        if (!a) return
        await move(corp, a.key)
      }
      assert.fail('Too many priority windows')
    }
    await prep('cybernetics_court', 'rez')
    await pass()
    for (const op of ['advance', 'advance', 'score']) await prep('hostile_takeover', op)
    await prep(salem, 'rez')
    if ((await view(corp)).actions.some(a => a.id === 'hostile_takeover')) await prep('hostile_takeover')
    async function next() {
      await pass()
      while ((await view(corp)).corp.clicks > 0) await move(corp, 'credit')
      await move(corp, 'end-turn')
      await pass()
      for (let i = 0; i < 4; i++) {
        await move(runner, 'credit')
        await pass()
      }
      await move(runner, 'end-turn')
      await pass()
    }
    await next()
    const [c, r] = await Promise.all([open('/match/' + id, corp), open('/match/' + id, runner)])
    for (const page of [r, c]) await page.addLocatorHandler(page.locator('[data-dismiss-tip]'), press)
    await c.locator('.table').waitFor()
    await c.evaluate(() => {
      localStorage.language = 'de'
      localStorage.actionHand = JSON.stringify('left')
    })
    await c.reload()
    await c.locator('html[lang=de] .table').waitFor()
    const wait = (page, n) => page.waitForFunction(n => +document.querySelector('.table')?.dataset.revision >= n, n)
    const button = a => c.locator('[data-action="' + a.key + '"]:visible').last()
    const folded = feature === 'horizontal' || feature === 'vertical'
    async function confirm(label, count, stage) {
      const menu = await view(corp)
      assert.equal(menu.actions.length, count)
      const a = menu.actions.find(a => a.label === label)
      assert.ok(
        a,
        menu.actions.map(o => o.label),
      )
      const n = Number(a.key.split('.')[0])
      await wait(c, n)
      if (!(await button(a).count())) {
        const opener = c.locator('.task button.offerList,.task button.pickOpener').first()
        if (await opener.count()) await press(opener)
      }
      for (const item of menu.actions) {
        const b = button(item)
        if (await b.evaluate(el => el.matches('.choiceFace'))) await reachable(b.locator('..'))
        else await reachable(b)
      }
      if (process.env.SALEM_ARTIFACTS && stage && (folded || [382, 568, 669].includes(viewport.width))) {
        const name = [viewport.width, viewport.height, feature || 'flat', stage].join('-') + '.png'
        const path = join(process.env.SALEM_ARTIFACTS, name)
        if (folded) {
          // A screenshot viewport override can temporarily flatten the display.
          const cdp = await c.context().newCDPSession(c)
          const { data } = await cdp.send('Page.captureScreenshot')
          await writeFile(path, Buffer.from(data, 'base64'))
          await cdp.detach()
        } else await c.screenshot({ path })
      }
      if (folded) assert.equal(await c.evaluate(() => window.viewport.segments.length), 2)
      // A trash target can open in the exact spot just tapped to name
      // its type. Start a fresh gesture past the double-tap guard.
      if (stage === 'pair' || stage === 'forced') await c.waitForTimeout(500)
      await choose(button(a))
      await wait(c, n + 1)
      await wait(r, n + 1)
    }
    await confirm('Identity', 10, 'name')
    assert.equal((await view(runner)).runner.hand.length, 5)
    await next()
    await confirm('Event', 10)
    await confirm('Easy Mark', 2, 'pair')
    await next()
    await confirm('Hardware', 10)
    await confirm('Astrolabe', 1, 'forced')
    assert.deepEqual((await view(runner)).runner.discard.map(p => p.id).sort(), ['astrolabe', 'easy_mark'])
  },
)
