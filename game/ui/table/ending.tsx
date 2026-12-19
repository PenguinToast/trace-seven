import { catalogKey } from '../i18n/messages.ts'
import { damage, points as pointCount, tags as tagCount } from '../../engine/logMessages.ts'
import { msg, serverName } from '../../engine/messages.ts'
import type { Language } from '../i18n/translator.ts'
import { winCondition } from '../../outcomes.ts'
import type { ReactNode, ReactElement } from 'react'
import type { DisplayText } from '../i18n/slots.ts'
import { cards } from '../../catalog.ts'
import type { MissionView, View } from '../../types.ts'
import type { Exercise } from '../../story/course.ts'
import { goal } from '../../story/setup.ts'
import { LessonContent } from './LessonText.tsx'
import './ending.css'

type Cause = { source?: string; message: ReactNode }

function completed({ id, progress: [a, b] }: MissionView, { t, translate }: Language): string {
  switch (id) {
    case 'theft':
      return t('The Runner earned their first agenda points.')
    case 'receipt':
      return t('The Runner breached HQ, then Archives.')
    case 'terms':
      return t('The Runner breached R&D in {rounds} different rounds.', { rounds: a })
    case 'license':
      return t('The Runner breached HQ and ended the turn untagged with {points}.', { points: translate(pointCount(a)) })
    case 'line':
      return t('The Corp scored an agenda in a remote protected by ice.')
    case 'clinic':
    case 'vault':
      return t('The Corp held {server} for {turns} Runner turns.', { server: t(id === 'vault' ? 'HQ' : 'R&D'), turns: a })
    case 'photo':
      return t('Archives held {cards} cards when the Runner breached it.', { cards: a })
    case 'fraud':
      return t('The Corp gave the Runner {tags} tags and scored {agendas}.', { tags: a, agendas: translate(msg(b === 1 ? '{0} agenda' : '{0} agendas', b)) })
    case 'envelopes':
      return t('The Runner stole or trashed a card in each of {n} remotes.', { n: a })
    case 'ballots':
      return t('The Corp scored agendas in {n} different remotes.', { n: a })
    case 'renew':
      return t('The Runner breached all three centrals and reached {points} agenda points.', { points: goal.renew })
    case 'seal':
      return t('The Corp reached {points} points before a third breach of Archives.', { points: goal.seal })
  }
}

// Taking over early can change which agendas the student finds. Only
// name a breakdown if the cards in the score area explain the total.
function thefts({ points, scored }: View['runner'], { t, card, translate }: Language) {
  if (!points) return ''
  const stolen = scored.map(f => cards[f.id ?? ''])
  if (stolen.length > 2 || stolen.some(c => c?.points == null) ||
      stolen.reduce((total, c) => total + (c.points ?? 0), 0) !== points)
    return t('You finished with {points}.', { points: translate(pointCount(points)) })
  const [first, second] = stolen.map(c => t('{name} for {points}', {
    name: card(c).title, points: translate(pointCount(c.points!)),
  }))
  return second ? t('You stole {first} and {second}.', { first, second }) : t('You stole {first}.', { first })
}

function lessonGoal(v: View, lesson: Exercise, language: Language): Cause | undefined {
  const { t, title } = language
  switch (v.mission?.id) {
    case 'theft':
      return {
        source: v.runner.scored[0]?.id,
        message: t('You stole {points}. The Corp can’t score this copy. One theft finishes this lesson. In a standard game, you keep going until one side reaches 7.',
          { points: language.translate(pointCount(v.runner.points)) }),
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
          ? t('You scored this agenda for {points} in a server guarded by ice.', { points: language.translate(pointCount(v.corp.points)) })
          : t('You scored an agenda in a server guarded by ice.')) + ' ' +
          t('That finishes this lesson. In a standard game, you can use that server again as you work toward 7 points.'),
      }
    }
    case 'terms':
      return { message: t('You got into R&D on {turns} different turns. Start a run from {card} to see an extra card for each counter already on it.',
        { turns: v.mission.progress[0], card: title({ id: 'conduit' }) }) }
    case 'license':
      return { message: t('You got into HQ and ended the turn with {points} and no tags. That leaves the Corp unable to play {card} until you’re tagged again.',
        { points: language.translate(pointCount(v.runner.points)), card: title({ id: 'end_of_the_line' }) }) }
  }
}

