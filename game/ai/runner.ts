import { cards } from '../catalog.ts'
import type { Action, Face } from '../types.ts'
import type { Context } from './context.ts'
import { cashEvents, engineCards } from './decks.ts'
import { breakCost, classes, encounterValue, price, quote, subDanger, supports } from './encounters.ts'
import { missionPreparation } from './mission.ts'
import { ambushBuffer, bestRun, responseRisk, run, valuable } from './runs.ts'
import { bank, counters, has, plan, type Plan, remote, skip, spec, strength, subtypes } from './shared.ts'

const gains = /\bgain\b|\btake\b|\bload\b/
function installValue(x: Context, id: string): number {
  const { v, style } = x,
    q = cards[id],
    rig = v.rig
  if (!q) return 1
  if (q.unique && has(rig, id)) return -8
  if (q.subtypes.includes('console') && subtypes(v, 'console')) return -3
  if (id === 'audrey_v2') return style.trash ? 7.8 : 3
  if (id === 'boomerang' || id === 'botulus' || id === 'chisel') {
    return v.servers.some((s) => s.ice.some((t) => t.rezzed && !Number.isFinite(price(x, t, s)))) ? 7.5 : 3.2
  }
  if (q.subtypes.includes('companion')) return style.stealth && id === 'trickster_taka' ? 8 : 6.7
  if (engineCards.has(id)) return id === 'cezve' && has(rig, id) ? 2 : 7.1
  if (
    style.tags &&
    [
      'amanuensis',
      'manuel_lattes_de_moura',
      'hannah_wheels_pilintra',
      'eru_ayase_pessoa',
      'valentina_ferreira_carvalho',
    ].includes(id)
  )
    return 7.2
  if (
    style.trash &&
    [
      'cookbook',
      'solidarity_badge',
      'gourmand',
      'arruaceiras_crew',
      'demolisher',
      'lago_paranoa_shelter',
      'devil_charm',
      'buffer_drive',
    ].includes(id)
  )
    return 6.4
  if (style.stealth && id === 'baker') return 8.0
  if (style.stealth && (q.subtypes.includes('stealth') || id === 'mu_safecracker')) return 7.6
  if (['the_twinning', 'conduit', 'endurance', 'world_tree', 'stargate', 'pantograph'].includes(id)) return 7.5
  if (['self_modifying_code', 'simulchip', 'gachapon', 'boomerang'].includes(id)) return 6.0
  if (id === 'debbie_downtown_moreira') return style.events ? 6.6 : 3.5
  if (id === 'marrow' && style.sabotage) return 7.4
  const text = q.text.toLowerCase()
  let value = q.subtypes.includes('console') ? 6 : 2.85
  if (/draw \d/.test(text)) value += 1.35
  if (text.includes('[credit]') && gains.test(text)) value += 1.3
  if (/additional card|additional access/.test(text)) value += 2.6
  if (/trash.*ice|bypass/.test(text)) value += 0.85
  return value - 0.14 * (q.cost || 0)
}
const economy = 'Fund the next install or run with fewer clicks.'
const engine = 'Build repeatable income, cards or accesses before spending clicks on runs.'
function otherPlay(x: Context, id: string) {
  const { v } = x,
    r = v.runner
  switch (id) {
    case 'deep_dive':
    case 'chain_reaction':
      return plan(20, 'Use the three successful central runs this turn.')
    case 'running_hot':
      return plan(x.style.sabotage && r.hand.length > 2 ? 9 : 2, 'Exchange damage for extra actions.')
    case 'ashen_epilogue':
      return plan(r.deck < 7 ? 9 : -2, 'Recycle the heap before running out of cards.')
    case 'the_price':
    case 'rigging_up':
    case 'spark_of_inspiration':
      return plan(7.4, 'Install a tool at a discount.')
    case 'steelskin_scarring':
      return plan(r.hand.length <= r.handSize ? 7 : 1.2, 'Draw into new options and buffer against damage.')
    case 'in_the_groove':
      return plan(r.hand.length >= 4 && r.credits >= 4 ? 6 : 2, engine)
    case 'isolation':
    case 'spec_work':
    case 'sell_out':
      return plan(4.5, economy)
  }
  let value = installValue(x, id)
  if (
    x.hard &&
    !engineCards.has(id) &&
    !['the_twinning', 'baker', 'manuel_lattes_de_moura', 'eru_ayase_pessoa'].includes(id)
  ) {
    if (r.credits - (cards[id]?.cost || 0) < 3 && !bank(v, 'paladin_poemu')) value -= 1.4
    if (cards[id]?.type === 'program' && (r.maxMemory || 4) - (r.memory || 0) < (cards[id].memory || 0))
      value -= 1.3
    if (id === 'gourmand' && has(v.rig, id)) value -= 4
  }
  return plan(value, engine)
}

