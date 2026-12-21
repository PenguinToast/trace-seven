import assert from 'node:assert/strict'
import test from 'node:test'
import { Match } from '../../engine.ts'
import { findPuzzle } from '../../puzzles/index.ts'
import { puzzleDecks } from '../../puzzles/setup.ts'
import type { Puzzle, Slot } from '../../puzzles/types.ts'
import type { Action } from '../../types.ts'
import { actions, branches, move, ruleAt, save } from './driver.ts'
import { use } from './runnerTable.ts'

const deck = ['corroder', 'clone_chip', 'daily_casts', 'diesel', 'sure_gamble', 'easy_mark', 'mimic']
const corpDeck = ['hedge_fund', 'beanstalk_royalties', 'ice_wall', 'greenmail', 'tithe']
const withPower = (id: string) => ({ id, counters: { power: 3 } })

type Setup = {
  scenario?: string
  rig?: Slot[]
  hand?: string[]
  stack?: string[]
  ice?: Slot[]
  root?: Slot[]
  heap?: string[]
  tags?: number
  hq?: string[]
  rd?: string[]
  archives?: string[]
  scored?: string[]
  preceding?: boolean
  flags?: Record<string, number>
  runnerCredits?: number
  clicks?: number
}
function board(options: Setup) {
  const p: Puzzle = {
    ...findPuzzle('pressure-test')!,
    clicks: options.clicks ?? 4,
    turns: 3,
    intel: [],
    active: options.preceding ? 'corp' : 'runner',
    runner: {
      identity: 'the_professor_keeper_of_knowledge',
      credits: options.runnerCredits ?? 30,
      hand: options.hand ?? ['diesel', 'corroder', 'sure_gamble'],
      deck: options.stack ?? deck,
      tags: options.tags,
      discard: options.heap,
    },
    corp: {
      identity: 'weyland_consortium_built_to_last',
      credits: 30,
      hand: options.hq ?? ['hedge_fund'],
      deck: options.rd ?? corpDeck,
      discard: options.archives,
      scored: options.scored,
    },
    flags: options.flags,
    rig: options.rig,
    servers: [{ id: 'hq', ice: options.ice }, ...(options.root ? [{ id: 'remote1', root: options.root }] : [])],
  }
  const { corp, runner } = puzzleDecks(p)
  return new Match('hardware-choices', corp, runner, undefined, p, true)
}

type Command = (a: Action) => boolean
const run =
  (server = 'hq'): Command =>
  a =>
    a.kind === 'run' && a.server === server
const play =
  (id: string): Command =>
  a =>
    a.id === id && a.kind === 'play'
const installed = (g: Match, id: string) => g.rig.some(p => p.id === id)
const count = (g: Match, id: string, type: string) => g.rig.find(p => p.id === id)?.counters[type] ?? 0
const pass: Command = a => a.kind === 'continue'

// Fork the first occurrence of each hardware question on this path. A
// second prompt in a "choose up to" loop finishes the selection. Nested
// card questions use the same cold-restore comparison as the parent.
type Answers = Record<string, string>
function hardware(
  id: string,
  setup: Setup,
  entry: Command | Command[],
  check: (g: Match, answers: Answers) => void,
  preference?: Command,
) {
  test(id + ' ' + (setup.scenario ?? 'resumes each hardware decision'), () => {
    const g = board({ rig: [id], ...setup })
    const commands = Array.isArray(entry) ? entry : [entry]
    let reached = false
    function visit(g: Match, todo: Command[], picks: Answers, steps: number) {
      assert.ok(steps < 45, 'Unresolved ' + id)
      if (g.winner) return check(g, picks)
      const offers = actions(g)
      const next = todo.length && offers.find(todo[0])
      const { choice } = g.decisionState()
      if (next) return visit(move(g, next), todo.slice(1), picks, steps + 1)
      if (choice.choose === 'action') {
        assert.equal(todo.length, 0, id + ' missing command, offered ' + offers.map(o => o.label))
        check(g, picks)
        return
      }
      const rule = ruleAt(g)
      if (rule.startsWith(id + '/') && (choice.card || choice.choose === 'optional-reward') && !picks[choice.choose]) {
        const fork = save(g)
        reached = true
        let first = true
        for (const [category, action] of branches(g).answers) {
          const game = first ? g : fork()
          first = false
          visit(move(game, action), todo, { ...picks, [choice.choose]: category }, steps + 1)
        }
        return
      }
      const answer =
        (preference && offers.find(preference)) ||
        offers.find(pass) ||
        offers.find(a => a.mode === 'done' || a.mode === 'decline' || a.answer === false) ||
        offers[0]
      visit(move(g, answer), todo, picks, steps + 1)
    }
    visit(g, commands, {}, 0)
    assert.ok(reached, 'No hardware prompt for ' + id)
  })
}

