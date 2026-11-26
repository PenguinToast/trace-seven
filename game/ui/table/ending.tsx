import { useState, type ReactNode } from 'react'
import { cards } from '../../catalog.ts'
import { Details, Modal, text } from '../shared.tsx'
import type { MissionView, View } from '../../types.ts'
import { goal } from '../../story/setup.ts'
import './ending.css'

const quantity = (n: number, unit: string) => n + ' ' + unit + (n === 1 ? '' : 's')
type Cause = { source?: string; message: ReactNode }

function completed({ id, progress: [a, b] }: MissionView): string {
  switch (id) {
    case 'receipt':
      return 'The Runner breached HQ, then Archives.'
    case 'terms':
      return 'The Runner breached R&D in ' + a + ' different rounds.'
    case 'license':
      return 'The Runner breached HQ and ended the turn untagged with ' + quantity(a, 'point') + '.'
    case 'line':
      return 'The Corp scored an agenda in a remote protected by ice.'
    case 'clinic':
    case 'vault':
      return 'The Corp held ' + (id === 'vault' ? 'HQ' : 'R&D') + ' for ' + a + ' Runner turns.'
    case 'photo':
      return 'Archives held ' + a + ' cards when the Runner breached it.'
    case 'fraud':
      return 'The Corp gave the Runner ' + a + ' tags and scored ' + quantity(b, 'agenda') + '.'
    case 'envelopes':
      return 'The Runner stole or trashed a card in each of ' + a + ' remotes.'
    case 'ballots':
      return 'The Corp scored agendas in ' + a + ' different remotes.'
    case 'renew':
      return 'The Runner breached all three centrals and reached ' + goal.renew + ' agenda points.'
    case 'seal':
      return 'The Corp reached ' + goal.seal + ' points before a third breach of Archives.'
  }
}

// Old frames stopped before trashing damage cards. Their last grip count
// and final damage line are reliable. Never infer a source from the last
// card played: reactions and delayed effects can come from another card.
function recordedFlatline(v: View): View['flatline'] {
  const hit = /^Runner suffers (\d+) (net|meat|core) damage$/.exec(v.log.at(-2) ?? '')
  if (hit && +hit[1] > v.runner.hand.length) {
    const tags = v.runner.tags ?? 0
    // An immediately preceding score with the printed on-score effect,
    // its tag condition and matching damage is identifiable in older games.
    const orbital =
      tags > 0 &&
      hit[1] === '4' &&
      hit[2] === 'meat' &&
      v.log.at(-3) === 'Corp scores Orbital Superiority · 2 points'
    return {
      kind: 'damage',
      amount: +hit[1],
      type: hit[2] as 'net' | 'meat' | 'core',
      grip: v.runner.hand.length,
      tags,
      source: orbital ? 'orbital_superiority' : undefined,
    }
  }
  if (v.runner.handSize < 0) return { kind: 'handSize', limit: v.runner.handSize }
}

function cause(v: View): Cause {
  const runner = v.side === 'runner'
  const who = runner ? 'You' : 'The Runner'
  const whose = runner ? 'your' : 'their'
  if (v.reason === 'Flatline') {
    const hit = v.flatline ?? recordedFlatline(v)
    if (hit?.kind === 'damage') {
      const tags = quantity(hit.tags, 'tag')
      const damage = <b className="fatalAmount" data-damage={hit.type}>{hit.amount} {hit.type} damage</b>
      if (hit.source === 'orbital_superiority' && hit.tags) {
        const grip = hit.grip ? 'held only ' + quantity(hit.grip, 'card') : 'was empty'
        return {
          source: hit.source,
          message: <>{who} had {tags} when the Corp scored this agenda, triggering {damage}. {runner ? 'Your' : 'The Runner’s'} grip {grip}.</>,
        }
      }
      const hand = hit.grip
        ? 'only ' + quantity(hit.grip, 'card') + ' in ' + whose + ' grip'
        : 'an empty grip'
      const unknown = v.flatline
        ? ' The source is hidden in this view.'
        : ' This recording doesn’t name the damage source.'
      return {
        source: hit.source,
        message: <>{who} took {damage} with {hand}.{!hit.source && unknown}</>,
      }
    }
    if (hit?.kind === 'handSize')
      return {
        message:
          'The Runner’s maximum hand size was ' +
          hit.limit +
          ' at discard. A limit below zero causes a flatline.',
      }
  }
  if (v.reason === 'Agenda points' && v.winner) {
    const w = v[v.winner],
      corp = v.winner === 'corp'
    const actor = corp ? 'The Corp' : 'The Runner'
    const decisive = v.agendaWin
    if (decisive) {
      const server = v.servers.find((s) => s.id === decisive.from)?.label
      const move = (corp ? 'scored' : 'stole') + ' this agenda' + (server ? ' from ' + server : '')
      return {
        source: decisive.source,
        message: `${actor} ${move}, going from ${decisive.previous} to ${w.points} points. The target was ${w.goal}.`,
      }
    }
    return { message: `${actor} reached ${w.points} agenda points. The target was ${w.goal}.` }
  }
  if (v.reason === 'R&D exhausted') {
    const remaining = v.corp.deck
    return {
      message: v.failedDraw
        ? 'The Corp had to draw ' + quantity(v.failedDraw, 'card') + ' with ' + remaining + ' left in R&D.'
        : 'The Corp had to draw more cards than remained in R&D.',
    }
  }
  if (v.reason === 'Mission complete' && v.mission) return { message: completed(v.mission) }
  if (v.reason?.startsWith('Mission failed · ')) {
    if (v.reason.endsWith('Six o’clock') && v.mission) {
      const deadline = `The deadline passed at the end of turn ${v.turn}.`
      if (v.mission.id === 'seal')
        return { message: `${deadline} The Corp had ${v.corp.points} of the ${goal.seal} points needed.` }
      const centrals = v.mission.progress.slice(0, 3).filter(Boolean).length
      return {
        message: `${deadline} The Runner breached ${centrals}/3 centrals and had ${v.runner.points} agenda points. All 3 centrals and ${goal.renew} points were required.`,
      }
    }
    return { message: v.reason.slice('Mission failed · '.length) + '.' }
  }
  if (v.reason === 'Concession')
    return { message: (v.winner === 'runner' ? 'The Corp' : 'The Runner') + ' conceded.' }
  if (v.reason === 'Three assassination agendas')
    return { source: 'jeitinho', message: 'The Runner scored a third assassination agenda.' }
  if (v.reason === cards.superdeep_borehole.title)
    return {
      source: 'superdeep_borehole',
      message: 'The Corp took the last bad publicity counter from this asset.',
    }
  return { message: text(v.log.at(-2) ?? v.reason ?? 'Match ended') }
}

export function Ending({ view }: { view: View }) {
  const [inspect, setInspect] = useState(false)
  const { message, source } = cause(view)
  const card = source && cards[source]
  return (
    <section className="ending" aria-label="Match outcome">
      <div className="endingScore" aria-label="Agenda points">
        <b>Corp {view.corp.points}</b>
        <span>Agenda points</span>
        <b>Runner {view.runner.points}</b>
      </div>
      {card ? (
        <button className="decisive" data-preview={card.art} aria-haspopup="dialog" onClick={() => setInspect(true)}>
          <img src={card.art} alt="" />
          <span>
            <strong>
              {card.title} <span aria-hidden="true">↗</span>
            </strong>
            {message}
          </span>
        </button>
      ) : (
        <p className="decisive">{message}</p>
      )}
      {card && inspect && (
        <Modal close={() => setInspect(false)} wide>
          <Details card={card} />
        </Modal>
      )}
    </section>
  )
}
