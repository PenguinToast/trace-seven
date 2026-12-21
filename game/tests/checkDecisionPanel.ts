import assert from 'node:assert/strict'
import { register } from 'node:module'
import { createElement as h } from 'react'
import { renderToStaticMarkup } from 'react-dom/server'
import { cards } from '../catalog.ts'
import { privateBoard } from '../server/model.ts'
import { splitOffers } from '../ui/table/splitOffers.ts'
import type { Match } from '../engine.ts'
import type { Action } from '../types.ts'
import type { TableProps } from '../ui/table/useTableControls.ts'
import { add, agenda, fixture, identity, install, live, scored, start, step } from './rulings/corpRulingsHelpers.ts'

register('./audit/tsx.mjs', import.meta.url)
// The browser build adds bold/italic spans to printed rules.
Object.assign(globalThis, { CARD_EMPHASIS: {} })
const { MotionPreferences } = await import('../ui/motionPreferences.tsx')
const { TablePreferencesProvider } = await import('../ui/table/TablePreferences.tsx')
const { useTableControls } = await import('../ui/table/useTableControls.ts')
const { useTableShortcuts } = await import('../ui/table/useTableShortcuts.ts')
const { useChangeFeedback } = await import('../ui/table/ChangeFeedback.tsx')
const { DecisionPanel } = await import('../ui/table/DecisionPanel.tsx')

function Panel({ match, select }: { match: TableProps; select?: number | string }) {
  const controls = useTableControls(match)
  const keyboard = useTableShortcuts(match, controls)
  const changes = useChangeFeedback(match, controls)
  // Enter the same local state as selecting a hand card or numbered row.
  if (typeof select === 'string' && !controls.board.chosen) {
    const { v } = controls.board
    controls.board.select(v[v.side].hand.find(f => f.uid === select)!)
  }
  if (typeof select === 'number' && !controls.board.breaks.picked.includes(select)) controls.board.breaks.toggle(select)
  return h(DecisionPanel, { match, controls, keyboard, changes })
}

type Role = 'ability' | 'primary' | 'plain' | 'warn'

