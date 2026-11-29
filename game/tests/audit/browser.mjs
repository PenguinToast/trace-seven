// From game/ after npm run build. Optional external Playwright installation.
// No test routes or synthetic decisions ship with the game.
import assert from 'node:assert/strict'
import { build, stop } from 'esbuild-wasm'
import { readFile } from 'node:fs/promises'
import { cards } from '../../catalog.ts'
import { printedEmphasis } from '../../ui/cards/printedEmphasis.ts'
import { deal, follow } from './browserDeals.mjs'
const { chromium } = await import(process.env.PLAYWRIGHT_MODULE ?? 'playwright')
const prints = JSON.parse(await readFile('../library/raw/netrunnerdb-cards.json')).data
const js = await build({
  stdin: {
    resolveDir: process.cwd(), loader: 'tsx', contents: `
      import { createRoot } from 'react-dom/client'
      import { flushSync } from 'react-dom'
      import { CardPreview } from './ui/cards/cardPreview.tsx'
      import { Table } from './ui/table/Table.tsx'
      const root = createRoot(document.querySelector('main'))
      window.show = (view, match, revision = 0) => {
        window.moved = []
        const brief = {id: match || crypto.randomUUID(), revision, side: view.side, level: 0}
        const snap = {view, brief, chat: [], step: revision}
        flushSync(() => root.render(<>{match && <CardPreview />}<Table key={brief.id} snap={snap}
          command={async (key, plan) => window.moved.push({key, plan})} /></>))
      }`
  },
  loader: {'.css': 'empty'}, bundle: true, write: false, jsx: 'automatic', format: 'iife',
  define: { 'process.env.NODE_ENV': '"production"', CARD_EMPHASIS: JSON.stringify(printedEmphasis(cards, prints)) },
})
stop()
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM })
const ids = process.argv.slice(2)
const sequences = ids[0] === '--sequences'
const sizes = [[1440,900],[390,844]]
if (sequences) sizes.push([568,320])
const pool = sequences ? [] : ids.length ? ids.map(id => cards[id]) : Object.values(cards)
let failures = 0
if (!sequences) console.log('card,width,path,follow')
try {
  await Promise.all(sizes.map(async ([width, height]) => {
    const touch = width < 600
    const p = await browser.newPage({ viewport: {width, height}, hasTouch: touch, reducedMotion: sequences ? 'no-preference' : 'reduce' })
    p.setDefaultTimeout(1500)
    const errors = []
    p.on('pageerror', e => errors.push(e.message))
    // Serve the same art, typefaces and CSS as a build without opening a port.
    await p.route('**/*', async route => {
      const path = new URL(route.request().url()).pathname
      if (path === '/') return route.fulfill({ contentType: 'text/html', body:
        '<!doctype html><html class="still"><link rel="stylesheet" href="/game.css"><main class="tablePage"></main></html>' })
      return route.fulfill({ path: (path.startsWith('/art/objects/') ? '../library' : 'public') + path })
    })
    await p.goto('http://localhost/')
    await p.addScriptTag({content: js.outputFiles[0].text})
    const press = control => touch ? control.tap() : control.click()
    const sent = () => p.evaluate(() => window.moved)
    if (sequences) {
      const { walkthrough } = await import('./browserSequences.mjs')
      await p.evaluate(() => document.documentElement.classList.remove('still'))
      await walkthrough(p, press, sent, touch)
      assert.deepEqual(errors, [])
      console.log(width + ' × ' + height + ' choices resolved')
      await p.close()
      return
    }
    async function render(view) {
      const overflow = await p.evaluate(v => {
        window.show(v)
        return Array.from(document.querySelectorAll('.cardChip.activation, .commands button'))
          .filter(btn => btn.offsetWidth && btn.scrollWidth > btn.clientWidth + 2)
          .map(btn => btn.innerText)
      }, view)
      assert.deepEqual(overflow, [], 'Control overflow: ' + overflow.join(', '))
    }
    async function inspect(card, title) {
      const info = p.locator('.focusCard')
      await press(info)
      const scan = p.locator('dialog[open] img[alt]').first()
      const valid = await scan.evaluate(async img => {
        await img.decode()
        const box = img.getBoundingClientRect()
        return img.naturalWidth >= 600 && box.height > 0 &&
          Math.abs(box.width/box.height - img.naturalWidth/img.naturalHeight) < .05
      })
      assert(valid, 'Scan dimensions')
      assert.equal(await scan.getAttribute('alt'), title)
      const sides = p.locator('dialog[open] summary[data-preview]')
      assert.equal(await sides.count(), card.faces.length)
      if (card.faces.length) assert.deepEqual(
        await sides.allTextContents(),
        [card, ...card.faces].map(face => face.title).filter(name => name !== title)
      )
      await press(p.getByRole('button', { name: 'Close', exact: true }))
      assert.equal((await sent()).length, 0, 'Inspection spent a move')
    }
    async function exercise(g, target) {
      const step = follow(g, target)
      if (!step) {
        assert(!['ice', 'agenda', 'asset', 'upgrade'].includes(target.card.type), 'Missing rez or score')
        return ''
      }
      const {view, action, path} = step
      await render(view)
      // The synthetic jump from install to the next turn can put a rez
      // control under the finger within Android's double-tap interval.
      if (touch && path === 'rez') await p.waitForTimeout(520)
      if (action && target.host) {
        // Ice-hosted breakers use the encounter panel. They have no rig slot.
        await press(p.locator('.commands [data-action="' + action.key + '"]'))
      } else if (action) {
        const card = p.locator('.face[data-uid="' + target.uid + '"]')
        const shortcut = await card.getAttribute('data-action')
        if (shortcut === action.key) await press(card)
        else {
          if (shortcut) {
            if (!touch) await card.hover()
            await press(card.locator('..').locator('.peek'))
          } else await press(card)
          await press(p.locator('.commands [data-action="' + action.key + '"]'))
        }
      } else {
        // A picker in the top layer makes the board inert. Prefer choosing
        // a card over declining the effect when both buttons are available.
        const zone = await p.locator('dialog[open]').count() ? 'dialog[open]' : '.table'
        const commit = p.locator(zone + ' [data-commit-picks]:visible:enabled')
        if (view.pickGroup && view.pickProgress.limit > 1) {
          // Optional and required groups can be edited until confirmation.
          const buttons = p.locator(zone + ' [data-action]:enabled:visible:not([aria-pressed=true])')
          for (let i = 0; !await commit.count() && i < view.pickProgress.limit; i++) {
            await press(buttons.first())
          }
          await press(commit.first())
        } else {
          await press(p.locator(zone + ' [data-action]:enabled:visible').first())
        }
      }
      const moves = await sent()
      assert.equal(moves.length, 1, 'Expected one ' + path)
      assert(action ? moves[0].key === action.key : view.actions.some(a => a.key === moves[0].key))
      g.apply(view.side, moves[0].key, moves[0].plan)
      return path
    }
    for (const card of pool) {
      const { id, side, type } = card
      try {
        const { g, view, target, choices } = deal(id)
        const identity = type === 'identity'
        assert(identity || choices.length, 'Missing play')
        await render(view)
        const face = p.locator((identity ? '.ident' : '.hand .face') + '[data-uid="' + target.uid + '"]')
        if (identity) await press(face)
        else {
          if (!touch) await face.hover()
          await press(face.locator('..').locator('.peek'))
        }
        await inspect(card, card.title)
        let route = 'identity', extra = ''
        if (!identity || choices.length) {
          if (!identity) {
            await press(p.getByRole('button', { name: 'Back', exact: true }))
            await press(face)
            route = 'direct'
          }
          if (!(await sent()).length) {
            const choice = choices.find(a => a.server === 'new') ?? choices[0]
            const control = p.locator('[data-action="' + choice.key + '"]:visible').first()
            await press(control)
            route = choice.server ? 'server' : 'menu'
          }
          const moves = await sent()
          assert.equal(moves.length, 1, 'Expected exactly one command')
          const {key, plan} = moves[0]
          assert(choices.some(a => a.key === key), 'Wrong card or action')
          g.apply(side, key, plan)
          extra = await exercise(g, target)
          if (card.subtypes.includes('icebreaker')) {
            if (extra === 'choice') extra += '+' + await exercise(g, target)
            assert(extra.endsWith('breaker'), 'No encounter action')
          }
        }
        for (const [index, alt] of card.faces.entries()) {
          const state = deal(id)
          state.target.marks.face = index + 1
          await render(state.g.project(side))
          await press(p.locator('.ident[data-uid="' + state.target.uid + '"]'))
          await inspect(card, alt.title)
        }
        assert.deepEqual(errors, [])
        console.log([id, width, route, extra].join(','))
      } catch(e) {
        console.error(id, width, errors.splice(0), e.message.slice(0,400))
        if (++failures >= 60) throw e
      }
    }
    await p.close()
  }))
} finally { await browser.close() }
if (failures) process.exitCode = 1