hardware('bling', { hand: ['bookmark'] }, play('bookmark'), (g, a) =>
  assert.equal(g.runner.deck.length, deck.length - +(a['host-top-of-stack'] === 'yes')),
)
hardware('lilypad', {}, play('corroder'), (g, a) =>
  assert.equal(g.runner.hand.length, 2 + +(a['draw-on-install'] === 'yes')),
)
hardware('comet', { hand: ['sure_gamble', 'easy_mark'] }, play('sure_gamble'), (g, a) => {
  assert.equal(g.runner.clicks, 3)
  assert.equal(g.runner.credits, a['play-event'] === 'decline' ? 34 : 37)
})
hardware('patchwork', {}, play('corroder'), (g, a) =>
  assert.equal(g.runner.credits, a.discount === 'decline' ? 28 : 30),
)
hardware('deep_red', { ice: ['ice_wall'], hand: ['knight'] }, play('knight'), (g, a) =>
  assert.equal(!!g.rig.find(p => p.id === 'knight')!.host, a.host !== 'decline'),
)
hardware('gamedragon_pro', { rig: ['corroder'], hand: ['gamedragon_pro'] }, play('gamedragon_pro'), (g, a) =>
  assert.equal(!!g.rig.find(p => p.id === 'gamedragon_pro')!.host, a['icebreaker-host'] !== 'decline'),
)
hardware('monolith', { rig: [], hand: ['monolith', 'corroder'] }, play('monolith'), (g, a) =>
  assert.equal(installed(g, 'corroder'), a['install-program'] !== 'decline'),
)
hardware(
  'rabbit_hole',
  { rig: [], hand: ['rabbit_hole'], stack: ['rabbit_hole', ...deck] },
  play('rabbit_hole'),
  (g, a) => {
    const searched = a['search-copy'] === 'yes'
    const found = a['install-card'] === '#target'
    assert.equal(
      g.project('runner').events!.some(o => o.kind === 'shuffle'),
      searched,
    )
    assert.equal(g.rig.length, 1 + Number(found))
    assert.equal(g.runner.credits, found ? 26 : 28)
  },
)
hardware('replicator', { hand: ['clone_chip'] }, play('clone_chip'), (g, a) => {
  const searched = a.search === 'yes'
  assert.equal(
    g.project('runner').events!.some(o => o.kind === 'shuffle'),
    searched,
  )
  assert.deepEqual(
    g.runner.hand.map(t => t.id),
    a.copy === '#target' ? ['clone_chip'] : [],
  )
})
hardware(
  'reboot_p3tri',
  { rig: [{ id: 'datasucker', counters: { virus: 1 } }, 'imp'], hand: ['reboot_p3tri'] },
  [play('reboot_p3tri'), use('reboot_p3tri')],
  (g, a) => assert.equal(count(g, 'datasucker', 'virus'), a['install-discount'] === 'decline' ? 2 : 1),
)
hardware('gebrselassie', { rig: ['gebrselassie', 'corroder', 'mimic'] }, use('gebrselassie'), g =>
  assert.equal(g.rig.find(p => p.id === 'gebrselassie')!.host?.id, 'corroder'),
)
for (const id of ['clone_chip', 'simulchip'])
  hardware(id, { rig: [id, 'mimic'], heap: ['corroder'] }, use(id), g => {
    assert.ok(!installed(g, id))
    assert.equal(g.rig.length, id === 'clone_chip' ? 2 : 1)
  })