// The engine can also offer cards on the board or in More options. Specify
// which keys belong in the panel independently of the UI's routing helpers.
function check(g: Match, name: string, role: (a: Action) => Role | undefined,
  { shortcut, select }: { shortcut?: 'approach' | 'keep' | 'plan'; select?: number | string } = {}) {
  const side = g.actingSeat
  const view = privateBoard(g.project(side), side)
  const brief = { id: name, title: name, side, revision: 0, branch: 0, at: 0, shared: false, share: false, rematch: false }
  const match = { snap: { view, brief, undo: false }, command: async () => {}, result: null }
  const panel = h(Panel, { match, select })
  const html = renderToStaticMarkup(h(MotionPreferences, { children: h(TablePreferencesProvider, { children: panel }) }))
  // React escapes attribute values and buttons don't nest.
  const buttons: Record<string, string>[] = [...html.matchAll(/<button\b([^>]*)>(.*?)<\/button>/gs)].map(([, tag, body]) => ({
    ...Object.fromEntries([...tag.matchAll(/([\w-]+)="([^"]*)"/g)].map(([, key, value]) => [key, value])), body,
  }))
  const actions = buttons.filter(b => b['data-action'])
  const expected = view.actions.filter(role)
  assert.ok(expected.length, name)
  assert.deepEqual(actions.map(b => b['data-action']).sort(), expected.map(a => a.key).sort(), name)
  // One free progression target stands apart from explicit answers and
  // pass shortcuts. Firing a live subroutine must never inherit its key.
  const advance = expected.filter(a => a.kind === 'continue' && role(a) !== 'warn')
  const dock = html.match(/<fieldset\b[^>]*\bprogressDock\b[^>]*>(.*?)<\/fieldset>/s)?.[1]
  assert.equal(!!dock, !!advance.length || !!view.run, name)
  if (dock) {
    assert.equal(dock.match(/<button\b/g)?.length, 1, name)
    if (advance.length) {
      assert.equal(advance.length, 1, name)
      assert.ok(dock.includes('data-progress="ordinary"'), name)
    } else {
      assert.match(dock, /aria-disabled="true"/, name)
      assert.match(dock, /aria-describedby=/, name)
      assert.doesNotMatch(dock, /data-action=|data-shortcut=/, name)
    }
  }
  const triggers = expected.filter(a => a.trigger)
  if (triggers.length > 1) {
    assert.equal(view.reaction?.order?.cards.length, triggers.length, name)
    assert.equal(buttons.filter(b => b.class === 'triggerNumber').length, triggers.length, name)
    assert.deepEqual(actions.filter(b => b.class.includes('resolveTrigger')).map(b => b['data-action']).sort(),
      triggers.map(a => a.key).sort(), name)
  }
  for (const a of expected) {
    const b = actions.find(b => b['data-action'] === a.key)!
    const label = name + ' · ' + a.label
    const classes = new Set(b.class?.split(' '))
    const kind = role(a)
    assert.equal(b['data-progress'], a.kind !== 'continue' ? undefined : kind === 'warn' ? 'fire' : 'ordinary', label)
    if (a.kind === 'continue') assert.equal(b['data-shortcut'], kind === 'warn' ? 'fire' : 'pass', label)
    else assert.notEqual(b['data-shortcut'], 'pass', label)
    assert.equal(b.style, undefined, label)
    const allowed = kind === 'ability' ? ['abilityUse', 'breakConfirm', 'resolveTrigger', 'runAbility']
      : ['panelCommand', 'primary', 'warn', 'leaveDamage', 'splitGroup']
    for (const c of classes) assert.ok(allowed.includes(c), label + ' unexpected class: ' + c)
    assert.equal(classes.has('abilityUse'), kind === 'ability', label)
    assert.equal(classes.has('panelCommand'), kind !== 'ability', label)
    assert.equal(classes.has('warn'), kind === 'warn', label)
    assert.equal(classes.has('primary'), kind === 'primary', label)
    if (kind === 'ability') {
      // A group may share an inspector. Inspection must never play the card.
      const source = a.accessSource ?? a.id ?? view[side].hand.find(f => f.uid === a.card)?.id ?? view.focus?.id
      assert.ok(source && cards[source].art, label + ' needs a card source')
      assert.equal(b['data-preview'], cards[source].art, label)
      assert.ok(buttons.some(i => i['data-preview'] === b['data-preview'] &&
        i['aria-haspopup'] === 'dialog' && !i['data-action']), label + ' needs separate inspection')
    }
  }
  const shortcuts = buttons.filter(b => b['data-shortcut-command'])
  assert.deepEqual(shortcuts.map(b => b['data-shortcut-command']), shortcut ? [shortcut] : [], name)
  for (const b of shortcuts) {
    assert.equal(b.style, undefined, name)
    assert.equal(b.class, shortcut === 'approach' ? 'panelCommand passOnApproach' : 'panelCommand', name)
    assert.ok(b['aria-keyshortcuts'] && b['aria-describedby'], name + ' needs key binding and help')
  }
  return buttons
}

const keep = (g: Match) => { step(g, 'keep'); step(g, 'keep') }
const rd = (g: Match) => g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)

