import { useLayoutEffect, useState } from 'react'
import type { View } from '../../types.ts'
import { Icon } from '../shared.tsx'
import { serverOrder } from './presentation.ts'
import { tab } from '../storage.ts'
import { reveal, reframeBoard } from './focus.ts'
import type { TableProps } from './useTableControls.ts'
import './boardTour.css'

const stops = ['points', 'turn', 'servers', 'hand'] as const
const places: Record<string, string> = {
  hq: 'HQ is the Corp’s hand. Breaking in reveals one random card.',
  rd: 'R&D is the Corp’s deck. Breaking in reveals the top card.',
  archives: 'Archives holds the Corp’s discards. Breaking in reveals them all.',
  remote1: 'This is a remote. Hide an agenda here. The sideways card guarding it is ice.',
}

// Orientation belongs to the viewer. Moving around the board here never
// submits a decision or advances the scripted opening.
export function useBoardTour({ snap, command }: TableProps) {
  const { brief, instruction, view } = snap
  const key = 'tour.' + brief.id
  const [index, move] = useState(() => tab.get(key) ? -1 : 0)
  const [server, explore] = useState(view.side === 'corp' ? 'remote1' : 'hq')
  const eligible = command && brief.runId === 'lessons'
    && (brief.lesson === 'runnerIntro' || brief.lesson === 'corpIntro')
    && view.phase === 'mulligan' && instruction?.number === 1
  const stop = eligible ? stops[index] : undefined
  function finish() {
    tab.set(key, 'done')
    move(-1)
    requestAnimationFrame(() => {
      reframeBoard()
      document.querySelector<HTMLElement>('.table button[data-guide]')?.focus({ preventScroll: true })
    })
  }
  return {
    tour: stop ? { stop, index, move, server, explore, finish } : undefined,
    restart: eligible ? () => move(0) : undefined,
  }
}
export type Tour = NonNullable<ReturnType<typeof useBoardTour>['tour']>

export function BoardTour({ view, tour }: { view: View; tour: Tour }) {
  const { stop, move, index, server, explore, finish } = tour
  const runner = view.side === 'runner'
  const me = view[view.side]
  useLayoutEffect(() => {
    function frame() {
      if (stop === 'servers') {
        const name = document.querySelector<HTMLElement>('.site[data-exploring] .sitename')
        if (name) reveal(name)
      } else if (stop === 'hand') {
        document.querySelector('.arena .hand')?.scrollIntoView({ block: 'nearest' })
      }
    }
    document.querySelector('.tourText')?.scrollTo(0, 0)
    frame()
    window.addEventListener('resize', frame)
    return () => window.removeEventListener('resize', frame)
  }, [stop, server])

  return (
    <aside className="desk boardTour" aria-label="Board tour">
      <div className="task">
        <header>
          <small>Board tour · {index + 1}/{stops.length}</small>
          <button className="bare" onClick={finish}>Skip tour</button>
        </header>
        <div aria-live="polite" className="tourText">
          {stop === 'points' && <>
            <h3>{runner ? 'Steal the Corp’s plans' : 'Complete your plans'}</h3>
            <p>{runner
              ? 'You’re the Runner, a hacker. Steal cards called agendas before the Corp can score them.'
              : 'You run the Corp. Complete and score cards called agendas before the Runner can steal them.'}</p>
            <p><b>{me.points} / {me.goal} AP</b> means {me.points} agenda points. Normally you race to {me.goal}. This lesson is shorter.</p>
          </>}
          {stop === 'turn' && <>
            <h3>Money and time</h3>
            <p>You have <b><Icon name="credits" /> {me.credits} credits</b> to pay for cards. Savings carry over.</p>
            <p><b>◆ Clicks</b> are actions. Diamonds fill on your turn. The Corp goes first with 3. The Runner gets 4.</p>
            <p>For 1 click, draw 1 card or gain 1 credit.</p>
          </>}
          {stop === 'servers' && <>
            <h3>The Corp’s servers</h3>
            <p>A <b>run</b> is an attack on a server. Select one to explore.</p>
            <div className="tourSites">
              {serverOrder(view.servers, view.side).map(s => <button key={s.id} aria-pressed={s.id === server}
                onClick={() => explore(s.id)}>{s.label}</button>)}
            </div>
            <p>{places[server]} {runner && server === 'archives' && 'The sideways card guarding it is ice.'}</p>
          </>}
          {stop === 'hand' && <>
            <h3>Your opening hand</h3>
            <p>{runner
              ? 'Your hand is the grip. Draw from your deck, the stack. Tools you install stay on the board in your rig.'
              : 'These 5 cards are your hand (HQ). Each turn you draw a card from your deck (R&D) for free.'}</p>
            <p><b>Your goal</b> is to {runner
              ? 'get into HQ, then Archives.'
              : 'score one agenda in a server guarded by ice.'} Follow the gold highlights. Open <b>?</b> anytime for help.</p>
          </>}
        </div>
        <footer>
          {index > 0 && <button onClick={() => move(index - 1)}>Back</button>}
          <button className="primary" autoFocus onClick={() => stop === 'hand' ? finish() : move(index + 1)}>
            {stop === 'hand' ? 'Start lesson' : 'Next →'}
          </button>
        </footer>
      </div>
    </aside>
  )
}
