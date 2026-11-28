import { useState } from 'react'
import { IceExample } from './IceExample.tsx'
import { examples, ReadingButton } from './ReadingButton.tsx'
import type { MissionId } from '../../types.ts'
import type { Chapter } from '../../story/index.ts'
import { TokenSummary } from '../cards/CardTokens.tsx'
import { Orders } from '../campaign/mission.tsx'
import { ClickPips, Glyph, Icon } from '../icons.tsx'
import { richText } from '../shared.tsx'

export function Guide({ mission, chapter, goal = 7 }: { mission?: MissionId; chapter?: Chapter; goal?: number }) {
  return (
    <>
      <small>Field guide</small>
      <h2>{chapter?.title || 'How to play'}</h2>
      <section className="guidePages" tabIndex={0} aria-label="Guide topics">
        <h3>How to win</h3>
        <p>
          <b>Agenda cards</b> are secret projects worth points. One player, the Corp, tries to complete and score them.
          The other, the Runner, tries to break in and steal them first. In a standard game, the first to 7 points wins.
          {goal !== 7 && <> Your target here is {goal}.</>}
          {chapter && !chapter.fullGame && <> You can also win by completing the chapter goal below.</>}
        </p>
        {mission && !chapter && <>
          <h3>Your lesson goal</h3>
          <Orders chapter={{ mission }} points={goal} />
        </>}
        {chapter && (
          <details>
            <summary>{chapter.objective}</summary>
            <Orders chapter={chapter} points={goal} />
            <p><b>Chapter deck</b> · {chapter.strategy}</p>
          </details>
        )}
        <h3>Example player panel</h3>
        <dl>
          <dt><Icon name="points" /> 2/{goal}</dt>
          <dd>The three hexagons mark <b>agenda points</b>. Here you have 2 of the {goal} you need.</dd>
          <dt><ClickPips remaining={2} total={3} /></dt>
          <dd><b>Clicks</b> are actions. Here you have 2 left and have spent 1. You get fresh clicks each turn.</dd>
          <dt className="guideCredits">{richText('5₡')}</dt>
          <dd>The gem marks <b>credits</b>. Here you have 5 to spend on cards and abilities. Unspent credits carry over.</dd>
          <dt><Icon name="tags" /> 1</dt>
          <dd>The Runner has <b>1 tag</b>. Even one lets the Corp pay to trash a resource the Runner has installed.</dd>
          <dt><Icon name="badPub" /> 2</dt>
          <dd>The Corp has 2 points of <b>bad publicity</b>. The Runner gets 2 extra credits each run. Any left over expire when the run ends.</dd>
          <dt><Icon name="memory" /> 1/4</dt>
          <dd>The Runner’s programs use 1 of 4 <b>memory units</b>. That leaves 3 free for new programs.</dd>
        </dl>
        <p>
          Tap either player’s credits, click tracker or status badges to see what they mean.
          You can also hover over them or focus them with Tab. Checking costs no clicks.
        </p>
        <p>
          For the score, hand, deck and discard pile, hover or press and hold for help.
          A quick tap opens that area.
        </p>
        <Topics />
        <p><a href="/rules" target="_blank">Browse the complete rules <Glyph name="launch" /></a></p>
      </section>
    </>
  )
}