// One counter enables a break. The next counter exhausts the tool.
// Neither change should replace the tool with a different command.
{
  const g = fixture()
  g.active = 'runner'
  live(g, 'palisade', 'rd')
  const tool = install(g, 'leech')
  const breaker = install(g, 'rising_tide')
  tool.counters.virus = 2
  start(g)
  g.runner.credits = 1
  rd(g)
  for (const counters of [2, 1, 0]) {
    const buttons = check(g, 'Lower ice strength', a => a.kind === 'continue' ? 'warn'
      : a.card === tool.uid || a.dynamic === 'auto-pump-and-break' ? 'ability' : undefined)
    const uses = buttons.filter(b => b.class?.split(' ').includes('abilityUse'))
    assert.equal(uses.length, 2)
    for (const [i, copy] of [breaker, tool].entries()) {
      const button = uses[i]
      assert.ok(button.body.includes(cards[copy.id].title))
      if (counters === (i ? 0 : 2)) {
        assert.equal(button['aria-disabled'], 'true')
        assert.ok(button['aria-describedby'] && !button['data-action'])
      } else assert.ok(button['data-action'])
    }
    assert.equal(buttons.filter(b => b.class?.includes('subExplain')).length, 1)
    if (counters) g.apply('runner', uses[1]['data-action'])
  }
}

// A card with two legal modes no longer has a direct board tap.
// Both labelled buttons must still be playable in the panel.
{
  const g = fixture()
  g.active = 'runner'
  live(g, 'whitespace', 'rd')
  const cash = install(g, 'coalescence'), tool = install(g, 'hyperbaric')
  start(g)
  cash.counters.power = 1
  g.runner.credits = 0
  rd(g)
  const modes = () => check(g, 'Fund two abilities', a => a.kind === 'continue' ? 'warn'
    : a.card === cash.uid || a.card === tool.uid && (a.dynamic === 'auto-pump-and-break' || a.dynamic === 'pump')
      ? 'ability' : undefined).filter(b => b.class?.split(' ').includes('abilityUse'))
  const before = modes()
  step(g, 'ability', cash)
  const after = modes()
  assert.equal(before.length, 3)
  assert.deepEqual(after.map(b => b['aria-disabled'] === 'true'), before.map(b => !!b['data-action']))
  assert.equal(after.filter(b => b['data-action']).length, 2)
}

{
  const g = fixture()
  start(g)
  const pulse = agenda(g, 'reboot_psychomagnetic_pulse')
  step(g, 'credit')
  step(g, 'score', pulse)
  const v = privateBoard(g.project('corp'), 'corp')
  const buttons = check(g, 'Split effects', a => a.splitMask === 3 ? 'primary' : undefined)
  assert.equal(buttons.filter(b => b['data-effect'] && !b['data-action']).length, 4)
  assert.ok(buttons.some(b => b['aria-haspopup'] === 'dialog' && !b['data-action'] &&
    b['data-preview'] === cards[pulse.id].art))
  const menu = splitOffers(v, v.actions.slice().reverse())!
  assert.ok(menu.choice)
  for (const action of v.actions) {
    const mask = action.splitMask!
    assert.deepEqual(menu.choice(mask), { action, reversed: false })
    assert.deepEqual(menu.choice(15 ^ mask), { action, reversed: true })
  }
  assert.equal(menu.choice(0), undefined)
  assert.equal(menu.choice(15), undefined)
  assert.equal(splitOffers(v, v.actions.slice(1)), undefined)
  assert.equal(splitOffers({ ...v, splitEffects: undefined }, v.actions), undefined)

  const reversed = menu.choice(4)!
  g.apply('corp', reversed.action.key, { reverseGroups: true })
  const runner = privateBoard(g.project('runner'), 'runner')
  const groups = splitOffers(runner, runner.actions.slice().reverse())?.groups
  assert.ok(groups)
  assert.equal(groups.A.splitMask, 4)
  assert.equal(groups.B.splitMask, 11)
  const answers = check(g, 'Choose effect group', () => 'plain')
  for (const [group, action] of Object.entries(groups)) {
    const button = answers.find(b => b['data-action'] === action.key)!
    assert.equal(button['data-group'], group)
    const indices = [...button.body.matchAll(/data-effect="(\d+)"/g)].map(m => Number(m[1]))
    assert.deepEqual(indices, group === 'A' ? [2] : [0, 1, 3])
  }
  assert.ok(answers.some(b => b['aria-haspopup'] === 'dialog' && !b['data-action'] &&
    b['data-preview'] === cards[pulse.id].art))
  assert.equal(splitOffers({ ...runner, splitGroupA: 0 }, runner.actions), undefined)
  assert.equal(splitOffers(runner, [groups.A, groups.A]), undefined)
}

