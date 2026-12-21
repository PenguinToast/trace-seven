import { openSync, writeFileSync, closeSync } from 'node:fs'

function visible(view) {
  return [
    view.corp.identity, view.runner.identity, ...view[view.side].hand, ...view.rig,
    ...view.corp.scored, ...view.runner.scored, ...view.servers.flatMap(s => [...s.ice, ...s.root]),
  ].map(p => p.id).filter(Boolean)
}

// A run can trigger a hidden card before the acting seat sees it. Passive
// cards may also have no activation at all. Exercise an installation,
// play or identity turn for designs without a face or an attributed move.
async function coverCards(cards, missing, emit) {
  const { table, corp, runner } = await import('../matches/agenda.ts')
  const { move } = await import('../matches/driver.ts')
  for (const id of missing) {
    const { type, side } = cards[id]
    const seat = { ...(side === 'corp' ? corp : runner), credits: 30 }
    if (type === 'identity') seat.identity = id
    else seat.hand = [id]
    // Supply a host for hardware requiring an installed icebreaker.
    const g = table(side, { [side]: seat, rig: ['corroder'], servers: [{ id: 'hq', ice: ['ice_wall'] }] })
    const view = g.project(side)
    const action = view.actions.find(a => a.id === id) ??
      (type === 'identity' && view.actions.find(a => a.kind === 'credit'))
    if (!action || !visible(view).includes(id)) throw Error('No playable board for ' + id)
    const row = {
      key: action.key, file: 'tests/audit/matchBoards.mjs', test: id + ' board', effects: [],
      designs: [id], view: JSON.stringify(view),
    }
    move(g, action)
    emit(row)
  }
}

// --boards consumes only the live half of synthetic matches. Never read
// player saves or combine the two seats' private projections.
export function collector(path) {
  if (!path) throw Error('Use --boards <new JSONL file>')
  const fd = openSync(path, 'wx', 0o600)
  const represented = new Set()
  const shown = new Set()
  const actionOnly = new Map()
  let count = 0
  function emit({ view, ...rest }) {
    // The view was serialized before submission. Some nested fields are
    // references to live objects which can change during resolution.
    const parsed = JSON.parse(view)
    for (const id of visible(parsed)) shown.add(id)
    writeFileSync(fd, JSON.stringify({ ...rest, view: parsed }) + '\n')
    count++
  }
  return {
    start(view, key, plan, { file, name }) {
      const action = view.actions.find(a => a.key === key)
      if (!action || !file.startsWith('tests/matches/')) throw Error('Expected a synthetic board action')
      return { key, plan, file, test: name, effects: [], designs: action.id ? [action.id] : [], view: JSON.stringify(view) }
    },
    finish(row, answer) {
      const [acted] = row.designs
      if (!answer && !row.effects.length) {
        if (acted && !represented.has(acted) && !actionOnly.has(acted)) actionOnly.set(acted, row)
        return
      }
      const ids = new Set(row.designs)
      if (answer) {
        row.answer = answer.split('\t')
        ids.add(row.answer[0].split('/')[0])
      }
      for (const effect of row.effects) ids.add(effect.split('/')[0])
      for (const id of ids) {
        represented.add(id)
        actionOnly.delete(id)
      }
      row.designs = [...ids]
      emit(row)
    },
    async close(cards) {
      for (const [id, row] of actionOnly) {
        if (!cards[id]?.formats.includes('unlimited')) continue
        represented.add(id)
        emit(row)
      }
      const all = Object.keys(cards).filter(id => cards[id].formats.includes('unlimited'))
      const missing = all.filter(id => !represented.has(id) || !shown.has(id))
      try {
        await coverCards(cards, missing, emit)
        console.log(count, 'synthetic boards covering', all.length, 'constructed designs, including', missing.length, 'supplemental moves')
      } finally {
        closeSync(fd)
      }
    },
  }
}