hardware('bookmark', {}, use('bookmark'), (g, a) =>
  assert.equal(g.runner.hand.length, a['select-cards'] === 'decline' ? 3 : 2),
)
hardware('capstone', { rig: ['capstone', 'corroder'] }, use('capstone'), (g, a) => {
  const mode = a['select-cards']
  assert.equal(g.runner.hand.length, mode === 'trash-only' ? 2 : 3)
  assert.equal(g.runner.deck.length, deck.length - +(mode === 'trash-and-draw'))
})
hardware('gachapon', {}, use('gachapon'), (g, a) => {
  assert.equal(g.runner.deck.length, deck.length - 3)
  assert.equal(g.rig.length, +(a['set-aside-card-to-install'] === '#target'))
})
hardware(
  'cortez_chip',
  {
    ice: [
      { id: 'ice_wall', rezzed: false },
      { id: 'vanilla', rezzed: false },
    ],
  },
  use('cortez_chip'),
  g => assert.ok(!installed(g, 'cortez_chip')),
)
hardware('spy_camera', { rig: ['spy_camera', 'spy_camera'] }, use('spy_camera'), g =>
  assert.deepEqual(
    g.runner.deck
      .slice(0, 2)
      .map(p => p.id)
      .sort(),
    deck.slice(0, 2).sort(),
  ),
)
hardware('buffer_drive', { heap: ['easy_mark', 'diesel'] }, use('buffer_drive'), g =>
  assert.equal(g.runner.deck[0].id, 'easy_mark'),
)
hardware('prognostic_q_loop', {}, use('prognostic_q_loop'), (g, a) =>
  assert.equal(installed(g, 'corroder'), a['install-revealed-card'] === 'yes'),
)