const titleId = new Map(Object.values(cards).map((q) => [q.title, q.id]))

function trashFunds({ v }: Context) {
  return (
    counters(v.rig.find((f) => f.id === 'azimat'), 'credit') +
    bank(v, 'fencer_fueno') +
    bank(v, 'penumbral_toolkit') +
    (v.run?.credits || 0) +
    v.runner.other.reduce((n, f) => n + counters(f, 'credit'), 0)
  )
}

export function runnerChoice(x: Context, a: Action, f?: Face): Plan | undefined {
  const { v } = x,
    r = v.runner
  const p = (v.prompt || '').toLowerCase(),
    source = v.focus?.id || '',
    id = f?.id || a.id || '',
    l = a.label.toLowerCase()
  if (p.startsWith('break a subroutine'))
    return plan(
      l === 'done' ? 0 : subDanger(l),
      'Prioritize effects that block access, damage you or remove a program.',
    )
  if (x.hard && source === 'manegarm_skunkworks' && p.includes('pay to pass')) {
    const s = x.server(v.run?.server)
    const hosted = v.run?.credits ?? 0
    const cost = l.startsWith('pay') ? 5 : 0
    const fundsAfter = r.credits + trashFunds(x) - cost
    if (l.includes('end the run')) return plan(0, 'Save the toll for a run that can reach an agenda.')
    const freeTrash = has(v.rig, 'gourmand') || (has(v.rig, 'carnivore') && r.hand.length >= 2)
    if (
      s && remote(s) && s.root.length === 1 && !v.mission && !freeTrash &&
      fundsAfter < 3 && x.m.runCard !== 'clean_getaway'
    )
      return plan(-1, 'This remote contains only the upgrade, and you cannot afford to trash it.')
    const pay = hosted >= 3 || r.credits > 8 || (r.clicks === 2 && responseRisk(x, r.hand.length, r.credits))
    return plan(
      (cost > 0) === pay ? 9 : 7,
      cost > 0 ? 'Keep your clicks for after the breach.' : 'Spend clicks to keep credits for the breach.',
    )
  }
  const damage = /^suffer (\d+) (?:net|meat|core) damage/.exec(l)
  if (damage) {
    const reserve = x.hard ? remainingRisk(x) : 0
    if (r.hand.length < Number(damage[1]) + reserve)
      return plan(-50, 'Avoid damage that could leave too few cards to survive this run.')
  }
  if (x.hard && source === 'karuna' && p.includes('jack out') && l === 'yes') {
    const next = x.faces.get(v.run?.ice || '')?.subs?.[1]
    if (!next?.broken && r.hand.length < 2 + remainingRisk(x))
      return plan(16, 'Jack out before the next subroutine leaves too few cards for access.')
  }
  if (v.phase === 'access') {
    if (x.hard && l.startsWith('carnivore') && cards[source]?.type === 'upgrade' &&
        r.hand.length - 2 < ambushBuffer(x, x.server(v.run?.server)))
      return plan(-50, 'Save cards for damage from the remaining accesses.')
    if (l.startsWith('steal')) return plan(25, 'Score this agenda.')
    if (l.includes('gourmand'))
      return plan(11, 'Trash a card without spending credits and replace the card in your grip.')
    if (l.startsWith('trash')) {
      const funds = trashFunds(x)
      const fee = Math.max(0, quote(a) - funds)
      if (!r.clicks && r.credits >= 8 && responseRisk(x, r.hand.length, r.credits - fee))
        return plan(-5, 'Keep eight credits to survive Measured Response after this run.')
      const benefit =
        valuable(source) + (x.style.trash ? 3 : 0) + (fee === 0 ? 3 : 0) - (r.credits < fee + 3 ? 1 : 0)
      return plan(
        benefit - fee * (x.style.trash ? 0.75 : 1.05),
        'Deny the Corp a useful card and make progress with trash abilities.',
      )
    }
  }
  if (source === 'baker' && p.includes('redirect')) {
    const hq = l === 'hq'
    if (l.includes('stay'))
      return plan(v.corp.discard.some((f) => spec(f)?.type === 'agenda') ? 15 : 0, 'Check Archives.')
    const repeated = x.m.reached?.[hq ? 'hq' : 'rd']
    return plan(
      (hq ? (v.corp.hand.length ? (has(v.rig, 'docklands_pass') ? 8 : 4) : -1) : 5) - (repeated ? 3 : 0),
      'Approach a central server through Archives without encountering its ice.',
    )
  }
  if (source === 'stargate' && p.includes('trash')) {
    const top = cards[titleId.get(a.label) || '']
    return plan(
      top?.type === 'agenda' ? 15 : valuable(top?.id || ''),
      'An agenda moved to Archives can be stolen on the next run.',
    )
  }
  if (source === 'the_twinning' && /^\d+$/.test(l))
    return plan(Number(l), 'Use counters for additional central accesses.')
  if (source === 'bahia_bands')
    return plan(
      l.includes('tag') && r.tags ? 12 : l.includes('draw') ? 10 : l.includes('install') ? 7 : 0,
      engine,
    )
  if (source === 'solidarity_badge' && r.tags)
    return plan(l.includes('tag') ? 10 : 0, 'Clear a tag without spending a click.')
  if (source === 'devil_charm' && l === 'yes') {
    const t = x.faces.get(v.run?.ice || '')
    if (!t || strength(t) <= 0) return skip
    const helps =
      t.hosted?.some((f) => f.id === 'chisel') ||
      has(v.rig, 'arruaceiras_crew') ||
      (x.breakers.some((b) => supports(b.id!, t) && strength(b) < strength(t)) &&
        price(x, t, x.server(v.run?.server)) !== 0)
    return helps ? plan(6, 'Expose ice to Chisel or reduce the cost of breaking it.') : skip
  }
  if (p.includes('which ability first') && id === 'devil_charm')
    return plan(12, 'Reduce strength before resolving other encounter abilities.')
  if (a.card && /choose ice to host|mark ice/.test(p)) {
    const s = v.servers.find((s) => s.ice.some((t) => t.uid === a.card))
    if (!s || !f) return
    const score = !f.id ? 3 : !Number.isFinite(price(x, f, s)) ? 9 : Math.min(price(x, f, s), 6)
    return plan(
      score + (s.id === 'rd' ? 1 : remote(s) && s.root.length ? 2 : 0),
      'Put the tool on the ice that would otherwise stop this run.',
    )
  }
  if (/trash a program before|trash an installed program/.test(p) && l === 'decline')
    return plan(30, 'Keep your programs while there is enough memory.')
  if (!id || !cards[id] || cards[id].side !== 'runner') return
  const installed = v.rig.some((t) => t.uid === a.card) || x.breakers.some((t) => t.uid === a.card)
  if (installed && /memory|trash.*(?:installed|program|hardware|resource)/.test(p)) {
    const duplicate = v.rig.some((t) => t.uid !== a.card && t.id === id)
    const useful = x.v.servers.some((s) => s.ice.some((ice) => ice.id && supports(id, ice)))
    const keep = duplicate
      ? 1
      : classes[id]
        ? useful
          ? 10
          : 6
        : ['conduit', 'the_twinning', 'stargate'].includes(id)
          ? 9
          : 3
    return plan(15 - keep, 'Keep the single copies that can get through known ice.')
  }
  const duplicate = has(v.rig, id) || (f && !r.hand.includes(f) && has(r.hand, id))
  const ice = x.faces.get(v.run?.ice || '')
  const needed = x.v.servers.some((s) =>
    s.ice.some((ice) => ice.id && supports(id, ice) && !Number.isFinite(price(x, ice, s))),
  )
  const value =
    duplicate && !cashEvents.has(id)
      ? 0
      : cashEvents.has(id)
        ? 7
        : classes[id]
          ? ice && supports(id, ice)
            ? 15
            : needed
              ? 10
              : id === 'mayfly'
                ? 2
                : 6
          : installValue(x, id)
  if (/bottom of (?:the |your )?stack|discard down|trash.*grip/.test(p))
    return plan(
      20 - value + (l.includes('steelskin') || id === 'strike_fund' ? 2 : 0),
      'Keep scarce tools and income in your grip.',
    )
  if (/install|search|select.*program|find.*breaker|recover|card from the stack/.test(p) && !installed)
    return plan(
      value + Number(!duplicate),
      'Prefer useful tools and breakers for the ice already on the table.',
    )
}
function otherAbility(x: Context, a: Action, f: Face): Plan | undefined {
  const { v } = x,
    id = f.id,
    r = v.runner,
    l = a.label.toLowerCase()
  if (id === 'friend_of_a_friend')
    return plan(l.includes('9 credits') ? (x.style.tags ? 9 : 7.4) : r.tags ? 10 : 6.8, economy)
  if (id === 'hannah_wheels_pilintra' && l.includes('trash'))
    return plan(r.tags ? 9 : 0.4, 'Recover a click and clear a tag.')
  if (id === 'self_modifying_code') return
  if (id === 'gachapon' && r.deck >= 4) return plan(6.5, engine)
  if (id === 'simulchip' && r.discard.some((f) => spec(f)?.type === 'program' && !has(v.rig, f.id!)))
    return plan(4.9, engine)
  if (/draw [23]/.test(l))
    return plan(
      r.deck > 0 && r.hand.length < r.handSize ? 7 : -1,
      'Replace cards efficiently and leave room to survive damage.',
    )
  if (/(?:gain|take) [2-9].*credit/.test(l)) return plan(r.credits < 12 ? 6 : 1, economy)
  if (/host.*matryoshka/.test(l)) return plan(7, engine)
}

