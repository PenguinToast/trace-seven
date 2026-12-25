import assert from 'node:assert/strict'
import { reachable, responsive } from './responsive.mjs'

// Simulate a tool wrapping a node after React rendered it. Leave the browser's
// own insertBefore and removeChild intact so they enforce real DOM ownership.
function wrap(node) {
  const wrapper = document.createElement('font')
  node.replaceWith(wrapper)
  wrapper.append(node)
}

responsive('Home updates after browser edits', async ({ server, open, press, choose, viewport, touch, feature }) => {
  const peer = viewport.width % 2 ? await server.peer('Visitor') : undefined
  let lobby, send, connections = 0
  const reports = []
  const page = await open('/', peer, undefined, p => p.routeWebSocket('**/*', socket => {
    const upstream = socket.connectToServer()
    send = games => socket.send(JSON.stringify({ lobby: { ...lobby, games } }))
    socket.onMessage(raw => {
      const frame = JSON.parse(raw)
      if (frame.browserError) reports.push(frame.browserError.source)
      else upstream.send(raw)
    })
    upstream.onMessage(raw => {
      const frame = JSON.parse(raw)
      if (frame.hello) {
        connections++
        frame.browserErrors = true
      }
      if (frame.lobby) lobby = frame.lobby
      socket.send(JSON.stringify(frame))
    })
  }))
  const campaign = page.locator('.homeMode').nth(3)
  await page.locator('.homeStart .primary').waitFor()
  await press(campaign)
  const star = page.locator('.homeStar')
  const resume = page.locator('.homeReturn')
  const solo = { id: 's', at: 10, side: 'runner', score: { turn: 1, corp: 0, runner: 0 } }
  const room = { ...solo, id: 'm', at: 11, room: 'r', opponent: { name: 'Player', account: true } }
  send([solo])
  const score = resume.locator(':scope > span > span')
  await score.waitFor()
  await wrapText(score)
  send([room, solo])
  await resume.locator('bdi').waitFor()
  assert.match(await score.innerText(), /@Player.*1.*0–0/)
  await reachable(resume)
  // A replacement can also detach the text completely. Updating the old
  // node would silently leave the visible score behind.
  await score.locator('span').evaluate(el => {
    const wrapper = document.createElement('font')
    wrapper.textContent = el.textContent
    el.replaceChildren(wrapper)
  })
  send([{ ...room, score: { turn: 2, corp: 1, runner: 3 } }, solo])
  await score.filter({ hasText: /@Player.*2.*3–1/ }).waitFor()
  await wrapText(score)
  send([solo])
  await resume.locator('bdi').waitFor({ state: 'detached' })
  assert.match(await score.innerText(), /1.*0–0/)
  send([])
  await resume.waitFor({ state: 'detached' })
  await campaign.locator('span').evaluate(wrap)
  await choose(star)
  await campaign.locator('.glyph').waitFor()
  assert.deepEqual(reports, [])

  // Move the whole sibling before insertion to exercise the recovery path.
  // Two consecutive failures must stop at an in-place retry, never a loop.
  const spotlight = page.locator('.homeFocus > .spotlight')
  await spotlight.evaluate(wrap)
  send([solo])
  await resume.waitFor()
  assert.equal(await star.getAttribute('aria-pressed'), 'true')
  if (touch && !feature) {
    await page.setViewportSize({ width: viewport.height, height: viewport.width })
    await reachable(star)
    await page.setViewportSize(viewport)
  }
  send([])
  await resume.waitFor({ state: 'detached' })
  await spotlight.evaluate(wrap)
  send([solo])
  const retry = page.locator('main.onlineGate button')
  await retry.waitFor()
  await reachable(retry)
  await press(retry)
  await resume.waitFor()
  assert.equal(await campaign.getAttribute('aria-pressed'), 'true')
  assert.equal(await star.getAttribute('aria-pressed'), 'true')
  await press(star)
  assert.equal(await star.getAttribute('aria-pressed'), 'false')
  assert.equal(connections, 1)
  assert.deepEqual(reports, ['react'])
})

async function wrapText(line) {
  const text = await line.evaluateHandle(el => el.lastChild.lastChild ?? el.lastChild)
  await text.evaluate(wrap)
}