export function cause(v: View, language: Language, lesson?: Exercise): Cause {
  const { t } = language
  const condition = winCondition(v)
  const runner = v.side === 'runner'
  if (condition === 'flatline') {
    const hit = v.flatline
    if (!hit) return { message: t('The Runner flatlined. This recording has no detailed outcome. Check the final moves in the match log.') }
    if (hit.kind === 'damage') {
      const cards = language.quantity(hit.grip, 'card')
      const inline = (key: string, values: Record<string, DisplayText | ReactElement>) =>
        language.inline(catalogKey(key), values).map((part, i) => typeof part === 'string'
          ? <LessonContent key={i}>{part}</LessonContent> : part)
      const amount = <b key="damage" className="fatalAmount" data-damage={hit.type}>
        <LessonContent>{language.translate(damage(hit.amount, hit.type))}</LessonContent>
      </b>
      if (lesson && hit.source === 'end_of_the_line') return {
        source: hit.source,
        message: inline('The Corp removed a tag to play this card. The Runner took {damage} with only {cards} in hand. That’s a flatline. The Corp wins immediately.', { damage: amount, cards }),
      }
      if (hit.source === 'orbital_superiority' && hit.tags) {
        const tags = language.translate(tagCount(hit.tags))
        const trigger = inline(runner ? 'You had {tags} when the Corp scored this agenda, triggering {damage}.' :
          'The Runner had {tags} when the Corp scored this agenda, triggering {damage}.', { tags, damage: amount })
        return {
          source: hit.source,
          message: <>{trigger} <LessonContent>{hit.grip
            ? t(runner ? 'Your grip held only {cards}.' : 'The Runner’s grip held only {cards}.', { cards })
            : t(runner ? 'Your grip was empty.' : 'The Runner’s grip was empty.')}</LessonContent></>,
        }
      }
      const fatal = hit.grip
        ? inline(runner ? 'You took {damage} with only {cards} in your grip.' : 'The Runner took {damage} with only {cards} in their grip.', { damage: amount, cards })
        : inline(runner ? 'You took {damage} with an empty grip.' : 'The Runner took {damage} with an empty grip.', { damage: amount })
      return {
        source: hit.source,
        message: <>{fatal}{!hit.source && ' ' + t('This view doesn’t identify the source.')}</>,
      }
    }
    if (hit.kind === 'handSize')
      return { message: t('The Runner’s maximum hand size was {limit} at discard. A limit below zero causes a flatline.', { limit: hit.limit }) }
  }
  if (condition === 'points' && v.winner) {
    const decisive = v.agendaWin
    const review = lesson?.setup === 'starter' && v.winner !== v.side && decisive?.from
      ? t(v.winner === 'corp'
        ? 'Watch the replay. When did you last have a chance to run that server before the Corp scored?'
        : 'Watch the last run in the replay. Which piece of ice could have stopped the Runner there?')
      : undefined
    return { source: decisive?.source, message: review }
  }
  if (condition === 'exhaustion') {
    return {
      message: v.failedDraw
        ? t('The Corp had to draw {cards} with {left} left in R&D.', { cards: language.quantity(v.failedDraw, 'card'), left: v.corp.deck })
        : t('The Corp had to draw more cards than remained in R&D.'),
    }
  }
  if (condition === 'missionComplete' && v.mission)
    return (lesson && lessonGoal(v, lesson, language)) ?? { message: completed(v.mission, language) }
  if (condition === 'missionDeadline' || condition === 'missionBreach') {
    if (condition === 'missionDeadline' && v.mission) {
      const deadline = t('The deadline passed at the end of turn {turn}.', { turn: v.turn })
      if (v.mission.id === 'seal')
        return { message: deadline + ' ' + t('The Corp had {points} of the {goal} points needed.', { points: v.corp.points, goal: goal.seal }) }
      const centrals = v.mission.progress.slice(0, 3).filter(Boolean).length
      return {
        message: deadline + ' ' + t('The Runner breached {centrals}/3 centrals and had {points} agenda points. All 3 centrals and {goal} points were required.',
          { centrals, points: v.runner.points, goal: goal.renew }),
      }
    }
    if (condition === 'missionBreach' && v.mission) {
      const [target] = v.mission.targets
      const site = v.servers.find(s => s.id === target)
      const count = v.mission.progress[1]
      if (site && count) return { message: t('The Runner breached {server} {times} times.', { server: language.translate(serverName(site.label)), times: count }) }
    }
    return { message: t(catalogKey(v.reason ?? 'Mission failed')) + '.' }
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
  return { message: language.text(t(catalogKey(v.reason ?? 'Match ended'))) }
}