hardware('detente', {}, run(), (g, a) => assert.equal(g.corp.hand.length, +(a['host-random-hq-card'] === 'no')))
hardware(
  'detente',
  {
    scenario: 'uses hosted agendas',
    hq: ['hostile_takeover'],
    rig: [{ id: 'detente', hosted: Array(3).fill('hostile_takeover') }],
  },
  use('detente'),
  (g, a) => {
    const access = a['access-random-hq-card'] === 'yes'
    assert.equal(g.runner.points, Number(access))
    assert.equal(g.corp.hand.length, access ? 2 : 3)
    assert.equal(g.hosted(g.rig[0]).length, 1)
    assert.equal(g.runner.clicks, 3)
  },
)
hardware('paragon', {}, run(), (g, a) => {
  assert.equal(g.runner.credits, a.look === 'yes' ? 31 : 30)
  assert.equal(g.runner.deck[0].id, deck[+(a.bottom === 'yes')])
})
hardware('prognostic_q_loop', { scenario: 'triggers on a run' }, run(), (g, a) => {
  assert.deepEqual(
    g.runner.deck.map(t => t.id),
    deck,
  )
  const looks = (side: 'runner' | 'corp') =>
    g
      .project(side)
      .events!.filter(o => o.kind === 'look')
      .map(o => o.ids)
  assert.deepEqual(looks('runner'), a['inspect-stack'] === 'yes' ? [deck.slice(0, 2)] : [])
  assert.deepEqual(looks('corp'), [])
})
hardware('doppelganger', {}, run(), (g, a) => assert.equal(!!a['run-server'], a['extra-run'] === 'yes'))
hardware('knobkierie', { rig: ['knobkierie', 'imp'] }, run(), (g, a) =>
  assert.equal(count(g, 'imp', 'virus'), +(a.virus === '#target')),
)
hardware(
  'maglectric_rapid_748_mod',
  {
    root: [
      { id: 'pad_campaign', rezzed: true },
      { id: 'crisium_grid', rezzed: true },
    ],
  },
  run(),
  (g, a) => assert.equal(g.installed('corp').filter(p => p.rezzed).length, 2 - +(a['trash-to-derez'] === 'yes')),
)
hardware('masterwork_v37', { hand: ['clone_chip'] }, run(), (g, a) =>
  assert.equal(installed(g, 'clone_chip'), a['hardware-to-install'] === '#target'),
)
hardware('methuselah', { hand: ['clone_chip'] }, run(), (g, a) =>
  assert.equal(count(g, 'methuselah', 'credit'), a['trash-hardware-for-hosted-credits'] === 'decline' ? 0 : 2),
)
hardware(
  'mu_safecracker',
  { rig: ['mu_safecracker', { id: 'ghost_runner', counters: { credit: 2 } }], hq: corpDeck.slice(0, 2) },
  run(),
  (g, a) => assert.equal(count(g, 'ghost_runner', 'credit'), a['pay-stealth-for-access'] === 'yes' ? 1 : 2),
)
hardware('rotary', { hq: corpDeck.slice(0, 2) }, run(), (g, a) =>
  assert.equal(g.runner.tags, +(a['take-tag-for-extra-access'] === 'yes')),
)
hardware('reboot_furnace', { rig: ['reboot_furnace', 'clone_chip'], hq: corpDeck.slice(0, 2) }, run(), (g, a) =>
  assert.equal(installed(g, 'clone_chip'), a.trash === 'decline'),
)
hardware('reboot_refragmenter', { rig: [withPower('reboot_refragmenter')] }, run('rd'), (g, a) =>
  assert.equal(g.corp.deck[0].id, corpDeck[+(a.aside === 'yes')]),
)
hardware('minds_eye', {}, run('rd'), (g, a) =>
  assert.equal(count(g, 'minds_eye', 'power'), +(a['optional-reward'] === 'yes')),
)
hardware('mirror', { rig: ['mirror', { id: 'cloak', counters: { credit: 0 } }] }, run('rd'), (g, a) =>
  assert.equal(count(g, 'cloak', 'credit'), +(a.restore === '#target')),
)
hardware('maya', {}, run('rd'), (g, a) => {
  assert.equal(g.runner.tags, +(a.bottom === 'yes'))
  assert.equal(g.corp.deck[0].id, corpDeck[+(a.bottom === 'yes')])
})
hardware('cataloguer', { rig: [withPower('cataloguer')] }, run('rd'), (g, a) =>
  assert.equal(count(g, 'cataloguer', 'power'), 3 - +(a['replace-breach-with-rearrangement'] === 'yes')),
)
hardware(
  'top_hat',
  { rig: ['top_hat', 'r_d_interface'], rd: ['hostile_takeover', 'project_atlas'] },
  run('rd'),
  (g, a) => {
    // Declining preserves both ordinary accesses. Choosing position 1 replaces the breach.
    assert.equal(g.runner.points, a.position === 'decline' ? 3 : 1)
    assert.equal(g.corp.deck.length, a.position === 'decline' ? 0 : 1)
  },
)
hardware('archives_interface', { archives: corpDeck.slice(0, 2) }, run('archives'), (g, a) =>
  assert.equal(g.corp.discard.length, a['remove-instead'] === 'yes' ? 1 : 2),
)
hardware('record_reconstructor', { archives: ['enigma'] }, run('archives'), (g, a) =>
  assert.equal(g.corp.deck[0].id, a['return-to-deck'] === '#target' ? 'enigma' : corpDeck[0]),
)
hardware('hijacked_router', {}, run('archives'), (g, a) =>
  assert.equal(installed(g, 'hijacked_router'), a.credits === 'no'),
)
hardware('turntable', { hq: ['hostile_takeover'], scored: ['project_atlas'] }, run(), (g, a) =>
  assert.equal(g.runner.scored[0].id, a['exchange-agendas'] === '#target' ? 'project_atlas' : 'hostile_takeover'),
)
hardware('pantograph', { hq: ['hostile_takeover'] }, run(), (g, a) =>
  assert.equal(installed(g, 'corroder'), a['install-from-grip'] === '#target'),
)
hardware('hermes', { hq: ['hostile_takeover'], root: ['pad_campaign', 'crisium_grid'] }, run(), g =>
  assert.equal(g.corp.hand.length, 1),
)
hardware(
  'carnivore',
  {},
  run(),
  g => {
    assert.equal(g.runner.hand.length, 1)
    assert.equal(g.corp.discard[0].id, 'hedge_fund')
  },
  a => a.accessSource === 'carnivore',
)
for (const id of ['mache', 'friday_chip'])
  hardware(
    id,
    { hq: ['pad_campaign'] },
    run(),
    (g, a) =>
      assert.equal(
        count(g, id, id === 'mache' ? 'power' : 'virus'),
        a['optional-reward'] === 'yes' ? (id === 'mache' ? 4 : 1) : 0,
      ),
    a => a.access === 'trash',
  )
