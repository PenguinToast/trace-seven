import { cards, type Card } from '../catalog.ts'
import { supported, turnActions, turnStamps } from '../registry.ts'
import { abilityKind } from '../engine/abilityIdentity.ts'
import { positionCopies } from '../puzzles/locations.ts'
import { authorCardCounts, puzzleAuthorLimits } from '../puzzles/author.ts'
import { actionHistory, turnHistory } from '../puzzles/turnHistory.ts'
import { currentCardPool, lastUnversionedPool } from '../engine/poolVersion.ts'
import { hostedCards, idOf, openingSerial, currentSolutionVersion, puzzleCounters, puzzleHostDepth, puzzleServerLimit, puzzleIntelLimit, puzzleInstallLimit, puzzlePileLimit, puzzleZones, rigTypes, rootTypes, type PublishedPuzzle, type Puzzle, type PuzzleSelection, type Slot } from '../puzzles/types.ts'
import { central, serverZones } from '../engine/state.ts'
import { parseStop, stops } from '../engine/timing.ts'
import { readPlaybackMove, type PlaybackMove } from '../engine/playbackMove.ts'
import { intelSelection, markedServers } from '../puzzles/intel.ts'
import { accepts, hostRule } from '../puzzles/hosting.ts'
import { stableJSON } from '../stableJSON.ts'
import type { Side } from '../types.ts'
import { check, Invalid, isRecord, plain } from './validation.ts'
import { verifyPuzzleLine } from './puzzleSolution.ts'

// Validate a private copy and discard unknown fields at each level. Extra
// authoring data must not change ID comparisons or reach the public catalog.
const serverId = (id: unknown): id is string => typeof id === 'string' && /^(hq|rd|archives|remote[1-9]\d?)$/.test(id)
const integer = (n: unknown, min = 0, max = 99) => Number.isSafeInteger(n) && Number(n) >= min && Number(n) <= max
const text = (s: unknown, max = 2000) => plain(s, max) && !!s.trim()

// The replay reader owns the schema, including nested costs and card
// references. Report only the paths it removed, never the supplied values.
function reportRemoved(before: unknown, after: unknown, path: string, ignored: Set<string>) {
  if (before === after) return
  if (Array.isArray(before) && Array.isArray(after)) {
    before.forEach((v, i) => reportRemoved(v, after[i], path + '[' + i + ']', ignored))
  } else if (isRecord(before) && isRecord(after)) {
    for (const key of Object.keys(before)) {
      const field = path + '.' + key
      if (Object.hasOwn(after, key)) reportRemoved(before[key], after[key], field, ignored)
      else ignored.add(field)
    }
  }
}

