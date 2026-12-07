import { useLanguage } from '../i18n/language.tsx'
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
type Language = ReturnType<typeof useLanguage>
type Translate = Language['t']
type Cause = { source?: string; message: ReactNode }

function fill(sentence: string, values: Record<string, string | number>) {
  return sentence.replace(/\{(\w+)\}/g, (slot, name) => String(values[name] ?? slot))
}

function completed({ id, progress: [a, b] }: MissionView, t: Translate): string {
  switch (id) {
    case 'theft':
      return t('The Runner earned their first agenda points.')
    case 'receipt':
      return t('The Runner breached HQ, then Archives.')
    case 'terms':
      return fill(t('The Runner breached R&D in {rounds} different rounds.'), { rounds: a })
    case 'license':
      return fill(t('The Runner breached HQ and ended the turn untagged with {points}.'), { points: t(quantity(a, 'point')) })
    case 'line':
      return t('The Corp scored an agenda in a remote protected by ice.')
    case 'clinic':
    case 'vault':
      return fill(t('The Corp held {server} for {turns} Runner turns.'), { server: t(id === 'vault' ? 'HQ' : 'R&D'), turns: a })
    case 'photo':
      return fill(t('Archives held {cards} cards when the Runner breached it.'), { cards: a })
    case 'fraud':
      return fill(t('The Corp gave the Runner {tags} tags and scored {agendas}.'), { tags: a, agendas: t(quantity(b, 'agenda')) })
    case 'envelopes':
      return fill(t('The Runner stole or trashed a card in each of {n} remotes.'), { n: a })
    case 'ballots':
      return fill(t('The Corp scored agendas in {n} different remotes.'), { n: a })
    case 'renew':
      return fill(t('The Runner breached all three centrals and reached {points} agenda points.'), { points: goal.renew })
    case 'seal':
      return fill(t('The Corp reached {points} points before a third breach of Archives.'), { points: goal.seal })
  }
}

// Taking over early can change which agendas the student finds. Only
// name a breakdown if the cards in the score area explain the total.
function thefts({ points, scored }: View['runner'], { t, card }: Language) {
  if (!points) return ''
  const stolen = scored.map(f => cards[f.id ?? ''])
  if (stolen.length > 2 || stolen.some(c => c?.points == null) ||
      stolen.reduce((total, c) => total + (c.points ?? 0), 0) !== points)
    return fill(t('You finished with {points}.'), { points: t(quantity(points, 'point')) })
  const [first, second] = stolen.map(c => fill(t('{name} for {points}'), {
    name: card(c).title, points: t(quantity(c.points!, 'point')),
  }))
  return second ? fill(t('You stole {first} and {second}.'), { first, second }) : fill(t('You stole {first}.'), { first })
}

function lessonGoal(v: View, lesson: Exercise, language: Language): Cause | undefined {
  const { t, title } = language
  switch (v.mission?.id) {
    case 'theft':
      return {
        source: v.runner.scored[0]?.id,
        message: fill(t('You stole {points}. The Corp can’t score this copy. One theft finishes this lesson. In a standard game, you keep going until one side reaches 7.'),
          { points: t(quantity(v.runner.points, 'point')) }),
      }
    case 'receipt':
      return { message: [
        t('You got into HQ and then Archives.'),
        ...(lesson.key === 'runnerBreakers'
          ? [t('Before discarding a breaker, check that you still have a way past barriers, code gates and sentries.')]
          : [thefts(v.runner, language), t('Those two runs finish the lesson. In a standard game, you play to 7 points.')]),
      ].filter(Boolean).join(' ') }
    case 'line': {
      const agenda = v.corp.scored.length === 1 ? v.corp.scored[0].id : undefined
      return {
        source: agenda,
        message: (agenda
          ? fill(t('You scored this agenda for {points} in a server guarded by ice.'), { points: t(quantity(v.corp.points, 'point')) })
          : t('You scored an agenda in a server guarded by ice.')) + ' ' +
          t('That finishes this lesson. In a standard game, you can use that server again as you work toward 7 points.'),
      }
    }
    case 'terms':
      return { message: fill(t('You got into R&D on {turns} different turns. Start a run from {card} to see an extra card for each counter already on it.'),
        { turns: v.mission.progress[0], card: title({ id: 'conduit' }) }) }
    case 'license':
      return { message: fill(t('You got into HQ and ended the turn with {points} and no tags. That leaves the Corp unable to play {card} until you’re tagged again.'),
        { points: t(quantity(v.runner.points, 'point')), card: title({ id: 'end_of_the_line' }) }) }
  }
}