for (const id of ['dorm_computer', 'reboot_stim_graft'])
  hardware(id, { rig: [withPower(id)] }, use(id), g => assert.equal(count(g, id, 'power'), 2))
hardware('severnius_stim_implant', { hand: deck.slice(0, 4) }, use('severnius_stim_implant'), (g, a) => {
  assert.ok(g.flags['success:' + a.server])
  assert.equal(g.runner.discard.length, a.number === 'one-extra-access' ? 2 : 4)
})
hardware('net_ready_eyes', { rig: ['net_ready_eyes', 'corroder', 'mimic'] }, run(), g =>
  assert.ok(g.flags['success:hq']),
)
const chestStack = ['corroder', 'clone_chip', 'daily_casts', 'mimic', 'clone_chip', 'daily_casts', 'diesel']
hardware(
  'the_wizards_chest',
  { stack: chestStack, flags: { 'success:hq': 1, 'success:archives': 1, 'success:rd': 1 } },
  use('the_wizards_chest'),
  (g, a) => {
    const install = a['install-for-free'] === '#target'
    assert.deepEqual(
      g.rig.map(t => t.card.type),
      install ? [a['card-type']] : [],
    )
    assert.equal(g.runner.credits, 30)
    const count = a['card-type'] === 'program' ? 4 : a['card-type'] === 'hardware' ? 5 : 6
    const events = g.project('runner').events!
    const setAside = events.flatMap(o => (o.kind === 'aside' ? (o.ids ?? []) : []))
    assert.deepEqual(setAside, chestStack.slice(0, count))
    assert.ok(events.some(o => o.kind === 'shuffle'))
    assert.equal(g.runner.deck.length, chestStack.length - Number(install))
  },
)