{
  const g = fixture()
  install(g, 'nico_campaign', 'new')
  g.apply('corp', 'stop/response/always')
  keep(g)
  const pass = (a: Action) => a.kind === 'continue' ? 'plain' as const : undefined
  check(g, 'Start turn', pass, { shortcut: 'keep' })
  step(g, 'continue')
  check(g, 'Pass priority', pass, { shortcut: 'plan' })
}

{
  const g = fixture()
  g.active = 'runner'
  start(g)
  g.corp.credits = g.runner.credits = 20
  const arissana = identity(g, 'arissana_rocha_nahu_street_artist')
  add(g, 'rising_tide')
  install(g, 'cleaver')
  install(g, 'palisade', 'rd')
  live(g, 'palisade', 'rd')
  scored(g, 'project_yagi_uda', 1)
  add(g, 'diviner')
  step(g, 'credit')
  rd(g)
  check(g, 'Approach outer ice', a => a.kind === 'continue' ? 'plain' : a.card === arissana.uid ? 'ability' : undefined)
  step(g, 'continue')
  step(g, 'continue')
  for (const select of [undefined, 0]) {
    const buttons = check(g, 'Encounter outer ice', a => a.kind === 'continue' ? 'warn'
      : (select == null ? a.card === arissana.uid || a.dynamic === 'auto-pump-and-break' : a.breakQuote) ? 'ability' : undefined, { select })
    if (select != null) {
      // A pending selection forbids other abilities. Explain why without
      // leaving a dispatchable command or shortcut on the button.
      const blocked = buttons.find(b => b['aria-disabled'] === 'true' && b['aria-label']?.includes('Arissana'))!
      assert.ok(blocked?.['aria-describedby'] && blocked.popoverTarget)
      assert.equal(blocked['data-action'], undefined)
      assert.equal(blocked['aria-keyshortcuts'], undefined)
    }
    const row = buttons.find(b => b['data-sub'] === '0')!
    assert.equal(row['aria-pressed'], String(select != null))
    assert.equal(row.disabled, undefined)
    assert.match(buttons.find(b => b.class?.includes('breakConfirm'))!.body, /1₡/)
  }
  step(g, 'dynamic-ability')
  check(g, 'Approach & pass', a => a.kind === 'continue' ? 'plain' : a.kind === 'jack-out' ? 'warn' : undefined, { shortcut: 'approach' })
  g.apply('runner', g.project('runner').actions.find(a => a.passOnApproach)!.key, { passOnApproach: true })
  check(g, 'Rez & pass', a => a.kind === 'ability' ? 'ability' : 'plain', { shortcut: 'approach' })
}

{
  const g = fixture()
  g.active = 'runner'
  live(g, 'lionsmane', 'rd')
  start(g)
  rd(g)
  step(g, 'continue')
  g.apply('runner', g.project('runner').actions.find(a => a.mode === 'pay')!.key)
  // Accepting damage is labelled Continue run. Neither W nor the
  // ordinary pass target may answer this card's question.
  check(g, 'Lionsmane jack-out choice', a => a.pickPurpose === 'jackOut' ? 'plain' : undefined)
}

{
  const g = fixture()
  g.active = 'runner'
  live(g, 'tithe', 'rd')
  for (let i = 0; i < 3; i++) install(g, 'carmen')
  start(g)
  rd(g)
  // A shared verb must leave each copy's price on the actual button.
  for (const select of [undefined, 0]) {
    const full = select === undefined
    const buttons = check(g, 'Select a Tithe subroutine', a => a.kind === 'continue' ? 'warn'
      : (full ? a.dynamic === 'auto-pump-and-break' : a.breakQuote) ? 'ability' : undefined, { select })
    const rows = buttons.filter(b => 'data-sub' in b)
    assert.deepEqual(rows.map(b => b['aria-pressed']), [String(!full), 'false'])
    const breaks = buttons.filter(b => 'data-shared-break' in b)
    assert.equal(breaks.length, 3)
    for (const [i, b] of breaks.entries()) {
      assert.ok(b['aria-label'].includes('#' + (i + 1)))
      assert.match(b.body, /class="abilityPrice"/)
      assert.equal(b.body.match(/\d+₡/)?.[0], full ? '2₡' : '1₡')
    }
  }
}