function validate(value: unknown, mode: 'draft' | 'authored' | 'catalog', ignored?: Set<string>, checking?: number): asserts value is PublishedPuzzle {
  const draft = mode === 'draft'
  let label = 'Puzzle'
  function require(ok: unknown, field: string): asserts ok {
    if (!ok) throw Error(label + ' · Invalid ' + field)
  }
  function object(v: unknown, field: string, keys: string) {
    require(isRecord(v), field)
    const allowed = keys.split(' ')
    for (const key of Object.keys(v)) {
      if (allowed.includes(key)) continue
      ignored?.add(field + '.' + key)
      delete v[key]
    }
    return v
  }
  function items(v: unknown, field: string, min = 0, max = puzzlePileLimit): unknown[] {
    if (v === undefined && !min) return []
    require(Array.isArray(v) && v.length >= min && v.length <= max, field)
    return v
  }
  function card(id: unknown, field: string, side?: Side, types?: string[]) {
    require(typeof id === 'string' && supported.has(id) &&
      (!draft || Object.prototype.propertyIsEnumerable.call(cards, id)), field + ' card')
    const c = cards[id]
    require((!side || side === c.side) && (!types || types.includes(c.type)), field + ' card ' + id)
    return c
  }
  function marks(slot: Record<string, unknown>, id: string, field: string) {
    if (slot.marks === undefined) return
    const keys = (turnStamps[id] ?? []).map(({ stamp }) => stamp)
    const stamps = object(slot.marks, field + '.marks', keys.join(' '))
    for (const [key, serial] of Object.entries(stamps))
      require(keys.includes(key) && serial === openingSerial(p as Puzzle), field + ' ability stamp')
  }
  function marked(s: unknown, field: string, side: Side, type: string) {
    if (typeof s === 'string') return card(s, field, side, [type])
    const slot = object(s, field, 'id marks')
    marks(slot, card(slot.id, field, side, [type]).id, field)
  }
  function placed(s: unknown, field: string, depth: number, rule?: ReturnType<typeof hostRule>): Card {
    if (typeof s === 'string') return card(s, field)
    const slot = object(s, field, 'id counters rezzed hosted faceup installed marks')
    const c = card(slot.id, field)
    const installed = !rule || rule.installed
    if (slot.installed !== undefined)
      require(installed && slot.installed === openingSerial(p as Puzzle), field + ' install stamp')
    if (slot.marks !== undefined) {
      require(installed, field + ' ability stamp')
      marks(slot, c.id, field)
    }
    if (slot.rezzed !== undefined)
      require(installed && c.side === 'corp' && c.type !== 'agenda' && typeof slot.rezzed === 'boolean', field + ' rez state')
    if (slot.faceup !== undefined)
      require(rule?.face === 'either' && typeof slot.faceup === 'boolean', field + ' face')
    if (slot.counters !== undefined) {
      require(installed && isRecord(slot.counters), field + ' counters')
      for (const [k, n] of Object.entries(slot.counters))
        require((!draft || puzzleCounters.some(c => c === k)) && /^[a-z][a-zA-Z0-9]{0,40}$/.test(k) && !(k in Object.prototype) && integer(n), field + ' counter ' + k)
    }
    if (slot.hosted !== undefined) {
      const host = { id: c.id, rezzed: slot.rezzed, hosted: [] as string[] }
      const next = hostRule(host)
      require(installed && next && depth < puzzleHostDepth, field + ' host')
      for (const child of items(slot.hosted, field + '.hosted', 0, puzzleInstallLimit)) {
        const held = placed(child, field + '.hosted', depth + 1, next)
        require(accepts(host, held), field + ' hosted card')
        host.hosted.push(held.id)
      }
    }
    return c
  }
  function slots(v: unknown, field: string, side: Side, types: string[]) {
    return items(v, field, 0, puzzleInstallLimit).map(s => {
      const c = placed(s, field, 0)
      require(c.side === side && types.includes(c.type), field + ' card ' + c.id)
      return c
    })
  }
  const p = object(value, 'puzzle', 'id title side active timing difficulty art intel hints insight target clicks turns corp runner rig servers flags abilitiesUsed moves replies preferWhen decisions defense alternatives solutionVersion solutionPool')
  require(p.solutionPool === undefined || integer(p.solutionPool, lastUnversionedPool, currentCardPool), 'solution pool')
  require(p.solutionVersion === undefined || integer(p.solutionVersion, 2, currentSolutionVersion), 'solution version')
  require(plain(p.id, 80) && /^[a-z0-9]+(-[a-z0-9]+)*$/.test(p.id), 'ID')
  label = p.id
  const prose = (value: unknown, optional: boolean) => plain(value, 2000, true) && (optional || !!value.trim())
  require(draft ? plain(p.title, 120) : text(p.title, 120), 'title')
  require(p.side === 'corp' || p.side === 'runner', 'side')
  require(p.active === undefined || p.active === 'corp' || p.active === 'runner', 'starting turn')
  require(integer(p.difficulty, 1, 4), 'difficulty')
  require(integer(p.clicks, 0, 12), 'clicks')
  require(p.turns === undefined || integer(p.turns, 1, 5), 'turn limit')
  card(p.art, 'art')
  if (p.timing !== undefined) {
    const timing = object(p.timing, 'timing', 'corp runner')
    for (const side of ['corp', 'runner'] as const) {
      if (timing[side] === undefined) continue
      const settings = object(timing[side], 'timing.' + side, 'manualWindows stops')
      require(settings.manualWindows === undefined || typeof settings.manualWindows === 'boolean', 'manual windows')
      if (settings.stops === undefined) continue
      require(isRecord(settings.stops), 'timing settings')
      for (const [name, mode] of Object.entries(settings.stops))
        require(typeof mode === 'string' && parseStop('stop/' + name + '/' + mode, side), 'timing setting')
    }
  }
  // Keep the editor's two slots stable, including a lone hint in slot two.
  // Official entries still need both hints and an explanation.
  const optionalNotes = mode !== 'catalog'
  if (optionalNotes && p.insight === undefined) p.insight = ''
  require(prose(p.insight, optionalNotes), 'insight')
  const hints = items(p.hints, 'hints', optionalNotes ? 0 : 2, 2)
  for (const hint of hints) require(prose(hint, optionalNotes), 'hint')
  p.hints = [hints[0] ?? '', hints[1] ?? '']
  function decision(value: unknown, field: string, side: Side) {
    require(isRecord(value), field)
    const { variant, ...input } = value
    require(variant === undefined || typeof variant === 'string' && /^[a-f0-9]{32}$/.test(variant), field + ' variant')
    let move: PlaybackMove
    try { move = readPlaybackMove(input) }
    catch { throw Error(label + ' · Invalid ' + field + '. Expected a structured replay move.') }
    require(move.kind !== 'opening' && move.kind !== 'private' && move.kind !== 'legacy' && (draft || move.actor === side),
      field + '. Expected a decision by ' + side + '.')
    if (ignored) reportRemoved(input, move, field, ignored)
    return variant === undefined ? move : { ...move, variant }
  }
  function recordedMove(input: unknown, field: string, side: Side, legacy = false) {
    require(isRecord(input), field)
    const { resumeTiming, bundle, ...move } = input
    require(resumeTiming === undefined || !legacy && integer(resumeTiming, 2, currentSolutionVersion), field + ' timing version')
    if (bundle !== undefined) {
      const path = field + '.bundle'
      require(isRecord(bundle) && Object.keys(bundle).length === 1, path)
      function copy(value: unknown) {
        const ref = object(value, path, 'slot id')
        require(text(ref.slot, 128), path + ' slot')
        card(ref.id, path)
      }
      if ('runServer' in bundle || 'iceHost' in bundle || 'rigHost' in bundle || 'gripBreak' in bundle) {
        // Solver shortcuts are recorded as individual moves so each can
        // be rewound. Only the opponent script stores the whole intent.
        require(side !== p.side && (draft || side === 'runner'), path)
        if ('runServer' in bundle) require(serverId(bundle.runServer), path)
        else if ('rigHost' in bundle) copy(bundle.rigHost)
        else if ('iceHost' in bundle) {
          const host = object(bundle.iceHost, path, 'slot id')
          require(typeof host.slot === 'string' && /^(hq|rd|archives|remote[1-9]\d?)\.ice\.[1-9]\d*$/.test(host.slot), path)
          if (host.id !== undefined) card(host.id, path)
        } else {
          const b = object(bundle.gripBreak, path, 'ice subs cards')
          require(Array.isArray(b.subs), path)
          for (const sub of items(b.subs, path, 0, 512)) require(integer(sub, 0, 9999), path)
          if (b.subs.length) copy(b.ice)
          else require(b.ice === undefined, path)
          items(b.cards, path, 1, b.subs.length ? 512 : 1).forEach(copy)
        }
      } else if ('archives' in bundle) {
        require(side !== p.side && (draft || side === 'runner'), path)
        for (const v of items(bundle.archives, path, 1, 512)) {
          const pick = object(v, path, 'target source safe tools steal')
          copy(pick.target)
          if (pick.source !== undefined) copy(pick.source)
          require(typeof pick.safe === 'boolean' && (pick.steal === undefined || pick.steal === true), path)
          for (const t of items(pick.tools, path, 0, 512)) {
            const tool = object(t, path, 'slot id action price safe replace')
            copy({ slot: tool.slot, id: tool.id })
            require((tool.action === 'host' || tool.action === 'remove') &&
              integer(tool.price, 0, 9999) && typeof tool.safe === 'boolean' && typeof tool.replace === 'boolean', path)
          }
        }
      } else if ('orderKeys' in bundle || 'pickKeys' in bundle) {
        const key = 'orderKeys' in bundle ? 'orderKeys' : 'pickKeys'
        bundle[key] = items(bundle[key], path, 1, 512).map(m => {
          require(isRecord(m) && !('bundle' in m || 'resumeTiming' in m), path)
          return decision(m, path, side)
        })
      } else if ('reviewPrograms' in bundle) {
        if (bundle.reviewPrograms !== true) copy(bundle.reviewPrograms)
      } else if ('breakPlan' in bundle) {
        const b = object(bundle.breakPlan, path, 'ice subs')
        copy(b.ice)
        for (const sub of items(b.subs, path, 1, 512)) require(integer(sub, 0, 9999), path)
      } else {
        const targets = bundle.trashInstalled ?? bundle.discards
        require(Array.isArray(targets), path)
        items(targets, path, 'discards' in bundle ? 1 : 0, 512).forEach(copy)
      }
    }
    return { ...decision(move, field, side), ...(resumeTiming !== undefined && { resumeTiming }),
      ...(bundle !== undefined && { bundle }) }
  }
  const solver = p.side
  const sites = new Set<string>()
  const comparisons = ['equals', 'atLeast', 'atMost']
  // Keep fields from every variant until we've checked for mixed selectors.
  // A dropped card filter or group could change which plan gets priority.
  const selectorKeys = 'side resource zone server hosts start count card counter show uid mark any all ' + comparisons.join(' ')
  function selector(spec: Record<string, unknown>, field: string, live: boolean) {
    require(!('uid' in spec || 'mark' in spec), field + ' selector')
    if ('resource' in spec || 'side' in spec) {
      const { side, resource } = spec
      require(Object.keys(spec).every(k => k === 'resource' || k === 'side' || (live && comparisons.includes(k))), field + ' resource')
      require(side === 'runner' || side === 'corp', field + ' side')
      if (!live && resource === 'mark') require(side === 'runner' && (draft || markedServers(p as Puzzle).length === 1), field + ' marked server')
      else require(resource === 'credits' || resource === 'clicks' || (resource === 'tags' && side === 'runner'), field + ' resource')
      return
    }
    const zone = puzzleZones.find(z => z === spec.zone)
    require(zone, field + ' zone')
    const { server, start = 1, count, show, counter } = spec
    const site = serverZones.some(z => z === zone)
    if (site) require(serverId(server) && (draft || live || sites.has(server) || central(server)), field + ' server')
    else require(server === undefined, field + ' server')
    if (spec.hosts !== undefined) {
      require(site || zone === 'rig', field + ' host zone')
      for (const host of items(spec.hosts, field + '.hosts', 1, puzzleHostDepth)) {
        require(isRecord(host) && Object.keys(host).every(k => k === 'position' || k === 'id'), field + ' host')
        require(live && host.position === undefined || integer(host.position, 1, live ? 1000 : puzzleInstallLimit), field + ' host slot')
        if (host.id !== undefined) card(host.id, field + ' host')
      }
    }
    if (counter !== undefined) {
      const scored = zone === 'corpScored' || zone === 'runnerScored'
      require((site || zone === 'rig' || (live && scored)) && puzzleCounters.some(c => c === counter), field + ' counter')
    }
    if (live) {
      require(!('show' in spec), field + ' show')
      if ('card' in spec) card(spec.card, field)
      // Cards, servers and pile sizes can change before the reply.
      require(integer(start, 1, 1000) && (count === undefined || integer(count, 1, 1000)), field + ' range')
    } else {
      require(!('card' in spec || 'any' in spec || 'all' in spec || comparisons.some(k => k in spec)), field + ' selector')
      require(integer(start, 1, puzzlePileLimit) && (count === undefined || integer(count, 1, puzzlePileLimit - Number(start) + 1)), field + ' range')
      require(show === undefined || show === 'cards' || show === 'contents' || show === 'types' || show === 'count', field + ' format')
      if (counter !== undefined) require(show === undefined && (count === undefined || count === 1), field + ' counter')
      require(draft || intelSelection(p as Puzzle, spec as PuzzleSelection), field + ' range')
    }
  }
  function condition(input: unknown, field: string) {
    let nodes = 0
    function visit(entry: unknown, path: string, depth: number) {
      require(depth <= 4 && ++nodes <= 64, path + ' condition size')
      const group = isRecord(entry) && ('any' in entry || 'all' in entry)
      const rule = object(entry, path, group ? selectorKeys : selectorKeys + ' id position')
      if (group) {
        require(Object.keys(rule).length === 1, path + ' group')
        const key = 'any' in rule ? 'any' : 'all'
        const children = items(rule[key], path + '.' + key, 1, 8)
        for (const [i, child] of children.entries()) visit(child, path + '.' + key + '[' + i + ']', depth + 1)
        return
      }
      require(!('id' in rule || 'position' in rule), path + ' selector. Use card and start.')
      const ops = comparisons.filter(k => k in rule)
      require(ops.length === 1 && integer(rule[ops[0]], 0, 9999), path + ' comparison')
      selector(rule, path, true)
    }
    visit(input, field, 0)
  }
  const plans = new Set<string>()
  const alternatives = items(p.alternatives, 'alternatives', 0, 7)
  const recorded = p.decisions !== undefined
  const opponent = solver === 'corp' ? 'runner' : 'corp'
  // An editor can temporarily keep obsolete replies after a setup change.
  function validTurn(turn: unknown, active: unknown, complete: boolean) {
    const opening = !complete || (active === opponent && p.active === opponent)
    const limit = complete ? Number(p.turns ?? 1) - Number(active === opponent) : 5
    return integer(turn, opening ? 0 : 1, limit)
  }
  function distinct(key: string, index: number, prefix: string) {
    if (!draft && (checking === undefined || checking === index))
      require(!plans.has(key), prefix + 'duplicate opponent plan')
    plans.add(key)
  }
  function opponentDecision(entry: unknown, field: string, complete: boolean) {
    const rule = object(entry, field, 'at move when repeat')
    const w = object(rule.at, field + '.at', 'turn active phase window server ice position copy rezzed focus question clicks occurrence offer')
    require(w.active === 'runner' || w.active === 'corp', field + ' active seat')
    require(validTurn(w.turn, w.active, complete), field + ' turn')
    require(text(w.phase, 80) && integer(w.occurrence, 1, 400), field + ' moment')
    require(w.window === undefined || typeof w.window === 'string' && Object.hasOwn(stops, w.window), field + ' window')
    require(w.phase === 'action' ? integer(w.clicks, 0, 99) : w.clicks === undefined, field + ' clicks')
    if (w.server !== undefined) require(serverId(w.server), field + ' server')
    if (w.position !== undefined) require(w.server && integer(w.position, 1, 200), field + ' ice slot')
    if (w.copy !== undefined) require(w.server && typeof w.copy === 'string' && /^[A-Za-z0-9_-]{14}$/.test(w.copy), field + ' ice copy')
    if (w.ice !== undefined) card(w.ice, field, 'corp')
    if (w.focus !== undefined) card(w.focus, field)
    if (w.question !== undefined) require(w.phase === 'choice' && text(w.question, 512), field + ' question')
    if (w.rezzed !== undefined) require(w.rezzed === true && w.copy, field + ' rez state')
    if (w.offer !== undefined) require(w.window === 'approach-ice' && integer(w.offer, 2, 400), field + ' offer')
    if (rule.repeat !== undefined) require(rule.repeat === true && w.window === 'approach-ice' && w.copy, field + ' repeat')
    if (rule.when !== undefined) condition(rule.when, field + '.when')
    if (rule.move !== undefined) rule.move = recordedMove(rule.move, field + '.move', opponent)
  }
  let firstWindow: string | undefined
  function line(l: Record<string, unknown>, prefix: string, index: number) {
    const complete = !draft && (checking === undefined || checking === index)
    require(l.defense === undefined || l.defense === true, prefix + 'defense')
    require(Array.isArray(l.moves), prefix + 'moves')
    l.moves = items(l.moves, prefix + 'moves', 0, 300).map((m, i) => recordedMove(m, prefix + 'moves[' + i + ']', solver))
    const min = complete && alternatives.length ? 1 : 0
    require(recorded === (l.decisions !== undefined), prefix + 'mixed opponent plans')
    if (recorded) {
      require(l.replies === undefined && l.preferWhen === undefined, prefix + 'mixed opponent plans')
      // Solver forks may share all the same replies (including none). Both
      // recordings still have to verify against the other lines.
      const rules = items(l.decisions, prefix + 'decisions', 0, 24)
      rules.forEach((rule, i) => opponentDecision(rule, prefix + 'decisions[' + i + ']', complete))
      distinct(stableJSON([rules, l.moves]), index, prefix)
      return
    }
    const windows: Record<string, PlaybackMove> = {}
    let opening: string | undefined
    for (const [i, entry] of items(l.replies, prefix + 'replies', min, 24).entries()) {
      const field = prefix + 'replies[' + i + ']'
      const r = object(entry, field, 'turn clicks move')
      require(validTurn(r.turn, opponent, complete) && integer(r.clicks, 1, 12), field + ' action window')
      const key = r.turn + '/' + r.clicks
      opening ??= key
      require(!windows[key], field + ' duplicate action window')
      windows[key] = r.move = recordedMove(r.move, field + '.move', opponent, true)
    }
    distinct(stableJSON(windows), index, prefix)
    firstWindow ??= opening
    if (!draft && opening) require(opening === firstWindow, prefix + 'first reply window')
    if (l.preferWhen !== undefined) {
      require(draft || alternatives.length, prefix + 'preferWhen without alternatives')
      condition(l.preferWhen, prefix + 'preferWhen')
    }
  }
  try {
    line(p, '', 0)
    for (const [i, entry] of alternatives.entries()) {
      const field = 'alternatives[' + i + ']'
      const other = object(entry, field, 'moves replies preferWhen decisions defense')
      line(other, field + '.', i + 1)
    }
  } catch (error) {
    if (mode === 'authored') throw new Invalid('This line needs a different opening or reply.')
    throw error
  }

  const t = object(p.target, 'target', 'kind card count server')
  const agenda = t.kind === (p.side === 'runner' ? 'steal' : 'score')
  const trash = t.kind === 'trash'
  require(agenda || trash || t.kind === 'points' || (p.side === 'corp' && t.kind === 'flatline'), 'target kind')
  if (t.server !== undefined) require(agenda && serverId(t.server), 'target server')
  if (t.count !== undefined) require((agenda || trash) && integer(t.count, 1), 'target count')
  if (t.card !== undefined) {
    require(agenda || trash, 'target card')
    card(t.card, 'target', trash && p.side === 'corp' ? 'runner' : 'corp', agenda ? ['agenda'] : undefined)
  }

  for (const side of ['corp', 'runner'] as const) {
    const seat = object(p[side], side, 'identity credits tags hand deck discard scored other')
    marked(seat.identity, side, side, 'identity')
    require(integer(seat.credits, 0, 999), side + ' credits')
    if (seat.tags !== undefined) require(side === 'runner' && integer(seat.tags), 'tags')
    for (const field of ['hand', 'deck', 'discard']) {
      for (const value of items(seat[field], field)) {
        const slot = side === 'corp' && field === 'discard' && typeof value !== 'string'
          ? object(value, field, 'id faceup') : { id: value }
        if ('faceup' in slot) require(typeof slot.faceup === 'boolean', field + ' face')
        require(card(slot.id, field, side).type !== 'identity', field + ' card')
      }
    }
    for (const id of items(seat.scored, 'scored')) marked(id, 'scored', 'corp', 'agenda')
    for (const value of items(seat.other, 'other')) {
      const slot = object(value, 'other', 'id marks')
      require(card(slot.id, 'other', side).type !== 'identity', 'removed card')
      require(object(slot.marks, 'other.marks', 'removed').removed === 1, 'removed card')
    }
  }
  slots(p.rig, 'rig', 'runner', rigTypes)
  for (const v of items(p.servers, 'servers', 0, puzzleServerLimit)) {
    const s = object(v, 'server', 'id ice root')
    require(serverId(s.id) && !sites.has(s.id), 'server ID')
    sites.add(s.id)
    slots(s.ice, s.id, 'corp', ['ice'])
    const root = slots(s.root, s.id, 'corp', rootTypes(s.id))
    require(root.filter(c => c.type !== 'upgrade').length <= 1, s.id + ' contents')
  }
  const used = new Set<string>()
  if (p.abilitiesUsed !== undefined) {
    const copies = positionCopies<Slot>(p as Puzzle, hostedCards)
    for (const [i, use] of items(p.abilitiesUsed, 'abilitiesUsed', 0, 512).entries()) {
      const field = 'abilitiesUsed[' + i + ']'
      const { copy, mode, count } = object(use, field, 'copy mode count')
      require(typeof copy === 'string' && integer(count, 1), field)
      const slot = copies.get(copy)
      const action = slot && turnActions[idOf(slot)]?.find(a => a.mode === mode)
      require(action, field + ' ability')
      const key = abilityKind(copy, action.mode)
      require(!used.has(key), field + ' duplicate')
      used.add(key)
    }
  }
  if (p.flags !== undefined) {
    // A remote may have disappeared after a run. Keep its history.
    require(isRecord(p.flags), 'flags')
    const servers = new Set(Object.keys(p.flags).map(k => k.split(':')[1]).filter(serverId))
    const { current, previous } = turnHistory([...servers])
    const counts = [...actionHistory, ...current, ...previous].map(f => f.key)
    const flags = object(p.flags, 'flags', 'acted actions distinct mark:hq mark:rd mark:archives ' + counts.join(' '))
    for (const [key, n] of Object.entries(flags)) {
      const limit = key === 'actions' ? 99 * (actionHistory.length + 1 + used.size)
        : key === 'resourceActions' ? 99 * (1 + used.size) : key === 'distinct' ? 99 + used.size : 99
      require(integer(n, 0, limit), 'flag ' + key)
    }
  }
  for (const [i, entry] of items(p.intel, 'intel', 0, puzzleIntelLimit).entries()) {
    const field = 'intel[' + i + ']'
    if (typeof entry === 'string') {
      require(prose(entry, draft) && (draft || !/\{\w+\}/.test(entry)), field + ' note')
      continue
    }
    selector(object(entry, field, selectorKeys), field, false)
  }
}

