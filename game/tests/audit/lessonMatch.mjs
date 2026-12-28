import assert from 'node:assert/strict'
import { boardMove } from '../../liveMove.ts'
import { soloSession } from '../../rust/soloSession.mjs'
import { library } from '../../lists.ts'
import { rival } from '../../protocol.ts'
import { getChapter } from '../../story/index.ts'
import { lessons } from '../../story/lessons.ts'

function lessonDecks({ key, side, setup, chapter }) {
  const lesson = lessons[key]
  setup ??= getChapter(chapter)
  const other = rival(side)
  const deck = library[setup === 'starter' ? 'starter-' + side : setup.deck]
  const base = library[setup === 'starter' ? 'starter-' + other : setup.enemyDeck]
  const opponent = lesson.opponent?.(base) ?? base
  return { [side]: deck, [other]: opponent }
}

// Reconstruct the lesson author's instruction from this seat's actual offers.
// Compare signed keys as well as text, including every practice alternative.
function lessonStep(steps, pos, view, action) {
  const cue = steps[pos]
  const explanation = cue.explain?.(view)
  const numbered = step => step.actor === 'learner' && (cue.prelude || !step.prelude)
  const expected = {
    key: action.key,
    title: explanation?.title ?? cue.title,
    text: explanation?.text ?? cue.text,
    practice: cue.practice,
    // The wire lists accepted keys in lexical order, independent of the menu.
    alternatives: cue.alternatives && view.actions.filter(a => cue.alternatives(a, view)).map(a => a.key).sort(),
    feedback: cue.feedback,
    topic: cue.topic,
    reading: cue.reading,
    keep: cue.keep,
    number: steps.slice(0, pos + 1).filter(numbered).length,
    total: steps.filter(numbered).length,
  }
  return JSON.parse(JSON.stringify(expected))
}

// Check authored instructions against the actual legal actions of a learner.
// An opponent step is private. Ask the production script to take the move.
export async function walkLesson(player, exercise, render) {
  const { key, side } = exercise
  const lesson = lessons[key]
  const decks = lessonDecks(exercise)
  const match = await player.send('solo', { runId: 'lessons', lesson: key, side, level: 0, opponentSteps: true })
  const { watch, stamp } = soloSession(match)
  let s = await watch(player)
  assert.equal(s.brief.lesson, key)
  assert.deepEqual(s.decklist, decks[side].cards)
  const other = rival(side)
  let repeats = 0
  for (let pos = 0; pos < lesson.steps.length; pos++) {
    const cue = lesson.steps[pos]
    const actor = cue.actor === 'learner' ? side : other
    const label = key + ' step ' + pos
    if (s.step > pos + repeats) {
      assert.ok(cue.prelude || actor === other, label)
      continue
    }
    const v = s.view
    assert.equal(s.step, pos + repeats, label)
    assert.equal(v.decision, actor, label)
    assert.equal(s.independent, false, label)
    if (lesson.openHands) {
      assert.equal(s.openHands, true)
      assert.ok(v[other].hand.every(c => c.id && decks[other].cards[c.id]), label)
      assert.deepEqual(s.lessonBoard, lesson.steps.slice(0, pos + 1).flatMap(step => step.reveal ?? []))
    } else {
      assert.ok(!s.openHands)
      // During HQ access a previously accessed card may be visible.
      if (!v.run) assert.ok(v[other].hand.every(c => !c.id), label)
    }
    if (actor === side) {
      const action = cue.pick(v)
      assert.ok(action, label)
      assert.deepEqual(s.instruction, lessonStep(lesson.steps, pos, v, action), label)
      const plan = cue.keep && { discards: cue.keep.map(id => v[side].hand.find(c => c.id === id).uid) }
      const move = await render?.(s, pos, action) ?? { key: action.key, plan }
      if (move.repeat) {
        assert.ok(cue.practice && s.instruction.alternatives.includes(move.key))
        repeats++
        pos--
      } else assert.equal(move.key, action.key, label)
      await player.send('move', { ...stamp(s), ...boardMove(v, move.key, move.plan) })
    } else {
      assert.equal(s.instruction, undefined)
      await render?.(s, pos)
      await player.send('opponentNext', stamp(s))
    }
    s = await watch(player)
  }
  assert.equal(s.brief.winner, exercise.setup === 'starter' || key === 'runnerTerms' ? undefined : side, key)
  assert.ok(!s.openHands && !s.instruction)
  return s
}