const end: Command[] = [a => a.kind === 'credit', a => a.kind === 'end-turn']
const success = { 'success:hq': 1 }
const hidden = (id: string) => ({ id, rezzed: false })
const turnStart = { preceding: true, clicks: 1 }
hardware('alarm_clock', { ...turnStart, ice: ['ice_wall'] }, end, (g, a) => {
  assert.equal(!!g.flags['ran:hq'], a['run-hq'] === 'yes')
  assert.equal(g.runner.clicks, a['spend-clicks-to-bypass'] === 'yes' ? 2 : 4)
  assert.equal(!!g.flags['success:hq'], a['spend-clicks-to-bypass'] === 'yes')
})
hardware('chop_bot_3000', { ...turnStart, rig: ['chop_bot_3000', 'mimic'], tags: 1 }, end, (g, a) => {
  assert.equal(installed(g, 'mimic'), a.sacrifice === 'decline')
  assert.equal(g.runner.tags, +(a.bonus !== 'remove'))
  assert.equal(g.runner.hand.length, 3 + +(a.bonus === 'draw'))
})
hardware(
  'friday_chip',
  {
    scenario: 'can move a counter at turn start',
    ...turnStart,
    rig: [{ id: 'friday_chip', counters: { virus: 1 } }, 'imp'],
  },
  end,
  (g, a) => assert.equal(count(g, 'imp', 'virus'), +(a['move-counter'] === '#target')),
)
hardware('solidarity_badge', { ...turnStart, tags: 1, rig: [withPower('solidarity_badge')] }, end, (g, a) => {
  assert.equal(g.runner.tags, +(a['draw-or-remove-tag'] !== 'untag'))
  assert.equal(g.runner.hand.length, 3 + +(a['draw-or-remove-tag'] === 'draw'))
})
hardware('qianju_pt', turnStart, end, (g, a) => assert.equal(g.runner.clicks, a['lose-click'] === 'yes' ? 3 : 4))
hardware('supercorridor', { clicks: 1, runnerCredits: 29 }, end, (g, a) =>
  assert.equal(g.runner.credits, a['gain-credits'] === 'yes' ? 32 : 30),
)
hardware('jeitinho', { clicks: 1, flags: { ...success, 'success:rd': 1, 'success:archives': 1 } }, end, (g, a) =>
  assert.equal(g.runner.scored.length, +(a['score-as-agenda'] === 'yes')),
)
hardware(
  'logos',
  { ...turnStart, root: [{ id: 'project_atlas', counters: { advancement: 3 } }] },
  a => a.kind === 'score',
  (g, a) => assert.equal(g.runner.hand.length, 3 + +(a.search === 'yes')),
)
hardware(
  'acacia',
  { preceding: true, rig: ['acacia', { id: 'imp', counters: { virus: 3 } }] },
  a => a.kind === 'purge',
  (g, a) => {
    assert.equal(count(g, 'imp', 'virus'), 0)
    assert.equal(g.runner.credits, a.credits === 'yes' ? 33 : 30)
  },
)
hardware(
  'amanuensis',
  { tags: 1, rig: [withPower('amanuensis')] },
  a => a.kind === 'remove-tag',
  (g, a) => assert.equal(g.runner.hand.length, a['spend-power-to-draw'] === 'yes' ? 5 : 3),
)
for (const id of ['lemuria_codecracker', 'reboot_lemuria_codecracker'])
  hardware(id, { flags: success, ice: [hidden('ice_wall'), hidden('tithe')] }, use(id), g =>
    assert.equal(g.runner.credits, id === 'lemuria_codecracker' ? 29 : 30),
  )
for (const id of ['blackguard', 'zamba'])
  hardware(
    id,
    {
      flags: success,
      rig: [id, 'lemuria_codecracker'],
      ice: [hidden('archer')],
      scored: ['hostile_takeover'],
    },
    use('lemuria_codecracker'),
    (g, a) => {
      assert.equal(g.runner.credits, 29 + +(a['optional-reward'] === 'yes'))
      assert.equal(g.corp.scored.length, +(a['additional-rez-cost'] !== 'yes'))
    },
  )