// Browser drafts can contain unfinished prose, outdated intel ranges or a
// line from the previous position. Structural and inventory limits still
// apply before the engine sees any user-supplied position.
export function validateDraft(input: unknown): PublishedPuzzle {
  check(isRecord(input), 'Invalid puzzle')
  const p = structuredClone(input)
  const ignored = new Set<string>()
  try { validate(p, 'draft', ignored) }
  catch { throw new Invalid('Invalid puzzle') }
  const { installed, total } = authorCardCounts(p)
  check(!ignored.size && installed <= puzzleAuthorLimits.installed && total <= puzzleAuthorLimits.total, 'Invalid puzzle')
  return p
}

function verifyAll(p: PublishedPuzzle, edition?: string) {
  check(!p.defense || p.alternatives?.some(l => !l.defense),
    'Complete the puzzle and record a winning solution before sharing.')
  for (let i = 0; i <= (p.alternatives?.length ?? 0); i++) verifyPuzzleLine(p, i, edition)
}

export function checkAuthoredSolution(p: PublishedPuzzle, edition: string, line?: number) {
  check(p.title.trim(), 'Add a title to your puzzle.')
  try { validate(structuredClone(p), 'authored', undefined, line) }
  catch (error) {
    if (error instanceof Invalid) throw error
    throw new Invalid('Check the starting intel.')
  }
  if (line !== undefined) verifyPuzzleLine(p, line, edition)
  else verifyAll(p, edition)
}

export function checkPuzzle(input: unknown, ignored?: Set<string>): PublishedPuzzle {
  if (!isRecord(input)) throw Error('Expected a single puzzle object')
  const p = structuredClone(input)
  validate(p, 'catalog', ignored)
  verifyAll(p)
  return p
}
