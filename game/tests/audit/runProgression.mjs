// Replay the seat's actual decision sequence in one mounted table. The
// signed keys come from Match, including the transitions where the window
// closes and a different action could take the place of a pass.
import assert from 'node:assert/strict'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { decisionMessage } from '../../decisionLabels.ts'
import { privateBoard } from '../../server/model.ts'
import { deal, run } from '../matches/resourceBoard.ts'
import { locales, setLocale, tablePage, walkTableGroups } from './browserTable.mjs'
import { checkLayout } from './responsive.mjs'

const seats = ['runner', 'corp']
const windows = ['initiation', 'approach-ice', 'encounter-ice', 'movement', 'inward', 'approach-server']
function sequence(timing) {
  const g = deal(['cleaver'], ['malandragem'], {
    servers: [{ id: 'rd', ice: ['palisade', 'palisade'] }], corp: { credits: 20 },
  }, 'sure_gamble', 'send_a_message', { runner: 'arissana_rocha_nahu_street_artist' })
  if (timing === 'always') for (const seat of seats) for (const phase of windows)
    g.apply(seat, 'stop/' + phase + '/always')
  const frames = { runner: [], corp: [] }
  run(g, 'rd')
  while (g.run) {
    assert(frames.runner.length < 40, 'Run did not finish')
    const side = g.actingSeat, v = g.project(side)
    const pass = v.actions.find(a => a.kind === 'continue')
    const play = v.actions.find(a => a.dynamic === 'auto-pump-and-break' || a.kind === 'rez' || a.access === 'steal') ?? pass
    assert(play)
    // Derive the danger from the live instructions, independently of
    // the panel. A pass with one still unbroken must be a separate choice.
    const fires = side === 'runner' && v.window === 'encounter-ice' && g.run.subs.some(s => !s.fired && !s.broken)
    const ordinary = pass && !fires
    for (const seat of seats) frames[seat].push(structuredClone({
      view: privateBoard(seat === side ? v : g.project(seat), seat),
      ...(seat === side && { play, pass: ordinary && pass, danger: fires && pass,
        caption: pass && decisionMessage(v, pass) }),
    }))
    g.apply(side, play.key)
  }
  assert.equal(g.runner.scored[0]?.id, 'send_a_message')
  assert.equal(frames.corp.filter(f => f.play?.kind === 'rez').length, 2)
  assert.equal(frames.runner.filter(f => f.danger).length, 2)
  assert.equal(frames.runner.filter(f => f.view.actions.some(a => a.kind === 'jack-out')).length, 2)
  if (timing === 'smart') assert(frames.runner.some((f, i, list) => f.danger && list[i - 1].pass))
  for (const seat of seats) frames[seat].push({ view: privateBoard(g.project(seat), seat) })
  return frames
}

const runs = { smart: sequence('smart'), always: sequence('always') }