hardware('gpi_net_tap', { ice: [hidden('ice_wall')] }, run(), (g, a) => {
  const ice = g.installed('corp')[0]
  assert.equal(!!ice.marks.runnerSeen, a.expose === 'yes')
  assert.ok(!ice.rezzed)
  assert.equal(installed(g, 'gpi_net_tap'), a['jack-out'] !== 'yes')
  assert.equal(!!g.flags.success, a['jack-out'] !== 'yes')
})
hardware('sifr', { ice: ['ice_wall'] }, run(), (g, a) => assert.equal(g.handSize('runner'), a.zero === 'yes' ? 4 : 5))
hardware('devil_charm', { ice: ['ice_wall'] }, run(), (g, a) =>
  assert.equal(installed(g, 'devil_charm'), a['reduce-ice-strength'] === 'no'),
)
hardware(
  'polyhistor',
  { ice: ['pop_up_window'] },
  run(),
  (g, a) => assert.equal(g.runner.hand.length, 3 + +(a.draw === 'yes')),
  a => a.answer === true,
)
hardware(
  'forger',
  { hq: ['snare'] },
  run(),
  (g, a) => assert.equal(installed(g, 'forger'), a['prevent-tag'] === 'no'),
  a => a.answer === true,
)
hardware('lucky_charm', { flags: success, ice: ['ice_wall'] }, run(), (g, a) =>
  assert.equal(installed(g, 'lucky_charm'), a['prevent-run-end'] === 'no'),
)
hardware('security_nexus', { ice: ['ice_wall'] }, run(), (g, a) =>
  assert.equal(g.runner.tags, +(a['trace-for-bypass'] === 'yes')),
)
hardware('airbladex_jsrf_ed', { rig: [withPower('airbladex_jsrf_ed')], ice: ['tollbooth'] }, run(), (g, a) =>
  assert.equal(g.runner.credits, a['prevent-encounter-ability'] === 'yes' ? 30 : 27),
)

for (const id of ['capybara', 'jeitinho'])
  hardware(
    id,
    {
      scenario: 'reacts to a bypass',
      rig: id === 'jeitinho' ? [] : [id],
      heap: [id],
      hand: ['inside_job'],
      ice: ['ice_wall'],
      scored: ['priority_requisition'],
    },
    play('inside_job'),
    (g, a) => {
      assert.equal(!!g.installed('corp')[0].rezzed, a['remove-to-derez-ice'] !== 'yes')
      assert.equal(
        installed(g, id),
        id === 'jeitinho' ? a['install-from-heap'] === 'yes' : a['remove-to-derez-ice'] === 'no',
      )
    },
    a => a.server === 'hq',
  )
hardware('hippo', { rig: ['hippo', 'corroder'], ice: ['ice_wall'] }, [run(), a => !!a.breakCount], (g, a) =>
  assert.equal(g.corp.discard.length, +(a['trash-ice'] === 'yes')),
)
hardware(
  'e3_feedback_implants',
  { rig: ['e3_feedback_implants', 'corroder'], ice: ['spiderweb'] },
  [run(), a => !!a.breakCount],
  (g, a) => assert.equal(g.runner.credits, a['break-another'] === 'yes' ? 28 : 29),
)
for (const copies of [1, 2])
  hardware(
    'flip_switch',
    {
      scenario: 'responds to a trace with ' + copies + ' installed',
      rig: Array(copies).fill('flip_switch'),
      ice: ['shadow'],
    },
    run(),
    (g, a) =>
      assert.equal(
        g.rig.length,
        copies - +(a['trash-to-reduce-trace'] === 'yes' || a['copy-to-trash-for-trace'] === '#target'),
      ),
  )
