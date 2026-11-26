import type { Chapter } from '../../story/index.ts'
import { TokenSummary } from '../cards/CardTokens.tsx'
import { Orders } from '../campaign/mission.tsx'

export function Guide({ chapter, goal = 7 }: { chapter?: Chapter; goal?: number }) {
  return (
    <>
      <small>Field guide</small>
      <h2>{chapter?.title || 'How to play'}</h2>
      <section className="guidePages" tabIndex={0} aria-label="Guide topics">
        <Topics chapter={chapter} goal={goal} />
      </section>
    </>
  )
}

function Topics({ chapter, goal }: { chapter?: Chapter; goal: number }) {
  return (
    <>
      {chapter && (
        <>
          <b>{chapter.objective}</b>
          <Orders chapter={chapter} points={goal} />
          <p>{chapter.lesson}</p>
        </>
      )}
      <h3>Race to {goal} agenda points</h3>
      <p>
        The Corp usually installs agendas facedown in remote servers. Spend a click ◆ and a credit ₡ to advance one.
        Score it for free when it meets its advancement requirement. The Runner steals agendas by
        accessing them during runs.
      </p>
      <p>
        Some agendas stay active in the score area. Click either points bar to see all the cards there.
        Ready means a card you can use or select is tucked away. When there’s room, cards appear below the bar.
      </p>
      <h3>Start your turn</h3>
      <p>
        The Corp draws, then gets three clicks. The Runner gets four. Use clicks for credits, draws, runs and
        cards. A labeled hand card plays on click. Click an installed card marked ◆ to spend one click on
        its ability. Use ⓘ, right-click, or Shift-click to inspect. For Corp
        installs, choose a card and click a highlighted server or drag it there. Rez to turn on a Corp card.
        Inspect a breaker for strength boosts and individual breaks. Open Match to turn off one-click actions
        or choose credit sources.
      </p>
      <details>
        <summary>What do the symbols on my cards mean?</summary>
        <TokenSummary stats={[
          { kind: 'strength', description: 'Current strength' },
          { kind: 'power', description: 'Power counters' },
          { kind: 'virus', description: 'Virus counters' },
          { kind: 'credit', description: 'Hosted credits' },
          { kind: 'advancement', description: 'Advancement counters' },
          { kind: 'agenda', description: 'Agenda counters' },
          { kind: 'badPub', description: 'Bad publicity counters' },
          { kind: 'hosted', description: 'Hosted cards' },
          { kind: 'facedown', description: 'Facedown' },
          { kind: 'unrezzed', description: 'Unrezzed' },
        ]} />
        <p>
          Hover or inspect a card to see its current values. Read the card to see how to use
          its counters. Credits on a card can have spending restrictions. The striped edge means
          the card is facedown even though you can see its art.
        </p>
      </details>
      <h3>Make a run</h3>
      <p>
        HQ gives access to a random card from the Corp hand. R&D gives the top card of the deck. Archives
        contains discards. Click anywhere on a server marked Run to attack it. Check new remotes for agendas.
      </p>
      <p>
        As Corp, drop ice on a server or select the ice and click the server. It goes on the outside.
        Each piece of ice already there adds 1 credit to the install cost. You can pay to rez the
        new ice when the Runner approaches.
      </p>
      <p>
        Add keeps existing cards. Trash installed ice… and Trash installed root cards… open a
        list of cards already at that server. Nothing is trashed until you confirm.
        When an effect picks the server, check Choose installed cards to trash before selecting the new
        card. Required replacements always ask for confirmation.
      </p>
      <p>
        When Archives shows Plays, open it to play an eligible discard. The player panels also open
        Archives and the Runner’s heap without starting a run.
      </p>
      <p>
        The Runner meets the outermost ice first. Match fracters to barriers, decoders to code gates, killers
        to sentries. Raise the breaker's strength to match the ice before breaking its subroutines. Unbroken
        subroutines fire in order. Jack out between encounters to retreat.
      </p>
      <p>
        To leave some subroutines unbroken, select numbered rows in the encounter panel. Choose a breaker
        at the displayed price, which includes any strength boosts. <b>Clear</b> or Escape cancels the
        selection. With no selection, <b>Break all</b> on the breaker handles the whole ice. Use ⓘ to
        activate abilities individually.
      </p>
      <h3>Protect yourself</h3>
      <p>
        Programs take memory (MU). Damage trashes random cards from the Runner’s hand. More damage than cards
        means the Corp wins. Core damage also reduces maximum hand size. Tags leave resources vulnerable. The
        Runner wins if the Corp has to draw from empty R&D.
      </p>
      <h3>Take your time</h3>
      <p>
        Hold (H) requests priority. Timing lets you choose when to pause, including on the other player's
        turn. L opens the match log. R focuses a server. Arrow keys move between servers or commands. Escape cancels a selection. The
        player panels open the hand, discard and scored cards. A back arrow leaves the table without
        conceding.
      </p>
      <p>
        Undo takes back a safe basic action. In Rewind, pick the first decision to undo. Play resumes
        just before it. In
        multiplayer you can discuss the move in Chat and both players must agree. Set Timing before replaying
        to catch a skipped window.
      </p>
      <a href="/rules" target="_blank">
        Browse the complete rules ↗
      </a>
    </>
  )
}
