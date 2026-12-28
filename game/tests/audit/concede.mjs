import assert from 'node:assert/strict'
import { session } from '../server/testServer.ts'
import { reachable, responsive } from './responsive.mjs'

responsive('Concession survives a move and closes on rewind', async ({
  server, open, press, choose, t,
}) => {
  const corp = await server.peer('North')
  const runner = await server.peer('South')
  t.after(() => { corp.ws.close(); runner.ws.close() })
  const room = await corp.send('room', { format: 'starter', side: 'corp', private: true })
  await runner.send('join', { room, side: 'runner' })
  for (const peer of [corp, runner]) await peer.send('ready', { room, ready: true })
  const { match } = await corp.send('inspect', { room })
  const { watch, move } = session(match)
  await move(corp, 'keep')
  await move(runner, 'keep')
  const page = await open('/match/' + match, runner, 'zh-Hant')
  const button = name => page.getByRole('button', { name, exact: true })
  const menu = page.locator('.matchOptions:visible, .playMenu:visible')
  const concede = button('認輸')
  const confirm = button('本局認輸')
  const board = snapshot => page.locator(`.table[data-revision="${snapshot.brief.revision}"]`).first().waitFor()

  await menu.waitFor()
  const compact = await page.locator('.playMenu').isVisible()
  if (compact) await press(menu)
  await press(button('遊戲指南'))
  await page.getByRole('searchbox').fill('投降')
  const topic = page.locator('.guidePages').getByText('認輸', { exact: true })
  await press(topic)
  await reachable(page.getByText('設定 → 牌桌 → 認輸', { exact: true }))
  await press(page.locator('dialog[open] .exit'))

  // The compact menu and desktop header lead to the same table settings.
  if (compact) await press(menu)
  await press(page.locator('.appSettings:visible'))
  await reachable(concede)
  await press(concede)
  await reachable(confirm)
  const original = await watch(runner)
  await move(corp, 'credit')
  const advanced = await watch(runner)
  assert.equal(advanced.brief.branch, original.brief.branch)
  await board(advanced)
  assert(await confirm.isVisible())

  // Taking the click back must not transfer consent to the new branch.
  await move(corp, 'undo')
  const restored = await watch(runner)
  assert.notEqual(restored.brief.branch, original.brief.branch)
  await board(restored)
  await confirm.waitFor({ state: 'hidden' })
  await press(menu)
  await press(concede)
  await press(page.locator('dialog[open] .exit'))
  assert.equal((await watch(runner)).brief.winner, undefined)
  await press(menu)
  await press(concede)
  await choose(confirm)
  await menu.waitFor({ state: 'hidden' })
  assert.equal((await watch(runner)).brief.winner, 'corp')
})