// Dispatch full pointer sequences at screen coordinates. detail=1 on every
// click models touch and replacement buttons that reset the click count.
async function walk({ touch, hand, timing, seat }) {
  document.documentElement.dataset.actionHand = hand
  let points, lastPass, stage, time = performance.now()
  const baseline = new Map(), inspected = new Set()
  const check = (ok, message) => { if (!ok) throw Error(stage + ': ' + message) }
  // Mount the match header and Menu as in play. The standalone Match
  // button can wrap when a hint appears and move the entire dock.
  const render = (view, id, revision) => window.show(view, id, revision, undefined, undefined, {})
  const tap = ([clientX, clientY], target = document.elementFromPoint(clientX, clientY), duringPress) => {
    const init = { clientX, clientY, pointerType: touch ? 'touch' : 'mouse', bubbles: true, cancelable: true }
    // Model a fixed burst. Rendering a new CJK font subset or a busy
    // host can otherwise put the repeat outside the double-tap interval.
    const send = event => {
      Object.defineProperty(event, 'timeStamp', { value: time += 25 })
      return target.dispatchEvent(event)
    }
    const down = send(new PointerEvent('pointerdown', init))
    if (duringPress) target = duringPress()
    send(new PointerEvent('pointerup', init))
    const click = window.flush(() => send(new MouseEvent('click', { ...init, detail: 1 })))
    return { down, click }
  }
  const style = getComputedStyle(document.documentElement)
  const safe = edge => parseFloat(style.getPropertyValue('--safe-' + edge)) || 0
  const panes = window.viewport?.segments ?? [{ top: 0, left: 0, right: innerWidth, bottom: innerHeight }]
  function fixed(name, element) {
    const r = element.getBoundingClientRect()
    check(r.width >= 24 && r.height >= 24 && panes.some(p => r.top >= p.top + safe('top') - 1 &&
      r.left >= p.left + safe('left') - 1 && r.right <= p.right - safe('right') + 1 &&
      r.bottom <= p.bottom - safe('bottom') + 1), name + ' out of bounds ' + JSON.stringify(r))
    const old = baseline.get(name)
    if (!old) baseline.set(name, r)
    else for (const k of ['x', 'y', 'width', 'height'])
      check(Math.abs(r[k] - old[k]) <= 1, name + ' ' + k + ' moved from ' + old[k] + ' to ' + r[k])
    return r
  }
  for (const [i, { view, play, pass, danger, caption }] of window.runs[timing][seat].entries()) {
    stage = [timing, seat, view.window ?? view.phase, i].join(' ')
    render(view, timing + seat, i + 1)
    if (!i) {
      // Force layout to start pending subset loads before taking the
      // baseline. A newly resized page may have a stale ready promise.
      document.body.getBoundingClientRect()
      if (document.fonts.status === 'loading') {
        let timeout
        try {
          await Promise.race([document.fonts.ready, new Promise((_, reject) => {
            timeout = setTimeout(() => reject(Error('fonts did not load')), 10000)
          })])
        } finally { clearTimeout(timeout) }
      }
    }
    const find = key => document.querySelector('.desk button[data-action="' + key + '"]')
    const buttons = document.querySelectorAll('.progressDock button, button[data-progress="ordinary"]')
    const button = buttons[0]
    // On short and square mats the Runner's access choice takes the
    // space of an unavailable Continue. A live pass must never disappear.
    const compactAccess = play?.access && !pass && ['--short-access', '--flat-square'].some(name =>
      getComputedStyle(document.querySelector('.desk')).getPropertyValue(name).trim() === 'yes')
    if (view.run) {
      check(buttons.length === 1 && button.closest('.progressDock'), 'missing or duplicate docked command')
      if (compactAccess) {
        check(!button.getClientRects().length, 'unavailable progress crowds the access choice')
        check(find(play.key)?.closest('.task[data-accessing]'), 'missing access choice')
      } else {
        const r = fixed('progress', button)
        check(button.scrollWidth <= button.clientWidth + 1 && button.scrollHeight <= button.clientHeight + 1, 'clipped destination')
        if (!points) {
          const fractions = [0.5, 0.2, 0.8]
          points = fractions.flatMap(x => fractions.map(y => [r.x + x * r.width, r.y + y * r.height]))
        }
        for (const point of points) {
          const hit = document.elementFromPoint(...point)
          check(button.contains(hit), 'old target at ' + point.join(',') + ' now hits ' + hit?.textContent?.slice(0, 70))
        }
      }
      for (const resource of ['credits', 'hand']) {
        const cell = document.querySelector('.runTotals [data-resource="' + resource + '"] .basicCell')
        check(cell?.matches(':disabled') && !cell.dataset.action, 'missing read-only ' + resource)
        check(fixed(resource, cell).top >= baseline.get('progress').bottom - 1, resource + ' must sit below progress')
      }
    }
    if (pass) {
      check(button.dataset.action === pass.key && button.dataset.progress === 'ordinary', 'wrong progress action')
      check(button.matches('.panelCommand:not(.primary, .warn)'), 'changing pass emphasis')
      const label = window.lang.text(window.lang.translate(caption))
      check(button.getAttribute('aria-label') === label, 'wrong destination: ' + label)
    }
    if (!pass && lastPass) {
      tap(points[0])
      check(!window.moved.length, 'repeat dispatched another command')
      // A browser can redirect a tap to Fire or to a choice that took
      // Continue's place. Both the press and click must be inert.
      const redirected = danger || (compactAccess && play)
      if (redirected) {
        const { down, click } = tap(points[0], find(redirected.key))
        check(!down && !click && !window.moved.length, 'redirected repeat reached ' + redirected.label)
      }
      lastPass = false
    }
    if (view.run && !pass) {
      check(button.matches('.unavailableAction[aria-disabled=true]:not(:disabled, [data-action], [data-shortcut-command])'),
        'disabled progress can send a command or cannot explain why')
      const label = window.lang.t(danger ? 'Continue past ice' : 'Continue run')
      check(button.getAttribute('aria-label') === label, 'wrong disabled destination: ' + label)
      const reason = danger ? 'Break the remaining subroutines or let them fire.'
        : play ? 'Resolve the current choice first.' : 'Waiting for your opponent'
      const described = document.getElementById(button.getAttribute('aria-describedby'))
      const tip = described?.closest('[role=tooltip]')
      check(tip && described.textContent === window.lang.t(reason), 'wrong explanation for ' + reason)
      if (compactAccess) {
        // The same spot can now be Steal. Finish the burst before the
        // deliberate choice, even though there's no tooltip to inspect.
        time += 500
      } else if (!inspected.has(reason)) {
        // A deliberate tap after the burst should explain the disabled
        // command, without changing the game or covering the next step.
        time += 500
        tap(points[0])
        check(tip.matches(':popover-open') && !window.moved.length, 'cannot inspect ' + reason)
        tip.hidePopover()
        inspected.add(reason)
        time += 500
      }
    }
    if (!play) continue
    for (const other of [danger, view.actions.find(a => a.kind === 'jack-out')].filter(Boolean)) {
      const action = find(other.key)
      check(action && !action.closest('.progressDock'), 'missing separate ' + other.label)
    }
    lastPass = play.key === pass?.key
    if (lastPass) tap(points[0])
    else {
      const action = find(play.key) ?? document.querySelector('button[data-action="' + play.key + '"]')
      check(action, 'missing ' + play.label)
      action.scrollIntoView({ block: 'nearest' })
      const r = action.getBoundingClientRect(), point = [r.x + r.width / 2, r.y + r.height / 2]
      check(action.contains(document.elementFromPoint(...point)), 'obscured ' + play.label)
      tap(point)
    }
    check(window.moved.length === 1 && window.moved[0].key === play.key &&
      !Object.keys(window.moved[0].plan).length, 'expected just ' + play.label)
  }
  if (timing === 'smart' && seat === 'runner') {
    // A second device advances to another ordinary pass while the first
    // finger is still down. Reusing this button must not submit its new key.
    stage = 'held pass'
    const frames = window.runs[timing][seat]
    const next = frames.findIndex((f, i) => f.pass && frames[i - 1]?.pass)
    const show = i => {
      render(frames[i].view, 'held', i)
      return document.querySelector('button[data-progress="ordinary"]')
    }
    const { down, click } = tap(points[0], show(next - 1), () => show(next))
    check(down && !click && !window.moved.length, 'held press advanced a new decision')

    // The other player can hand back priority while we're reading the
    // disabled reason. Tapping again to close it must not pass priority.
    stage = 'disabled to active'
    const active = frames.findIndex((f, i) => i > 0 && f.pass && !frames[i - 1].play)
    render(frames[active - 1].view, 'waiting', active)
    tap(points[0])
    check(document.querySelector('.progressDock [role=tooltip]:popover-open'), 'missing waiting tooltip')
    render(frames[active].view, 'waiting', active + 1)
    tap(points[0])
    check(!window.moved.length, 'tooltip repeat passed a new decision')
    time += 500
    tap(points[0])
    check(window.moved.length === 1 && window.moved[0].key === frames[active].pass.key, 'could not pass after reading help')
  }
}