export function breakerValue(x: Context, id: string) {
  if (!classes[id] || x.breakers.some((b) => classes[b.id!] === classes[id])) return -10
  const missing = x.v.servers.some((s) =>
    s.ice.some((ice) => ice.id && supports(id, ice) && !Number.isFinite(price(x, ice))),
  )
  if (id === 'audrey_v2') return installValue(x, id)
  if (id === 'mayfly') return missing ? 4.3 : 1.2
  if (id === 'carmen' && !missing && !x.m.success && !x.easy) return 2.4
  return (missing ? 7.4 : x.hard ? 2.6 : 4.2) + (classes[id] === 'barrier' ? 0.6 : 0)
}

function remainingRisk(x: Context) {
  const run = x.v.run
  if (!run) return 0
  const s = x.server(run.server)
  // Avoid voluntarily emptying the grip with more ice still to pass.
  return Math.max(ambushBuffer(x, s), run.position > 1 ? 1 : 0)
}

export function runner(x: Context, a: Action, f?: Face): Plan {
  const { v, hard, easy, m } = x
  const { runner: r, rig } = v
  const hand = r.hand.length,
    money = r.credits
  const id = f?.id ?? ''
  const moneyGoal = hard ? 14 : 7
  const moneyReason = 'Keep enough credits to install a breaker and use it on the same turn.'
  const blocker = x.faces.get(v.run?.ice ?? '')
  if (v.run) {
    if (hard && a.kind === 'jack-out' && hand < ambushBuffer(x, x.server(v.run.server)))
      return plan(15, 'After passing the ice, you have too few cards to survive a possible ambush.')
    if (hard && blocker?.id === 'envelopment' && f && supports(id, blocker) && classes[id]) {
      // Leave the final self-trash subroutine intact.
      if (!blocker.subs?.some((t) => !t.broken && !t.fired && /end the run/i.test(t.label))) return skip
      if (a.dynamic === 'auto-pump-and-break' || /fully break/i.test(a.label)) return skip
      if (
        r.credits + (v.run.credits ?? 0) >= breakCost(x, f, blocker) &&
        (/^Break/.test(a.label) || (strength(f) < strength(blocker) && a.label.includes('strength')))
      )
        return plan(12, 'Break only the subroutines that end the run. Let this ice trash itself.')
    }
    if (blocker && (a.dynamic === 'auto-pump-and-break' || /fully break/i.test(a.label)) && f) {
      const cost = quote(a)
      return plan(
        14 - 0.3 * (Number.isFinite(cost) ? cost : 4) - (id === 'mayfly' ? 2 : 0),
        'Break the remaining subroutines before they fire.',
      )
    }
    if (
      blocker?.id === 'afshar' &&
      f &&
      supports(id, blocker) &&
      a.kind === 'ability' &&
      blocker.subs?.some((s) => !s.broken && !s.fired && /end the run/i.test(s.label))
    ) {
      if (/^Break/.test(a.label) || (strength(f) < strength(blocker) && a.label.includes('strength')))
        return plan(5, 'Afshar allows a single break at HQ. Use it on the last subroutine.')
    }
    if (a.kind === 'runner-ability' && id === 'bran_1_0') {
      const need =
        blocker?.subs?.filter((s) => !s.broken && !s.fired && /end the run/i.test(s.label)).length ?? 0
      return need && r.clicks >= need
        ? plan(
            hard && price(x, blocker!) > 5 ? 14 : 6,
            'Spend a click to break an end-the-run subroutine on this bioroid.',
          )
        : skip
    }
    if (
      id === 'leech' &&
      blocker &&
      x.breakers.some((b) => supports(b.id!, blocker) && strength(b) < strength(blocker))
    ) {
      return plan(21, 'Lower the ice’s strength first to save credits on the break.')
    }
    if (blocker && f) return encounterValue(x, a, f, blocker) ?? skip
    return skip
  }
  if (v.mission) {
    const preparation = missionPreparation(x, a, id)
    if (preparation) return preparation
  }
  if (m.success && responseRisk(x, hand, money)) {
    const why = 'After a successful run at threat 4, keep four cards or eight credits for Measured Response.'
    if (a.kind === 'draw' && hand + r.deck >= 4 && r.handSize >= 4 && r.clicks <= 4 - hand)
      return plan(8, why)
    if (a.kind === 'credit' && money === 7 && r.clicks === 1) return plan(8.1, why)
    if (a.kind === 'ability' && id === 'pennyshaver' && money + 1 + counters(f, 'credit') >= 8)
      return plan(9, why)
  }
  if (
    m.success && a.kind === 'play' && r.clicks === 1 && cards[id]?.type !== 'event' &&
    !responseRisk(x, hand, money) && responseRisk(x, hand - 1, money - (cards[id]?.cost ?? 0))
  )
    return plan(-1, 'Keep this card and the credits to survive Measured Response.')
  switch (a.kind) {
    case 'credit':
      if (hard && money >= 2 && money < 5 && has(r.hand, 'sure_gamble'))
        return plan(7.1, 'Reach five credits to unlock Sure Gamble.')
      return plan(money < 2 ? 5 : money < 5 ? 3.5 : money < moneyGoal ? (hard ? 3.5 : 2.4) : 0.8, moneyReason)
    case 'draw': {
      if (!r.deck) return skip
      const danger =
        hard &&
        v.servers.some(
          (s) =>
            remote(s) &&
            s.root.some(
              (t) => !t.id && !m.checked?.includes(t.uid) && hand < 2 + counters(t) && hand < r.handSize + 1,
            ),
        )
      const urgent = hand < 2 || danger || (!!r.tags && hand < 4)
      return plan(
        urgent ? 6.7 : hand < r.handSize ? (hard ? 4.2 : 3.2) : money >= moneyGoal ? 1.5 : 0,
        urgent
          ? 'Each point of damage trashes a card. Draw before risking a facedown remote.'
          : 'Look for income or a missing icebreaker.',
      )
    }
    case 'remove-tag':
      if (x.style.tags && r.clicks > 1 && hand >= 3 && !m.success)
        return plan(2, 'Use your tagged access before clearing the tag.')
      // Clearing the last tag shuts off most tag punishments.
      // Reserve the last clearable clicks over ordinary setup and draw.
      if (hard && !x.style.tags && r.tags && r.tags <= r.clicks)
        return plan(
          r.tags === r.clicks ? 11 : 8,
          'Clear the tags while you still have enough clicks to protect your rig and resources.',
        )
      return plan(
        easy ? 3 : hard && (r.clicks === 1 || hand < 4) ? 6.6 : 4.6,
        'While tagged, your resources are vulnerable and some Corp cards can deal heavy damage.',
      )
    case 'run': {
      const s = x.server(a.server)
      return s ? run(x, s) : skip
    }
    case 'ability': {
      if (
        a.label.toLowerCase().includes('run') &&
        ['debbie_downtown_moreira', 'hannah_wheels_pilintra', 'eru_ayase_pessoa', 'baker', 'stargate'].includes(
          id,
        )
      )
        return bestRun(x, id)
      switch (id) {
        case 'telework_contract':
          return plan(
            money < moneyGoal ? 7.6 : 2.2,
            'Telework yields three credits in one click, once each turn.',
          )
        case 'smartware_distributor':
          return plan(counters(f, 'credit') ? 0 : 3.9, 'Set up three turns of income with one click.')
        case 'pennyshaver':
          return plan(counters(f, 'credit') >= 2 && money < moneyGoal ? 7.4 : 0, moneyReason)
        case 'fermenter':
          return plan(counters(f, 'virus') >= 3 && money < moneyGoal ? 7.3 : 0, moneyReason)
        case 'red_team':
        case 'conduit':
          return bestRun(x, id)
        default:
          return (f && otherAbility(x, a, f)) || skip
      }
    }
    case 'play': {
      if (classes[id]) return plan(breakerValue(x, id), 'Cover an ice type your rig is missing.')
      if (a.replaces?.length) return skip
      if (
        has(rig, id) &&
        !['daily_casts', 'fermenter', 'rezeki', 'gourmand', 'friend_of_a_friend', 'cezve'].includes(id)
      )
        return skip
      switch (id) {
        case 'sure_gamble':
          return plan(10, 'Turn five credits into nine. Spending below five first could strand this card.')
        case 'wildcat_strike':
          return plan(
            hand <= 4 || money >= 5 ? 6.5 : 3.6,
            'Either outcome gives you resources for future runs.',
          )
        case 'vrcation':
          return plan(
            r.clicks === 1 && hand <= 4 ? 9 : hand < 2 ? 6.2 : 1.8,
            'Use this on your last click to avoid its extra click cost.',
          )
        case 'creative_commission':
          return plan(
            r.clicks === 1 ? 10 : money < 3 ? 6.8 : 1.8,
            'Use this on your last click to keep the entire four-credit profit.',
          )
        case 'strike_fund':
        case 'carpe_diem':
          return plan(8.6, moneyReason)
        case 'bravado':
        case 'tailgate':
        case 'jailbreak':
        case 'overclock':
        case 'tread_lightly':
          return bestRun(x, id)
        case 'dreamnet':
          return plan(8.5, 'Draw a card each turn you make a successful run.')
        case 'swift':
          return plan(7.8, 'Your first run event each turn refunds a click.')
        case 'docklands_pass':
        case 'conduit':
          return plan(easy ? 3.9 : hard ? 7.9 : 6.3, 'Build repeatable access to several cards in one breach.')
        case 'red_team':
          return plan(
            hard ? 7.5 : 5.3,
            'Run through this card’s ability to earn credits on successful central runs.',
          )
        case 'pennyshaver':
        case 'telework_contract':
          return plan(7.6, moneyReason)
        case 'mutual_favor':
          return plan(
            x.breakers.length >= 3 ? 0 : m.success ? 8 : 3.5,
            'Search for a missing breaker. After a successful run this turn, you can install it right away.',
          )
        case 'verbal_plasticity':
        case 'dzmz_optimizer':
          return plan(
            x.breakers.length < 2 ? 5.4 : 2.7,
            'Invest early so this card can help you build out your rig.',
          )
        case 'smartware_distributor':
          return plan(easy ? 4.4 : 3.1, moneyReason)
        case 'leech':
          return plan(3.8, 'Store counters from central runs to make expensive ice easier to break.')
        case 't400_memory_diamond':
          return plan(1.9, 'Additional memory leaves room for a larger rig.')
        default:
          if (cards[id]?.subtypes.includes('run')) return bestRun(x, id)
          return otherPlay(x, id)
      }
    }
    default:
      return skip
  }
}
