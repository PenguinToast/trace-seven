import assert from 'node:assert/strict'
import { renderDecision } from './audit/decisionPanel.ts'
import { cards } from '../catalog.ts'
import { splitOffers } from '../ui/table/splitOffers.ts'
import type { Action, Face, Player, Side, View } from '../types.ts'

type Role = 'ability' | 'primary' | 'plain' | 'warn'

// The engine can also offer cards on the board or in More options. Specify
// which keys belong in the panel independently of the UI's routing helpers.
function check(view: View, name: string, role: (a: Action) => Role | undefined,
  { shortcut, select }: { shortcut?: 'approach' | 'keep' | 'plan'; select?: number | string } = {}) {
  const { side } = view
  const html = renderDecision(view, name, select)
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

// Synthetic decisions stop at the public View boundary. Keep distractors
// such as secondary modes and duplicate copies so a routing error is visible.
function player(id: string): Player {
  return { identity: { id, uid: id }, hand: [], scored: [], discard: [], other: [],
    credits: 5, clicks: 3, deck: 20, points: 0, goal: 7, handSize: 5 }
}
function board(side: Side, actions: Action[], fields: Partial<View> = {}): View {
  return { side, active: side, decision: side, phase: 'choice', turn: 1, log: [], rig: [],
    corp: player('the_syndicate_profit_over_principle'), runner: player('the_catalyst_convention_breaker'),
    servers: [{ id: 'rd', label: 'R&D', ice: [], root: [] }], actions, ...fields }
}

const face = (id: string, uid = id) => ({ id, uid })
const move = (key: string, kind: string, label: string, fields: Partial<Action> = {}): Action =>
  ({ key, kind, label, ...fields })
const choice = (key: string, label: string, fields: Partial<Action> = {}) => move(key, 'choice', label, fields)
const fire = move('fire', 'continue', 'Resolve remaining subroutines')
const credit = (amount: number) => ({ key: '{0}₡', args: { 0: amount } })
const sub = (label: string) => ({ label, fired: false, broken: false })
const endRun = { ...sub('End the run.'), subEffect: { end: 'run' as const } }

function encounter(ice: Face, rig: Face[], actions: Action[]) {
  return board('runner', [...actions, fire], {
    phase: 'encounter-ice', window: 'encounter-ice', pause: { reason: 'board' }, rig,
    run: { phase: 'encounter-ice', server: 'rd', position: 1, ice: ice.uid },
    servers: [{ id: 'rd', label: 'R&D', ice: [{ ...ice, rezzed: true }], root: [] }],
  })
}

const breakTerms = { effect: { key: 'Break {0}', args: { 0: 1 } }, cost: credit(1) }
function breaks({ id, uid: card }: ReturnType<typeof face>, eligible: number[], full: number, per = 1) {
  return [
    move(card + '-full', 'dynamic-ability', 'Fully break', { id, card, dynamic: 'auto-pump-and-break', creditCost: full }),
    move(card + '-row', 'ability', 'Break', { id, card, creditCost: 1, fullBreakActivation: true,
      breakCount: per, secondary: per > 1, terms: { ...breakTerms, effect: { key: 'Break {0}', args: { 0: per } } },
      breakQuote: { ice: 'ice', eligible, boost: 0, price: 1, per, max: eligible.length } }),
  ]
}
function pump({ id, uid: card }: ReturnType<typeof face>, amount: number, cost: number) {
  return move(card + '-pump', 'ability', '+' + amount + ' strength', { id, card, dynamic: 'pump',
    creditCost: cost, secondary: true, terms: { effect: { key: '+{0} strength', args: { 0: amount } }, cost: credit(cost) } })
}

// One counter enables a break. The next counter exhausts the tool.
// Neither change should replace the tool with a different command.
{
  const tool = face('leech'), breaker = face('rising_tide')
  const terms: NonNullable<Action['terms']> = { effect: { key: 'This ice gets −{0} strength this encounter', args: { 0: 1 } },
    cue: 'weaken', cost: { key: '{n} virus counter', args: { n: 1 } } }
  const weaken = move('weaken', 'ability', 'Weaken', { id: tool.id, card: tool.uid, terms,
    pickVerb: 'Weaken', quickAbility: { repeat: true, spend: { type: 'virus', count: 1 } } })
  for (const counters of [2, 1, 0]) {
    const v = encounter({ ...face('palisade', 'ice'), strength: counters, subs: [endRun], iceTypes: ['barrier'] },
      [{ ...tool, counters: { virus: counters } }, { ...breaker, strength: 1 }],
      [...(counters ? [weaken] : []), ...(counters < 2 ? breaks(breaker, [0], 1) : []), pump(breaker, 1, 1)])
    v.runner.credits = 1
    if (counters === 2) v.unavailable = { [breaker.uid]: [{ kind: 'break', encounterBreak: 'ice',
      terms: breakTerms, reason: { key: 'Requires strength {0}.', args: { 0: 2 } } }] }
    if (!counters) v.unavailable = { [tool.uid]: [{ encounterAbility: 'ice', terms,
      reason: { key: 'Requires {0} on this card.', args: { 0: terms.cost! } } }] }
    const buttons = check(v, 'Lower ice strength', a => a.kind === 'continue' ? 'warn'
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
    if (counters) assert.equal(uses[1]['data-action'], weaken.key)
  }
}

// A card with two legal modes no longer has a direct board tap.
// Both labelled buttons must still be playable in the panel.
{
  const cash = face('coalescence'), tool = face('hyperbaric')
  const gain = move('gain', 'ability', 'Gain 2₡', { id: cash.id, card: cash.uid,
    quickAbility: { repeat: true, spend: { type: 'power', count: 1 } },
    terms: { effect: { key: 'Gain {0}₡', args: { 0: 2 } }, creditGain: true, cost: { key: '{n} power counter', args: { n: 1 } } } })
  const charge = move('charge', 'ability', '+1 power', { id: tool.id, card: tool.uid, creditCost: 2, dynamic: 'pump',
    quickAbility: { repeat: true }, secondary: true, terms: { effect: { key: 'Add 1 power counter' }, cost: credit(2),
      cue: 'charge', stores: 'power', boardPrice: { credits: 2 } } })
  const modes = (funded: boolean) => {
    const v = encounter({ ...face('whitespace', 'ice'), strength: 0, iceTypes: ['code gate'],
      subs: [sub('The Runner loses 3[credit].'), sub('If the Runner has 6[credit] or less, end the run.')] },
    [{ ...cash, counters: { power: funded ? 0 : 1 } }, { ...tool, strength: 1, counters: { power: 1 } }],
    funded ? [charge, ...breaks(tool, [0, 1], 2)] : [gain])
    v.runner.credits = funded ? 2 : 0
    const short = (price: number) => ({ key: 'Requires {0}. You have {1} available.', args: { 0: credit(price), 1: credit(0) } })
    v.unavailable = funded
      ? { [cash.uid]: [{ encounterAbility: 'ice', terms: gain.terms!, reason: { key: 'Requires 1 power counter.' } }] }
      : { [tool.uid]: [{ kind: 'pump', encounterAbility: 'ice', terms: charge.terms!, reason: short(2) },
        { kind: 'break', encounterBreak: 'ice', terms: breakTerms, reason: short(1) }] }
    return check(v, 'Fund two abilities', a => a.kind === 'continue' ? 'warn'
      : a.card === cash.uid || a.card === tool.uid && (a.dynamic === 'auto-pump-and-break' || a.dynamic === 'pump')
        ? 'ability' : undefined).filter(b => b.class?.split(' ').includes('abilityUse'))
  }
  const before = modes(false), after = modes(true)
  assert.equal(before.length, 3)
  assert.deepEqual(after.map(b => b['aria-disabled'] === 'true'), before.map(b => !!b['data-action']))
  assert.equal(after.filter(b => b['data-action']).length, 2)
}

{
  const pulse = face('reboot_psychomagnetic_pulse')
  const splitEffects = ['Nothing to trash', '1 core damage', '2 net damage', '−2[click] next turn'].map(key => ({ key }))
  const source = { focus: pulse, reaction: { source: pulse.id }, splitEffects }
  const split = (splitMask: number) => choice('split-' + splitMask, 'Split effects', { splitMask })
  const v = board('corp', [1, 3, 5, 7, 9, 11, 13].map(split), source)
  const buttons = check(v, 'Split effects', a => a.splitMask === 3 ? 'primary' : undefined)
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
  assert.equal(reversed.action.splitMask, 11)
  assert.equal(reversed.reversed, true)
  const runner = board('runner', [split(4), split(11)], { ...source, active: 'corp', splitGroupA: 4 })
  const groups = splitOffers(runner, runner.actions.slice().reverse())?.groups
  assert.ok(groups)
  assert.equal(groups.A.splitMask, 4)
  assert.equal(groups.B.splitMask, 11)
  const answers = check(runner, 'Choose effect group', () => 'plain')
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
  const rez = move('rez', 'rez', 'Rez Nico Campaign', { id: 'nico_campaign', card: 'nico', creditCost: 2 })
  const priority = move('pass', 'continue', 'Pass priority')
  const v = board('corp', [rez, { ...priority, keepTurnPass: true }], { phase: 'start-window', window: 'start-window',
    stops: { response: 'always' }, servers: [{ id: 'remote1', label: 'Server 1', ice: [], root: [face('nico_campaign', 'nico')] }] })
  const pass = (a: Action) => a.kind === 'continue' ? 'plain' as const : undefined
  check(v, 'Start turn', pass, { shortcut: 'keep' })
  check({ ...v, actions: [rez, priority], phase: 'response', window: 'response',
    nextActions: [move('next/credit', 'credit', 'Gain 1 credit'), move('next/draw', 'draw', 'Draw 1 card')] },
  'Pass priority', pass, { shortcut: 'plan' })
}

{
  const arissana = face('arissana_rocha_nahu_street_artist'), breaker = face('cleaver')
  const inner = face('palisade', 'inner')
  const outer = { ...face('palisade', 'ice'), rezzed: true, strength: 2, subs: [endRun], iceTypes: ['barrier'] }
  const use = move('install', 'ability', 'Install a program during the run', { id: arissana.id, card: arissana.uid,
    terms: { effect: { key: 'Install a program from your grip' }, cost: { key: 'Install cost' }, cue: 'install' } })
  const boost = pump(breaker, 1, 2)
  const v = encounter(outer, [{ ...breaker, strength: 3 }], [use, ...breaks(breaker, [0], 1, 2), boost])
  v.runner.identity = arissana
  v.runner.identityAbility = { caption: 'Install a program', clickCost: 0 }
  v.runner.hand = [face('rising_tide')]
  v.runner.credits = 21
  v.servers[0].ice.unshift({ uid: inner.uid })
  const rd = { server: 'rd', position: 2, ice: outer.uid }
  v.run = { ...rd, phase: 'encounter-ice' }
  const approach: View = { ...v, phase: 'approach-ice', window: 'approach-ice', run: { ...rd, phase: 'approach-ice' },
    actions: [use, boost, move('pass', 'continue', 'Pass priority')] }
  check(approach, 'Approach outer ice', a => a.kind === 'continue' ? 'plain' : a.card === arissana.uid ? 'ability' : undefined)
  for (const select of [undefined, 0]) {
    const buttons = check(v, 'Encounter outer ice', a => a.kind === 'continue' ? 'warn'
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
  const movement: View = { ...v, phase: 'movement', window: undefined, pause: undefined, movementChoice: { state: 'open' },
    servers: [{ ...v.servers[0], ice: [{ uid: inner.uid }, { ...outer, subs: [{ ...endRun, broken: true }] }] }],
    run: { ...rd, phase: 'movement', traversal: { iceAhead: 1, reached: false } },
    actions: [move('pass', 'continue', 'Approach next ice', { passOnApproach: true }),
      move('exit', 'jack-out', 'Jack out'), use, { ...boost, secondary: false }] }
  check(movement, 'Approach & pass', a => a.kind === 'continue' ? 'plain' : a.kind === 'jack-out' ? 'warn' : undefined, { shortcut: 'approach' })
  const yagi = { ...face('project_yagi_uda'), counters: { agenda: 1 } }
  const rez = board('corp', [
    move('rez', 'rez', 'Rez Palisade', { id: inner.id, card: inner.uid, passOnApproach: true, creditCost: 3 }),
    move('swap', 'ability', 'Swap', { id: yagi.id, card: yagi.uid, pickVerb: 'Swap' }),
    move('pass', 'continue', 'Leave unrezzed'),
  ], { active: 'runner', phase: 'approach-ice', window: 'approach-ice', pause: { reason: 'board' },
    run: { ...rd, position: 1, ice: inner.uid, phase: 'approach-ice' },
    servers: [{ id: 'rd', label: 'R&D', ice: [inner, outer], root: [] }] })
  rez.corp.scored = [yagi]
  rez.corp.hand = [face('diviner')]
  check(rez, 'Rez & pass', a => a.kind === 'ability' ? 'ability' : 'plain', { shortcut: 'approach' })
}

{
  const focus = { ...face('lionsmane'), rezzed: true }
  const v = board('runner', [choice('exit', 'Yes', { answer: true, pickPurpose: 'jackOut' }),
    choice('stay', 'No', { answer: false, pickPurpose: 'jackOut' })], { focus, prompt: 'Jack out to avoid 2 net damage?',
    run: { server: 'rd', position: 1, ice: focus.uid, phase: 'encounter-ice' } })
  // Accepting damage is labelled Continue run. Neither W nor the
  // ordinary pass target may answer this card's question.
  check(v, 'Lionsmane jack-out choice', a => a.pickPurpose === 'jackOut' ? 'plain' : undefined)
}

{
  const copies = ['one', 'two', 'three'].map(uid => ({ ...face('carmen', uid), strength: 2 }))
  const v = encounter({ ...face('tithe', 'ice'), strength: 1, iceTypes: ['sentry'],
    subs: [sub('Do 1 net damage.'), sub('Gain 1[credit].')] }, copies,
  copies.flatMap(copy => [...breaks(copy, [0, 1], 2), pump(copy, 3, 2)]))
  // A shared verb must leave each copy's price on the actual button.
  for (const select of [undefined, 0]) {
    const full = select === undefined
    const buttons = check(v, 'Select a Tithe subroutine', a => a.kind === 'continue' ? 'warn'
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

function accessing(id: string, actions: Action[]) {
  return board('runner', [choice('leave', 'Leave card', { access: 'leave' }), ...actions], {
    phase: 'access', prompt: 'Access · ' + cards[id].title, focus: face(id, 'access'),
    accessing: { id, from: 'rd', index: 1, total: 1 }, run: { server: 'rd', position: 0, phase: 'breach' },
  })
}

{
  const conduit = face('conduit'), carnivore = face('carnivore')
  const v = accessing('hedge_fund', [choice('trash', 'Trash this + 2 from grip', {
    access: 'trash', accessSource: carnivore.id, accessUid: carnivore.uid, pickVerb: 'Trash this + 2 from grip' })])
  v.rig = [conduit, carnivore]
  v.runner.hand = [face('cleaver'), face('carmen')]
  check(v, 'Trash with Carnivore or leave', a => a.accessSource ? 'ability' : 'plain')
  check(board('runner', [choice('add', 'Yes', { answer: true }), choice('decline', 'No', { answer: false })], {
    rig: v.rig, focus: conduit, reaction: { source: conduit.id }, run: { server: 'rd', position: 0, phase: 'run-end' },
    prompt: 'Add a virus counter?' }), 'Conduit confirmation', () => 'ability')
}

{
  const v = accessing('bellona', [])
  v.runner.credits = 4
  v.unavailable = { access: [{ access: 'steal', terms: { effect: { key: 'Steal' }, cost: credit(5) },
    reason: { key: 'Can’t steal · need {0}₡ · {1}₡ available.', args: { 0: 5, 1: 4 } } }] }
  const buttons = check(v, 'Blocked R&D steal', a => a.access === 'leave' ? 'primary' : undefined)
  const steal = buttons.find(b => b['aria-disabled'] === 'true' && b['aria-label']?.startsWith('Steal'))
  assert.ok(steal?.class.includes('unavailableAction') && steal['aria-describedby'] && !steal['data-action'])
}

{
  const copies = ['one', 'two'].map(uid => ({ ...face('malandragem', uid), counters: { power: 2 } }))
  const v = board('runner', [choice('bypass', 'Spend 1 power counter', { mode: 'spend', pickPurpose: 'mode' }),
    choice('skip', 'Skip Malandragem this encounter', { mode: 'skip-encounter', id: 'malandragem' })], {
    rig: copies, focus: copies[0], prompt: 'Bypass Palisade?', reaction: { source: 'malandragem', pending: ['malandragem'] },
    run: { server: 'rd', phase: 'encounter-ice', ice: 'ice', position: 1 } })
  v.servers[0].ice = [{ ...face('palisade', 'ice'), rezzed: true, subs: [endRun] }]
  check(v, 'Bypass or skip both copies', () => 'ability')
}

{
  const modes = { gain: 'Gain 3₡', draw: 'Draw 3 cards', 'gain-draw': 'Gain 3₡, then draw 3 cards', 'draw-gain': 'Draw 3 cards, then gain 3₡' }
  const v = board('corp', Object.entries(modes).map(([mode, label]) => choice(mode, label, { mode, pickPurpose: 'mode' })),
    { focus: { ...face('predictive_planogram'), otherZone: 'resolving' }, prompt: 'Runner tagged. Choose one effect or both.' })
  v.runner.tags = 1
  check(v, 'Both effects', a => a.mode === 'draw-gain' || a.mode === 'gain-draw' ? 'ability' : undefined)
}

function ordering(trigger: string, sources: [string, string, number?][]) {
  const actions = sources.map(([id, triggerText, triggerIncome], i) =>
    choice('resolve-' + i, cards[id].title, { id, card: 'card-' + i, pickPurpose: 'order', trigger, triggerText, triggerIncome }))
  const cardsInOrder = actions.map(a => a.card!)
  const v = board('corp', actions, { prompt: 'Resolve which ability first?', reaction: {
    ordering: true, order: { cards: cardsInOrder, previous: false, added: [], changed: [], missing: 0 } } })
  for (const { id, card } of actions) {
    const copy = face(id!, card)
    if (id === 'offworld_office') v.corp.scored.push(copy)
    else v.servers.push({ id: 'remote' + v.servers.length, label: 'Server ' + v.servers.length,
      ice: [], root: [{ ...copy, rezzed: true }] })
  }
  return v
}

{
  const v = ordering('turnStart', [
    ['nico_campaign', 'Gain 3₡.', 3], ['nico_campaign', '+3₡ · Trash this card · Draw 1 card'],
    ['nico_campaign', 'Gain 3₡.', 3], ['clearinghouse', 'You may trash this to do 1 meat damage.'],
  ])
  check(v, 'Mixed payouts', () => 'ability')
}

{
  const v = ordering('score', [['offworld_office', 'Gain 7₡.'], ['vera_ivanovna_shuyskaya', 'You may reveal the grip and trash 1 card.']])
  const buttons = check(v, 'Agenda scored', a => a.trigger === 'score' ? 'ability' : undefined)
  assert.equal(buttons.filter(b => b['data-action']).length, 2)
}

{
  const hit: Partial<View> = { active: 'runner', incomingDamage: { type: 'net', amount: 1, prevented: 0, source: 'diviner' },
    run: { server: 'rd', phase: 'encounter-ice', position: 1, ice: 'diviner' } }
  const effect = { key: 'Prevent {0}', args: { 0: 1 } }
  const runner = board('runner', [choice('none', 'Spend none', { mode: 0, pickPurpose: 'preventDamage' }),
    choice('prevent', 'Prevent 1', { mode: 1, pickPurpose: 'preventDamage',
      terms: { effect, cost: { key: '{0} power', args: { 0: 1 } }, prevention: { amount: 1 } } })],
    { ...hit, focus: { ...face('airbladex_jsrf_ed'), counters: { power: 3 } }, prompt: '1 power per damage.' })
  check(runner, 'Prevent or take damage', a => a.mode === 0 ? 'plain' : 'ability')
  const corp = board('corp', [choice('prevent', 'Prevent 1', { answer: true,
    terms: { effect, prevention: { amount: 1, gain: { key: 'Gain 3₡ and add 1 power counter' } } } }),
    choice('decline', 'Decline', { answer: false })],
    { ...hit, focus: { ...face('prana_condenser'), rezzed: true }, prompt: 'Prevent 1 to gain 3₡ and add 1 power counter?' })
  check(corp, 'Prevent for a gain or leave damage', a => a.answer ? 'ability' : 'plain')
}

{
  const selected = face('slash_and_burn_agriculture', 'selected'), other = face(selected.id, 'other')
  const copies = [other, selected]
  const v = board('corp', copies.flatMap(({ id, uid: card }) => [
    move('expend-' + card, 'expend', 'Reveal and trash Slash and Burn Agriculture', { card }),
    move('replace-' + card, 'play', 'Install over Urtica Cipher', { id, card, server: 'remote1', replaces: ['Urtica Cipher'] }),
    move('new-' + card, 'play', 'Install in new remote', { id, card, server: 'new' }),
  ]), { phase: 'action', window: 'response' })
  v.corp.hand = copies
  v.servers.push({ id: 'remote1', label: 'Server 1', ice: [], root: [face('urtica_cipher')] })
  const buttons = check(v, 'Expend agenda from HQ',
    a => a.card === selected.uid && a.kind === 'expend' ? 'ability' : undefined, { select: selected.uid })
  const key = buttons.find(b => b['data-kind'] === 'expend')!['data-action']
  assert.equal(key, 'expend-selected')
  assert.equal(v.actions.find(a => a.key === key)?.card, selected.uid)
  assert.ok(!buttons.some(b => b['data-action'] === 'expend-other'))
}

console.log('Checked rendered decision keys, inspection, warnings and pass shortcuts.')