{
  const g = fixture()
  g.active = 'runner'
  install(g, 'conduit')
  install(g, 'carnivore')
  add(g, 'hedge_fund', 'deck')
  start(g)
  rd(g)
  step(g, 'continue')
  check(g, 'Trash with Carnivore or leave', a => a.accessSource ? 'ability' : 'plain')
  g.apply('runner', g.project('runner').actions.find(a => a.access === 'leave')!.key)
  check(g, 'Conduit confirmation', () => 'ability')
}

{
  const g = fixture()
  g.active = 'runner'
  start(g)
  add(g, 'bellona', 'deck')
  g.runner.credits = 4
  rd(g)
  step(g, 'continue')
  const buttons = check(g, 'Blocked R&D steal', a => a.access === 'leave' ? 'primary' : undefined)
  const steal = buttons.find(b => b['aria-disabled'] === 'true' && b['aria-label']?.startsWith('Steal'))
  assert.ok(steal?.class.includes('unavailableAction') && steal['aria-describedby'] && !steal['data-action'])
}

{
  const g = fixture()
  g.active = 'runner'
  install(g, 'malandragem')
  install(g, 'malandragem')
  live(g, 'palisade', 'rd')
  start(g)
  rd(g)
  check(g, 'Bypass or skip both copies', () => 'ability')
}

{
  const g = fixture()
  g.runner.tags = 1
  const card = add(g, 'predictive_planogram')
  start(g)
  step(g, 'play', card)
  check(g, 'Both effects', a => a.mode === 'draw-gain' || a.mode === 'gain-draw' ? 'ability' : undefined)
}

{
  const g = fixture()
  live(g, 'nico_campaign')
  live(g, 'nico_campaign').counters.credit = 3
  live(g, 'nico_campaign')
  live(g, 'clearinghouse').counters.advancement = 1
  keep(g)
  check(g, 'Mixed payouts', () => 'ability')
}

{
  const g = fixture()
  live(g, 'vera_ivanovna_shuyskaya')
  const office = agenda(g, 'offworld_office')
  start(g)
  step(g, 'score', office)
  const buttons = check(g, 'Agenda scored', a => a.trigger === 'score' ? 'ability' : undefined)
  assert.equal(buttons.filter(b => b['data-action']).length, 2)
}

{
  const g = fixture()
  g.active = 'runner'
  install(g, 'airbladex_jsrf_ed')
  live(g, 'prana_condenser')
  live(g, 'diviner', 'rd')
  start(g)
  rd(g)
  step(g, 'continue')
  check(g, 'Prevent or take damage', a => a.mode === 0 ? 'plain' : 'ability')
  g.apply('runner', g.project('runner').actions.find(a => a.mode === 0)!.key)
  check(g, 'Prevent for a gain or leave damage', a => a.answer ? 'ability' : 'plain')
}

{
  const g = fixture()
  install(g, 'urtica_cipher', 'new')
  const selected = add(g, 'slash_and_burn_agriculture')
  const other = add(g, selected.id)
  start(g)
  const buttons = check(g, 'Expend agenda from HQ',
    a => a.card === selected.uid && a.kind === 'expend' ? 'ability' : undefined, { select: selected.uid })
  g.apply('corp', buttons.find(b => b['data-kind'] === 'expend')!['data-action'])
  assert.equal(selected.zone, 'discard')
  assert.equal(other.zone, 'hand')
}

console.log('Checked rendered decision keys, inspection, warnings and pass shortcuts.')
