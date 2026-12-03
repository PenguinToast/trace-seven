import { useCardArt } from '../cards/artwork.ts'
import { winCondition } from '../../outcomes.ts'
import { useState, type ReactNode } from 'react'
import { cards } from '../../catalog.ts'
import { Details, Modal, text } from '../shared.tsx'
import { Glyph } from '../icons.tsx'
import type { MissionView, View } from '../../types.ts'
import type { Exercise } from '../../story/course.ts'
import { goal } from '../../story/setup.ts'
import './ending.css'

const quantity = (n: number, unit: string) => n + ' ' + unit + (n === 1 ? '' : 's')
type Cause = { source?: string; message: ReactNode }

function completed({ id, progress: [a, b] }: MissionView): string {
  switch (id) {
    case 'theft':
      return 'The Runner earned their first agenda points.'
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

// Taking over early can change which agendas the student finds. Only
// name a breakdown if the cards in the score area explain the total.
function thefts({ points, scored }: View['runner']) {
  if (!points) return ''
  const stolen = scored.map(f => cards[f.id ?? ''])
  if (stolen.length > 2 || stolen.some(c => c?.points == null) ||
      stolen.reduce((total, c) => total + (c.points ?? 0), 0) !== points)
    return ' You finished with ' + quantity(points, 'point') + '.'
  return ' You stole ' + stolen.map(c => c.title + ' for ' + quantity(c.points!, 'point')).join(' and ') + '.'
}

function lessonGoal(v: View, lesson: Exercise): Cause | undefined {
  switch (v.mission?.id) {
    case 'theft':
      return {
        source: v.runner.scored[0]?.id,
        message: 'You stole ' + quantity(v.runner.points, 'point') + '. The Corp can’t score this copy. One theft finishes this lesson. In a standard game, you keep going until one side reaches 7.',
      }
    case 'receipt':
      return { message: 'You got into HQ and then Archives.' + (lesson.key === 'runnerBreakers'
        ? ' Before discarding a breaker, check that you still have a way past barriers, code gates and sentries.'
        : thefts(v.runner) + ' Those two runs finish the lesson. In a standard game, you play to 7 points.') }
    case 'line': {
      const agenda = v.corp.scored.length === 1 ? v.corp.scored[0].id : undefined
      return {
        source: agenda,
        message: 'You scored ' + (agenda ? 'this agenda for ' + quantity(v.corp.points, 'point') : 'an agenda')
          + ' in a server guarded by ice. That finishes this lesson. In a standard game, you can use that server again as you work toward 7 points.',
      }
    }
    case 'terms':
      return { message: `You got into R&D on ${v.mission.progress[0]} different turns. Start a run from Conduit to see an extra card for each counter already on it.` }
    case 'license':
      return { message: `You got into HQ and ended the turn with ${quantity(v.runner.points, 'point')} and no tags. That leaves the Corp unable to play End of the Line until you’re tagged again.` }
  }
}

function cause(v: View, lesson?: Exercise): Cause {
  const condition = winCondition(v)
  const runner = v.side === 'runner'
  const who = runner ? 'You' : 'The Runner'
  const whose = runner ? 'your' : 'their'
  if (condition === 'flatline') {
    const hit = v.flatline
    if (!hit) return { message: 'The Runner flatlined. This recording has no detailed outcome. Check the final moves in the match log.' }
    if (hit?.kind === 'damage') {
      const tags = quantity(hit.tags, 'tag')
      const damage = <b className="fatalAmount" data-damage={hit.type}>{hit.amount} {hit.type} damage</b>
      if (lesson && hit.source === 'end_of_the_line') return {
        source: hit.source,
        message: <>The Corp removed a tag to play this card. The Runner took {damage} with only {quantity(hit.grip, 'card')} in hand. That’s a flatline. The Corp wins immediately.</>,
      }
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
      return {
        source: hit.source,
        message: <>{who} took {damage} with {hand}.{!hit.source && ' This view doesn’t identify the source.'}</>,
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
  if (condition === 'points' && v.winner) {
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
  if (condition === 'exhaustion') {
    const remaining = v.corp.deck
    return {
      message: v.failedDraw
        ? 'The Corp had to draw ' + quantity(v.failedDraw, 'card') + ' with ' + remaining + ' left in R&D.'
        : 'The Corp had to draw more cards than remained in R&D.',
    }
  }
  if (condition === 'missionComplete' && v.mission)
    return (lesson && lessonGoal(v, lesson)) ?? { message: completed(v.mission) }
  if (condition === 'missionDeadline' || condition === 'missionBreach') {
    if (condition === 'missionDeadline' && v.mission) {
      const deadline = `The deadline passed at the end of turn ${v.turn}.`
      if (v.mission.id === 'seal')
        return { message: `${deadline} The Corp had ${v.corp.points} of the ${goal.seal} points needed.` }
      const centrals = v.mission.progress.slice(0, 3).filter(Boolean).length
      return {
        message: `${deadline} The Runner breached ${centrals}/3 centrals and had ${v.runner.points} agenda points. All 3 centrals and ${goal.renew} points were required.`,
      }
    }
    if (condition === 'missionBreach' && v.mission) {
      const [target] = v.mission.targets
      const site = v.servers.find(s => s.id === target)
      const count = v.mission.progress[1]
      if (site && count) return { message: `The Runner breached ${site.label} ${quantity(count, 'time')}.` }
    }
    return { message: (v.reason ?? 'Mission failed') + '.' }
  }
  if (condition === 'concession')
    return { message: (v.winner === 'runner' ? 'The Corp' : 'The Runner') + ' conceded.' }
  if (condition === 'jeitinho')
    return { source: 'jeitinho', message: 'The Runner scored a third assassination agenda.' }
  if (condition === 'superdeep_borehole')
    return {
      source: 'superdeep_borehole',
      message: 'The Corp took the last bad publicity counter from this asset.',
    }
  return { message: text(v.reason ?? 'Match ended') }
}

export function Ending({ view, lesson }: { view: View; lesson?: Exercise }) {
  const cardArt = useCardArt()
  const [inspect, setInspect] = useState(false)
  const { message, source } = cause(view, lesson)
  const card = source && cards[source]
  return (
    <section className="ending" aria-label="Match outcome">
      <div className="endingScore" aria-label="Agenda points">
        <b data-side="corp">Corp {view.corp.points}</b>
        <span>Agenda points</span>
        <b data-side="runner">Runner {view.runner.points}</b>
      </div>
      {card ? (
        <button className="decisive" data-card={card.id} data-preview={cardArt(card.art)} aria-haspopup="dialog" onClick={() => setInspect(true)}>
          <img src={cardArt(card.art)} alt="" />
          <span>
            <strong>
              {card.title} <span aria-hidden="true"><Glyph name="launch" /></span>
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