function cause(v: View, language: Language, lesson?: Exercise): Cause {
  const { t } = language
  const condition = winCondition(v)
  const runner = v.side === 'runner'
  if (condition === 'flatline') {
    const hit = v.flatline
    if (!hit) return { message: t('The Runner flatlined. This recording has no detailed outcome. Check the final moves in the match log.') }
    if (hit.kind === 'damage') {
      const cards = t(quantity(hit.grip, 'card'))
      // Keep the highlighted damage inside a sentence whose order the locale controls.
      const hitText = (sentence: string) => {
        const [before, after] = sentence.split('{damage}')
        return <>{before}<b className="fatalAmount" data-damage={hit.type}>{t(hit.amount + ' ' + hit.type + ' damage')}</b>{after}</>
      }
      if (lesson && hit.source === 'end_of_the_line') return {
        source: hit.source,
        message: hitText(fill(t('The Corp removed a tag to play this card. The Runner took {damage} with only {cards} in hand. That’s a flatline. The Corp wins immediately.'), { cards })),
      }
      if (hit.source === 'orbital_superiority' && hit.tags) {
        const tags = t(quantity(hit.tags, 'tag'))
        const trigger = t(runner ? 'You had {tags} when the Corp scored this agenda, triggering {damage}.' :
          'The Runner had {tags} when the Corp scored this agenda, triggering {damage}.')
        return {
          source: hit.source,
          message: <>{hitText(fill(trigger, { tags }))} {hit.grip
            ? fill(t(runner ? 'Your grip held only {cards}.' : 'The Runner’s grip held only {cards}.'), { cards })
            : t(runner ? 'Your grip was empty.' : 'The Runner’s grip was empty.')}</>,
        }
      }
      const fatal = hit.grip
        ? t(runner ? 'You took {damage} with only {cards} in your grip.' : 'The Runner took {damage} with only {cards} in their grip.')
        : t(runner ? 'You took {damage} with an empty grip.' : 'The Runner took {damage} with an empty grip.')
      return {
        source: hit.source,
        message: <>{hitText(fill(fatal, { cards }))}{!hit.source && ' ' + t('This view doesn’t identify the source.')}</>,
      }
    }
    if (hit.kind === 'handSize')
      return { message: fill(t('The Runner’s maximum hand size was {limit} at discard. A limit below zero causes a flatline.'), { limit: hit.limit }) }
  }
  if (condition === 'points' && v.winner) {
    const w = v[v.winner], corp = v.winner === 'corp'
    const decisive = v.agendaWin
    if (decisive) {
      const server = v.servers.find(s => s.id === decisive.from)?.label
      const move = server
        ? t(corp ? 'The Corp scored this agenda from {server}, going from {old} to {points} points.' :
          'The Runner stole this agenda from {server}, going from {old} to {points} points.')
        : t(corp ? 'The Corp scored this agenda, going from {old} to {points} points.' :
          'The Runner stole this agenda, going from {old} to {points} points.')
      return {
        source: decisive.source,
        message: fill(move, { old: decisive.previous, points: w.points, server: server ? t(server) : '' }) +
          ' ' + fill(t('The target was {goal}.'), { goal: w.goal }),
      }
    }
    return { message: fill(t('{side} reached {points} agenda points. The target was {goal}.'),
      { side: t(corp ? 'The Corp' : 'The Runner'), points: w.points, goal: w.goal }) }
  }
  if (condition === 'exhaustion') {
    return {
      message: v.failedDraw
        ? fill(t('The Corp had to draw {cards} with {left} left in R&D.'), { cards: t(quantity(v.failedDraw, 'card')), left: v.corp.deck })
        : t('The Corp had to draw more cards than remained in R&D.'),
    }
  }
  if (condition === 'missionComplete' && v.mission)
    return (lesson && lessonGoal(v, lesson, language)) ?? { message: completed(v.mission, t) }
  if (condition === 'missionDeadline' || condition === 'missionBreach') {
    if (condition === 'missionDeadline' && v.mission) {
      const deadline = fill(t('The deadline passed at the end of turn {turn}.'), { turn: v.turn })
      if (v.mission.id === 'seal')
        return { message: deadline + ' ' + fill(t('The Corp had {points} of the {goal} points needed.'), { points: v.corp.points, goal: goal.seal }) }
      const centrals = v.mission.progress.slice(0, 3).filter(Boolean).length
      return {
        message: deadline + ' ' + fill(t('The Runner breached {centrals}/3 centrals and had {points} agenda points. All 3 centrals and {goal} points were required.'),
          { centrals, points: v.runner.points, goal: goal.renew }),
      }
    }
    if (condition === 'missionBreach' && v.mission) {
      const [target] = v.mission.targets
      const site = v.servers.find(s => s.id === target)
      const count = v.mission.progress[1]
      if (site && count) return { message: fill(t('The Runner breached {server} {times} times.'), { server: t(site.label), times: count }) }
    }
    return { message: t(v.reason ?? 'Mission failed') + '.' }
  }
  if (condition === 'concession')
    return { message: t(v.winner === 'runner' ? 'The Corp conceded.' : 'The Runner conceded.') }
  if (condition === 'jeitinho')
    return { source: 'jeitinho', message: t('The Runner scored a third assassination agenda.') }
  if (condition === 'superdeep_borehole')
    return {
      source: 'superdeep_borehole',
      message: t('The Corp took the last bad publicity counter from this asset.'),
    }
  return { message: text(t(v.reason ?? 'Match ended')) }
}

export function Ending({ view, lesson }: { view: View; lesson?: Exercise }) {
  const language = useLanguage()
  const { t, card: localize } = language
  const cardArt = useCardArt()
  const [inspect, setInspect] = useState(false)
  const { message, source } = cause(view, language, lesson)
  const card = source && cards[source]
  return (
    <section className="ending" aria-label={t('Match outcome')}>
      <div className="endingScore" aria-label={t('Agenda points')}>
        <b data-side="corp">{t('Corp')} {view.corp.points}</b>
        <span>{t('Agenda points')}</span>
        <b data-side="runner">{t('Runner')} {view.runner.points}</b>
      </div>
      {card ? (
        <button className="decisive" data-card={card.id} data-preview={cardArt(card.art)} aria-haspopup="dialog" onClick={() => setInspect(true)}>
          <img src={cardArt(card.art)} alt="" />
          <span>
            <strong>
              {localize(card).title} <span aria-hidden="true"><Glyph name="launch" /></span>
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