hardware(
  'security_chip',
  { rig: ['security_chip', 'corroder', 'gs_striker_m1', 'gs_shrike_m2', 'rabbit_hole'], ice: ['ice_wall'] },
  [run(), use('security_chip')],
  g => assert.ok(!installed(g, 'security_chip')),
)
for (const id of [
  'airbladex_jsrf_ed',
  'feedback_filter',
  'heartbeat',
  'monolith',
  'ramujan_reliant_550_bmi',
  'buffer_drive',
]) {
  const hand = ['corroder', 'diesel', 'mimic', 'sure_gamble']
  hardware(
    id,
    {
      scenario: 'responds to net damage',
      ice: ['neural_katana'],
      hand,
      rig: [id === 'airbladex_jsrf_ed' ? withPower(id) : id, 'bookmark'],
    },
    run(),
    (g, a) => {
      const amount = a['prevent-net-or-core'] ?? a['prevent-net-damage']
      if (amount?.startsWith('#')) assert.equal(g.runner.hand.length, 1 + +(amount === '#positive'))
      else if (id === 'heartbeat') assert.equal(g.runner.hand.length, 1 + +(a.prevent === 'yes'))
      else if (id === 'monolith') {
        const prevent = a['prevent-net-or-core'] === 'yes'
        const damage = g.project('runner').events!.find(o => o.kind === 'damage')!
        assert.equal(damage.amount, prevent ? 2 : 3)
        assert.equal(g.runner.hand.length, 1)
        if (prevent) {
          const cost = g.runner.discard.filter(t => !damage.lost.some(c => c.uid === t.uid))
          assert.deepEqual(
            cost.map(t => t.card.type),
            ['program'],
          )
        }
      } else assert.equal(g.runner.deck.length, deck.length + +(a['trashed-card-to-bottom-of-stack'] === '#target'))
    },
  )
}
hardware(
  'plascrete_carapace',
  {
    rig: [withPower('plascrete_carapace')],
    tags: 1,
    hand: deck.slice(0, 5),
    hq: ['scorched_earth'],
    preceding: true,
  },
  play('scorched_earth'),
  (g, a) => assert.equal(g.runner.hand.length, 1 + +(a['prevent-meat'] === '#positive')),
)
hardware(
  'recon_drone',
  { hq: ['snare'] },
  run(),
  (g, a) => assert.equal(g.runner.credits, 30 - +(a['prevent-access'] === '#positive')),
  a => a.answer === true,
)
hardware('madani', { hand: ['corroder', 'mimic', 'diesel'] }, use('madani'), (g, a) =>
  assert.equal(g.runner.hand.length, a['program-to-host'] === 'decline' ? 3 : 2),
)
hardware(
  'madani',
  { scenario: 'uses hosted programs', rig: [{ id: 'madani', hosted: ['corroder', 'mimic'] }] },
  a => a.abilityMode === 'install',
  g => assert.ok(installed(g, 'corroder')),
)
hardware(
  'rubicon_switch',
  { ice: ['ice_wall', 'vanilla'].map(id => ({ id, marks: { iceRezzedTurn: 10 } })) },
  use('rubicon_switch'),
  g => assert.equal(g.installed('corp').filter(p => p.rezzed).length, 1),
)
hardware(
  'unregistered_s_w_35',
  {
    flags: success,
    root: [
      { id: 'jackson_howard', rezzed: true },
      { id: 'ash_2x3zb9cy', rezzed: true },
    ],
  },
  use('unregistered_s_w_35'),
  g => assert.equal(g.corp.discard.length, 1),
)
hardware('boomerang', { rig: [], ice: ['ice_wall', 'vanilla'], hand: ['boomerang'] }, play('boomerang'), g =>
  assert.ok(installed(g, 'boomerang')),
)
hardware(
  'boomerang',
  { scenario: 'can shuffle a copy after use', rig: [], ice: ['ice_wall'], hand: ['boomerang'] },
  [play('boomerang'), run(), a => a.id === 'boomerang'],
  (g, a) => assert.equal(g.runner.deck.length, deck.length + +(a['copy-to-shuffle-into-stack'] === '#target')),
)
hardware(
  'friday_chip',
  { scenario: 'triggers for simultaneous trashes', root: ['pad_campaign', 'crisium_grid'], hand: ['singularity'] },
  play('singularity'),
  (g, a) => {
    assert.equal(g.corp.discard.length, 2)
    assert.equal(count(g, 'friday_chip', 'virus'), +(a['optional-reward'] === '#positive'))
  },
)
hardware(
  'archives_interface',
  {
    scenario: 'orders two replacements',
    rig: ['archives_interface', 'archives_interface'],
    archives: corpDeck.slice(0, 2),
  },
  run('archives'),
  (g, a) => assert.equal(g.corp.discard.length, a['remove-instead'] === 'yes' ? 1 : 2),
)