let count = 0
const failures = []
async function checkProfiles(profiles, languages) {
  const profile = profiles[0]
  const { p, touch, errors } = await tablePage(...profile.layout.slice(0, 2), false, profile)
  try {
    await p.evaluate(runs => { window.runs = runs }, runs)
    for (const locale of languages) {
      await setLocale(p, locale)
      for (const { layout, label, mixedPrimary } of profiles) {
        try {
          if (profiles.length > 1) {
            const [width, height] = layout
            await p.setViewportSize({ width, height })
            await checkLayout(p, layout)
          }
          for (const timing of Object.keys(runs)) for (const seat of seats)
            await p.evaluate(walk, { touch: touch || mixedPrimary === 'touch', timing, seat,
              hand: timing === 'always' ? 'left' : 'right' })
          assert.deepEqual(errors, [])
          count++
        } catch (error) {
          const path = join(tmpdir(), 'progress-' + label + '-' + locale + '.png')
          const failure = label + ' ' + locale + ' ' + error.message.split('\n')[0]
          failures.push(failure)
          console.error(failure, path)
          await p.screenshot({ path })
          if (failures.length >= 10) throw error
        }
      }
      if (profiles.length > 1) console.log(profile.engine, locale, profiles.length, 'sizes checked')
    }
  } finally {
    await p.close()
  }
}
await walkTableGroups('Run progression', async profiles => {
  // Reuse a page for small batches. Keeping it across thousands of
  // projections and resizes can stall a renderer on low-memory machines.
  const size = Math.max(1, Math.floor(50 / profiles.length))
  for (let i = 0; i < locales.length; i += size)
    await checkProfiles(profiles, locales.slice(i, i + size))
})
assert.deepEqual(failures, [])
console.log(count, 'layout and language pairs passed for both seats in Smart and Always pause')