function Topics() {
  const [rezzed, rez] = useState(false)
  return (
    <>
      <details>
        <summary>How do I read a card?</summary>
        <p>Start with the type. An event happens once. A program stays in your rig. The number at the
          top left pays for playing or installing a Runner card. On ice, it’s what the Corp pays to rez it.</p>
        <p>Read each ability separately. <b>When</b> or <b>whenever</b> tells you what makes it happen.
          <b> May</b> gives you a choice. In a paid ability, the cost comes before the colon and the effect follows it.</p>
        <p>Select a card, then a label or a spot on the card to see what it means.</p>
        <div className="readingExamples">
          {examples.map(lesson => <ReadingButton key={lesson.card} lesson={lesson} named />)}
        </div>
      </details>
      <details>
        <summary>What do facedown and rez mean?</summary>
        <p>
          <b>Facedown</b> means hidden from the other player. The Corp can read its own installed cards.
          A striped edge and crossed-out eye show which ones the Runner sees only from the back.
        </p>
        <IceExample rezzed={rezzed} />
        <button className="exampleSwitch" onClick={() => rez(!rezzed)}>
          {rezzed ? 'Show facedown' : 'Show rez'}
        </button>
        <p aria-live="polite">{rezzed
          ? 'The Corp paid 2 credits and no clicks to rez Whitespace. Now it’s faceup and active. It guards this server on future runs too.'
          : 'This ice is unrezzed (switched off). As the Runner approaches it, the Corp can pay to rez it. Otherwise the Runner passes it.'}</p>
        <p>
          The Corp can also rez <b>assets and upgrades</b> inside servers, even outside a run.
          Some traps work on access while still unrezzed.
        </p>
        <p>
          <b>Agendas</b> never rez. The Corp advances them facedown, then scores them faceup.
          The Runner can see the counters. Some traps can be advanced too.
        </p>
      </details>
      <details>
        <summary>Where are my cards?</summary>
        <p>Each side has its own names for the same three piles.</p>
        <table aria-label="Card piles">
          <thead><tr><th scope="col">Pile</th><th scope="col">Corp</th><th scope="col">Runner</th></tr></thead>
          <tbody>
            <tr><th scope="row"><Icon name="hand" /> Hand</th><td>HQ</td><td>Grip</td></tr>
            <tr><th scope="row"><Icon name="deck" /> Deck</th><td>R&amp;D</td><td>Stack</td></tr>
            <tr><th scope="row"><Icon name="archive" /> Discard</th><td>Archives</td><td>Heap</td></tr>
          </tbody>
        </table>
        <p>
          Draw from your <b>deck</b> into your <b>hand</b>, the cards along your edge of the table.
          Played one-use cards and trashed cards usually go to your <b>discard pile</b>.
          Open a pile from your player panel. On a small screen, tap the arrow beside either identity to show the piles.
        </p>
        <p>
          Cards you <b>install</b> stay on the board. The Runner’s installed cards form the <b>rig</b>.
          The Corp installs cards in and around <b>servers</b>. Each player also has an <b>identity</b> with
          a special ability. Select the portrait to read it.
        </p>
        <p>
          Select a points bar to open that player’s <b>score area</b>. Some agendas there have abilities.
          <b> Ready</b> means there’s a card you can use or select out of view.
        </p>
      </details>
      <details>
        <summary>What can I do on my turn?</summary>
        <p>
          Both players usually start with 5 cards and 5 credits. Keep your hand or take a
          <b> mulligan</b> to shuffle it back and draw a new one once. The Corp goes first.
        </p>
        <p>
          As the Corp you draw a card for free and get 3 clicks each turn. As the Runner you get 4 clicks.
          Spend one click to <b>Draw 1</b> or gain <b>+1 credit</b>. You can repeat an action.
        </p>
        <p>
          Select a card in your hand to play or install it. This usually costs one click
          plus the price on the button. Events and operations have a one-time effect.
          A clock <Glyph name="click" /> before the colon on a card costs one click. Select the installed card to spend a diamond <Glyph name="diamond" /> on that ability.
        </p>
        <p>
          <b>Priority</b> is a chance to act, even on your opponent’s turn.
          <b> Pass priority</b> skips that chance. You keep your clicks.
        </p>
        <p>
          At the end of your turn, discard down to your hand limit, usually 5 cards.
          A hand count of 6/5 means you must choose one card to discard.
        </p>
      </details>
      <details>
        <summary>How does the Corp score and defend?</summary>
        <p>
          All the agenda cards start in the Corp’s deck. To install one, select it in HQ,
          then a numbered server or <b>New remote</b>. Numbered servers are
          <b> remotes</b>. The agenda goes facedown inside the server, in its <b>root</b>.
          The Runner can see a card there but doesn’t know if it’s an agenda or, say, an asset that earns money.
        </p>
        <p>
          <b>Advance</b> the agenda for one click and one credit per counter. Once it has enough counters,
          <b> Score</b> it for free on your turn. Offworld Office needs 4 counters and awards 2 points.
        </p>
        <p>
          <b>Ice</b> guards a server. Drag ice onto a server or select it, then select the server.
          The first layer costs no credits to install. Each layer already there adds 1 credit to the cost.
          New ice goes on the outside.
        </p>
        <p>
          Installed ice starts facedown and switched off. When the Runner approaches it, pay its
          <b> rez</b> cost to turn it on. It stays on for future runs. Agendas never rez.
        </p>
      </details>
      <details>
        <summary>How does the Runner steal an agenda?</summary>
        <p>
          Spend a click on a <b>run</b> by selecting a Corp server marked Run. Get past the ice
          and continue to <b>breach</b> the server. Then you <b>access</b> cards, looking at one at a time.
          Steal an agenda for its points. You can pay to trash some other cards.
        </p>
        <p>
          At <b>HQ</b>, you normally see one random card from the Corp’s hand. At <b>R&amp;D</b>, you
          see the top card of its deck. At <b>Archives</b>, you see the discards. You can also access
          cards installed inside any server. Check a new remote before the Corp has time to score.
        </p>
      </details>
      <details>
        <summary>How do I get past ice?</summary>
        <p>
          You meet the outermost ice first. Each numbered instruction on active ice is a <b>subroutine</b>.
          Unbroken ones take effect in order. Some end your run. You can <b>jack out</b> between
          encounters to retreat.
        </p>
        <p>
          Install an <b>icebreaker</b> program that matches the ice. Fracters break barriers, decoders
          break code gates and killers break sentries. Programs take space in your rig, measured in
          <b> memory units</b>.
        </p>
        <p>
          Your breaker needs at least as much strength as the ice. <b>Break all</b> on the breaker
          pays for any needed strength boost and breaks all remaining subroutines for this encounter.
        </p>
        <p>
          To break only some, select the numbered instructions you want to stop. Choose a breaker
          at the displayed price. <b>Clear</b> or Escape cancels the selection. Use the info button <Glyph name="info" /> on a breaker
          to boost strength or break subroutines individually.
        </p>
      </details>
      <details>
        <summary>Damage, tags and other ways to win</summary>
        <p>
          Each point of <b>damage</b> trashes a random card from the Runner’s grip. Core damage also
          lowers the hand limit. With 2 cards, you survive 2 damage. Take 3 and you <b>flatline</b>.
          The Corp wins immediately.
        </p>
        <p>
          The Runner wins if the Corp has to draw from an empty deck. An empty Runner deck is safe.
        </p>
        <p>
          Even one <b>tag</b> opens the Runner to attacks. As the Corp, select an installed resource in
          the Runner’s rig and choose <b>Trash</b> for 1 click and 2 credits. The tag stays.
          As the Runner, choose <b>Remove a tag</b> to spend 1 click and 2 credits to clear one.
        </p>
        <p>
          Each point of Corp <b>bad publicity</b> gives the Runner 1 extra credit to spend during each run.
        </p>
      </details>
      <details>
        <summary>What do the symbols on my cards mean?</summary>
        <TokenSummary stats={[
          { kind: 'strength', description: 'Current strength' },
          { kind: 'power', description: 'Power counters' },
          { kind: 'virus', description: 'Virus counters' },
          { kind: 'credit', description: 'Credits on this card' },
          { kind: 'advancement', description: 'Advancement counters' },
          { kind: 'agenda', description: 'Agenda counters' },
          { kind: 'badPub', description: 'Bad publicity counters' },
          { kind: 'hosted', description: 'Cards on this card' },
          { kind: 'facedown', description: 'Facedown' },
          { kind: 'unrezzed', description: 'Switched off (unrezzed)' },
        ]} />
        <p>
          Hover over a card or press and hold it on a touchscreen to see its values. Tap anywhere
          to close the enlarged card. The card explains how to use its counters
          and any credits it holds. A striped edge means the card is facedown even if you see its art.
        </p>
      </details>
      <details>
        <summary>Replacing cards and playing from Archives</summary>
        <p>
          <b>Add</b> keeps cards already installed. <b>Trash installed ice…</b> and
          <b> Trash installed root cards…</b> let you choose what to remove at that server.
          If an effect picks the server, check <b>Choose installed cards to trash</b> before selecting
          the new card. Nothing is trashed until you confirm. Required replacements always ask.
        </p>
        <p>
          Open Archives when it shows <b>Plays</b> to play an eligible discard.
          Use the discard icon on a player panel to look through Archives or the heap without starting a run.
          On a small screen, tap the arrow beside either identity to show the piles.
        </p>
      </details>
      <details>
        <summary>Slow down, inspect or take back a move</summary>
        <p>
          Open <b>Settings → Animation speed</b> and choose <b>Relaxed</b> for more time to
          follow each play. <b>Reduce motion</b> keeps the readouts still.
        </p>
        <p>
          Inspect a card with its info button <Glyph name="info" />, a right-click or a Shift-click. Open <b>Match</b> to turn off
          one-click actions or choose which credits to spend. The back arrow leaves the table without conceding.
          On small screens, <b>Menu</b> includes navigation, settings and match controls.
        </p>
        <p>
          <b>Hold (H)</b> asks for a chance to act. <b>Timing</b> lets you choose when to pause,
          even on the other player’s turn. L opens the match log. R focuses a server. Arrow keys
          move between servers or commands. Escape cancels a selection.
        </p>
        <p>
          <b>Undo</b> takes back a safe basic action. In <b>Rewind</b>, choose the first decision to
          undo. Both players must agree in multiplayer. You can discuss the move in Chat.
          Set Timing before replaying to catch a skipped window.
        </p>
      </details>
    </>
  )
}
