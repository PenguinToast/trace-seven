import { useLanguage } from '../i18n/language.tsx'
import { useLayoutEffect, useRef, useState } from 'react'
import { normalize } from '../../searchText.ts'
import { findTerms, type Term as Definition } from './lessonTerms.ts'
import { IceExample } from './IceExample.tsx'
import { examples, ReadingButton } from './ReadingButton.tsx'
import type { MissionId } from '../../types.ts'
import type { Chapter } from '../../story/index.ts'
import { TokenSummary } from '../cards/CardTokens.tsx'
import { Orders } from '../campaign/mission.tsx'
import { ClickPips, Glyph, Icon } from '../icons.tsx'
import { cards } from '../../catalog.ts'
import { breakerPairs } from './breakerPairs.ts'
import { Details, Modal, richText } from '../shared.tsx'
import { capitalize, centrals } from './presentation.ts'
import { LessonText } from './LessonText.tsx'

function BreakerExamples() {
  const { card, t } = useLanguage()
  const [detail, inspect] = useState<string>()
  const cell = (type: string, id: string) => (
    <td>
      <Term>{capitalize(type)}</Term><br />
      <button className="card-mention" data-preview={cards[id].art} aria-label={t('Inspect') + ' ' + card(cards[id]).title}
        aria-haspopup="dialog" onClick={() => inspect(id)}>{card(cards[id]).title}</button>
    </td>
  )
  return <>
    <table aria-label="Ice and matching icebreakers">
      <thead><tr><th scope="col" className="corpColumn">Ice</th><th scope="col" className="runnerColumn">Matching breaker</th></tr></thead>
      <tbody>
        {breakerPairs.map(({ ice, type, iceCard, breaker }) => (
          <tr key={ice}>{cell(ice, iceCard)}{cell(type, breaker)}</tr>
        ))}
      </tbody>
    </table>
    {detail && <Modal label={card(cards[detail]).title} wide close={() => inspect(undefined)}><Details card={cards[detail]} /></Modal>}
  </>
}

function Term({ children }: { children: string }) {
  return <b><LessonText>{children}</LessonText></b>
}

function topic(title: string, ...keywords: string[]) {
  return { title, index: ' ' + normalize([title, ...keywords].join(' ')) }
}

const topics = {
  win: topic('How to win', 'how do I win winning victory goal agenda points scoring stealing'),
  panel: topic('How do I read the player panel?', 'example score badge points clicks credits memory tags bad publicity hand deck discard tap drag'),
  reading: topic('How do I read a card?', 'identity type event program cost ability paid abilities',
    ...examples.map(e => cards[e.card].title)),
  rez: topic('What do facedown and rez mean?', 'ice rezzed unrezzed facedown faceup traps assets upgrades Whitespace'),
  piles: topic('Where are my cards?', 'hq grip deck stack hand archives discard heap R&D rig install identity servers score area'),
  turn: topic('What can I do on my turn?', 'draw click credits mulligan redraw priority pass hand limit install drag swipe discard'),
  corp: topic('How does the Corp score and defend?', 'agenda points advance advancement install ice remote root rez Offworld Office'),
  runner: topic('How does the Runner steal an agenda?', 'run access breach hq R&D archives trash servers hand'),
  ice: topic('How do I get past ice?', 'run subroutine jack out break icebreakers breakers strength barrier code gate sentry decoder fracter killer',
    ...breakerPairs.flatMap(p => [cards[p.iceCard].title, cards[p.breaker].title])),
  damage: topic('Damage, tags and other ways to win', 'flatline core damage empty deck tags remove tag bad publicity'),
  symbols: topic('What do the symbols on my cards mean?', 'tokens counters power virus strength credits advancement suppression hosted once per turn once per run first time checkmark arrows chevrons'),
  replace: topic('Replacing cards and playing from Archives', 'trash installed replacement discard heap ice root'),
  controls: topic('Slow down, inspect or take back a move', 'settings animation speed motion timing priority pause respond shortcuts keyboard keys undo rewind chat multiplayer heist menu'),
}

function DefinitionRow({ term }: { term: Definition }) {
  return <div className="guideDefinition">
    <h3>{term.label}</h3>
    <p>{term.help}</p>
  </div>
}

export function Guide({ mission, chapter, goal = 7 }: { mission?: MissionId; chapter?: Chapter; goal?: number }) {
  const [query, search] = useState('')
  const input = useRef<HTMLInputElement>(null)
  const pages = useRef<HTMLElement>(null)
  const previousTop = useRef(0)
  const words = normalize(query)
  const terms = findTerms(words)
  const parts = words.split(' ')
  const matches = new Set(Object.values(topics).filter(t => !words || parts.every(word => t.index.includes(' ' + word))))
  function filter(value: string) {
    if (!words) previousTop.current = pages.current!.scrollTop
    search(value)
  }
  useLayoutEffect(() => {
    pages.current!.scrollTop = words ? 0 : previousTop.current
  }, [words])
  const count = terms.length + matches.size
  return (
    <>
      <header className="guideHeading">
        <small>Field guide</small>
        <h2>{chapter?.title || 'How to play'}</h2>
        <div className="ws-search">
          <Glyph name="search" />
          <input type="search" ref={input} aria-label="Search the field guide" placeholder="Find a term or topic"
            value={query} onChange={e => filter(e.target.value)} onKeyDown={e => {
              if (e.nativeEvent.isComposing) return
              if (e.key === 'Escape' && query) { e.preventDefault(); filter('') }
              if (e.key === 'Enter') pages.current?.focus()
            }} />
          {query && <button aria-label="Clear guide search" onClick={() => { filter(''); input.current?.focus() }}>
            <Glyph name="close" />
          </button>}
        </div>
      </header>
      <section className="guidePages" ref={pages} tabIndex={0} aria-label="Guide topics" onToggle={e => {
        const item = e.target
        if (item instanceof HTMLDetailsElement && item.open && item.parentElement === e.currentTarget)
          item.scrollIntoView({ block: 'nearest' })
      }}>
        <div role="status" className="guideCount">
          {words && (count ? count + (count === 1 ? ' result' : ' results') : 'No matches. Try a shorter term or browse the complete rules.')}
        </div>
        {terms[0] && <DefinitionRow term={terms[0]} />}
        <div hidden={!matches.has(topics.win)}>
          <h3>{topics.win.title}</h3>
          <p>
            <Term>Agenda cards</Term> are secret projects worth points. One player, the Corp, tries to complete and score them.
            The other, the Runner, tries to break in and steal them first. In a standard game, the first to 7 points wins.
            {goal !== 7 && <> Your target here is {goal}.</>}
            {chapter && !chapter.fullGame && <> You can also win by completing the chapter goal below.</>}
          </p>
          {mission && !chapter && <>
            <h3>Your lesson goal</h3>
            <Orders chapter={{ mission }} points={goal} lesson />
          </>}
          {chapter && (
            <details>
              <summary>{chapter.objective}</summary>
              <Orders chapter={chapter} points={goal} />
              <p><b>Chapter deck</b> · <LessonText>{chapter.strategy}</LessonText></p>
            </details>
          )}
          <p>Hover, focus or tap a word with a dotted underline to read its definition.</p>
        </div>
        <Topics goal={goal} show={matches} />
        {terms.slice(1).map(term => <DefinitionRow term={term} key={term.label} />)}
        <p><a href="/rules" target="_blank">Browse the complete rules <Glyph name="launch" /></a></p>
      </section>
    </>
  )
}

function Topics({ goal, show }: { goal: number; show: Set<ReturnType<typeof topic>> }) {
  const [rezzed, rez] = useState(false)
  return (
    <>
      <details hidden={!show.has(topics.panel)}>
        <summary>{topics.panel.title}</summary>
        <dl>
          <dt><Icon name="points" /> 2/{goal}</dt>
          <dd>The three hexagons mark <Term>agenda points</Term>. Here you have 2 of the {goal} you need.</dd>
          <dt><ClickPips remaining={2} total={3} /></dt>
          <dd><Term>Clicks</Term> are actions. Here you have 2 left and have spent 1. You get fresh clicks each turn.</dd>
          <dt className="guideCredits">{richText('5₡')}</dt>
          <dd>The gem marks <Term>credits</Term>. Here you have 5 to spend on cards and abilities. Unspent credits carry over.</dd>
          <dt><Icon name="tags" /> 1</dt>
          <dd>The Runner has <Term>1 tag</Term>. Even one lets the Corp pay to trash a resource the Runner has installed.</dd>
          <dt><Icon name="badPub" /> 2</dt>
          <dd>The Corp has 2 points of <Term>bad publicity</Term>. The Runner gets 2 extra credits each run. Any left over expire when the run ends.</dd>
          <dt><Icon name="memory" /> 1/4</dt>
          <dd>The Runner’s programs use 1 of 4 <Term>memory units</Term>. That leaves 3 free for new programs.</dd>
        </dl>
        <p>
          Tap either player’s credits, click tracker or status badges to see what they mean.
          You can also hover over them or focus them with Tab. Checking costs no clicks.
        </p>
        <p>
          For the score, hand, deck and discard pile, hover or press and hold for help.
          A quick tap opens that area.
        </p>
        <p>
          A solid badge tells you what tapping the card will do. An outlined badge with <Glyph name="launch" /> opens a choice.
          Tap <Glyph name="info" /> to read the card and see its other plays without spending anything.
        </p>
      </details>
      <details hidden={!show.has(topics.reading)}>
        <summary>{topics.reading.title}</summary>
        <p><LessonText>Start with the type. An event happens once. A program stays in your rig. The number at the
          top left pays for playing or installing a Runner card. On ice, it’s what the Corp pays to rez it.</LessonText></p>
        <p>Read each ability separately. <b>When</b> or <b>whenever</b> tells you what makes it happen.
          <b> May</b> gives you a choice. In a <LessonText>paid ability</LessonText>, the cost comes before the colon and the effect follows it.</p>
        <p>Select a card, then a label or a spot on the card to see what it means.</p>
        <div className="readingExamples">
          {examples.map(lesson => <ReadingButton key={lesson.card} lesson={lesson} named />)}
        </div>
      </details>
      <details hidden={!show.has(topics.rez)}>
        <summary>{topics.rez.title}</summary>
        <p>
          <Term>Facedown</Term> means hidden from the other player. The Corp can read its own installed cards.
          A striped edge and crossed-out eye show which ones the Runner sees only from the back.
        </p>
        <IceExample rezzed={rezzed} />
        <button className="exampleSwitch" onClick={() => rez(!rezzed)}>
          {rezzed ? 'Show facedown' : 'Show rez'}
        </button>
        <p aria-live="polite"><LessonText>{rezzed
          ? 'The Corp paid 2 credits and no clicks to rez Whitespace. Now it’s faceup and active. It guards this server on future runs too.'
          : 'This ice is unrezzed (switched off). As the Runner approaches it, the Corp can pay to rez it. Otherwise the Runner passes it.'}</LessonText></p>
        <p>
          The Corp can also rez <Term>assets and upgrades</Term> inside servers, even outside a run.
          <LessonText> Some traps work on access while still unrezzed.</LessonText>
        </p>
        <p>
          <Term>Agendas</Term> never rez. The Corp advances them facedown, then scores them faceup.
          The Runner can see the counters. Some traps can be advanced too.
        </p>
      </details>
      <details hidden={!show.has(topics.piles)}>
        <summary>{topics.piles.title}</summary>
        <p>Each side has its own names for the same three piles.</p>
        <table aria-label="Card piles">
          <thead><tr><th scope="col">Pile</th><th scope="col" className="corpColumn">Corp</th><th scope="col" className="runnerColumn">Runner</th></tr></thead>
          <tbody>
            <tr><th scope="row">Hand</th><td><Icon name={centrals.hq.icon} /> <LessonText>HQ</LessonText></td><td><Icon name="hand" /> <LessonText>Grip</LessonText></td></tr>
            <tr><th scope="row">Deck</th><td><Icon name={centrals.rd.icon} /> <LessonText>R&amp;D</LessonText></td><td><Icon name="deck" /> <LessonText>Stack</LessonText></td></tr>
            <tr><th scope="row">Discard</th><td><Icon name={centrals.archives.icon} /> <LessonText>Archives</LessonText></td><td><Icon name="archive" /> <LessonText>Heap</LessonText></td></tr>
          </tbody>
        </table>
        <p>
          Draw from your <b>deck</b> into your <b>hand</b>, the cards along your edge of the table.
          Played one-use cards and trashed cards usually go to your <b>discard pile</b>.
          Open a pile from your player panel. On a small screen, tap the arrow beside either identity to show the piles.
        </p>
        <p>
          Cards you <Term>install</Term> stay on the board. The Runner’s installed cards form the <Term>rig</Term>.
          The Corp installs cards in and around <Term>servers</Term>. Each player also has an <Term>identity</Term> with
          a special ability. Select the portrait to read it.
        </p>
        <p>
          Select a points bar to open that player’s <Term>score area</Term>. Some agendas there have abilities.
          <b> Ready</b> means there’s a card you can use or select out of view.
        </p>
      </details>
      <details hidden={!show.has(topics.turn)}>
        <summary>{topics.turn.title}</summary>
        <p>
          Both players usually start with 5 cards and 5 credits. <b>Redraw hand</b> takes your
          one <Term>mulligan</Term>. In Heist, the Runner can redraw three while keeping the lead card and pin. The Corp goes first outside raids.
        </p>
        <p>
          As the Corp you draw a card for free and get 3 clicks each turn. As the Runner you get 4 clicks.
          Spend one click to <b>Draw 1</b> or gain <b>+1 credit</b>. You can repeat an action.
        </p>
        <p>
          Select a card in your hand to play or install it. This usually costs one click
          plus the price on the button. <LessonText>Events and operations</LessonText> have a one-time effect.
          A clock <Glyph name="click" /> before the colon on a card costs one click. Select the installed card to spend a diamond <Glyph name="diamond" /> on that ability.
        </p>
        <p>
          Swipe sideways to browse a full hand. Drag a card up to see where you can play it.
          Hold near an edge to scroll. Release outside the highlights or press Escape to cancel.
        </p>
        <p>
          <Term>Priority</Term> is a chance to act, even on your opponent’s turn.
          Choose the next step, such as <b>Start turn</b>, to pass without spending a click.
          Play moves on once both players pass in a row. Turn-start effects resolve before the Corp’s free draw.
        </p>
        <p>
          At the end of your turn, discard down to your <LessonText>hand limit</LessonText>, usually 5 cards.
          A hand count of 6/5 means you must choose one card to discard.
        </p>
      </details>
      <details hidden={!show.has(topics.corp)}>
        <summary>{topics.corp.title}</summary>
        <p>
          All the agenda cards start in the Corp’s deck. To install one, select it in <LessonText>HQ</LessonText>,
          then a numbered server or <b>New remote</b>. Numbered servers are
          <Term> remotes</Term>. The agenda goes facedown inside the server, in its <Term>root</Term>.
          The Runner can see a card there but doesn’t know if it’s an agenda or, say, an asset that earns money.
        </p>
        <p>
          <Term>Advance</Term> the agenda for one click and one credit per counter. Once it has enough counters,
          <Term> Score</Term> it for free on your turn. Offworld Office needs 4 counters and awards 2 points.
        </p>
        <p>
          <Term>Ice</Term> guards a server. Drag ice onto a server or select it, then select the server.
          The first layer costs no credits to install. Each layer already there adds 1 credit to the cost.
          New ice goes on the outside.
        </p>
        <p>
          Installed ice starts facedown and switched off. When the Runner approaches it, pay its
          <Term> rez</Term> cost to turn it on. It stays on for future runs. Agendas never rez.
        </p>
      </details>
      <details hidden={!show.has(topics.runner)}>
        <summary>{topics.runner.title}</summary>
        <p>
          Spend a click on a <Term>run</Term> by selecting a Corp server marked Run. Get past the ice
          and continue to <Term>breach</Term> the server. Then you <Term>access</Term> cards, looking at one at a time.
          Steal an agenda for its points. You can pay to trash some other cards.
        </p>
        <p>On a small screen, use <b>Servers</b> or <b>Hand</b> beside your click count to see the other end of the board.
          Moving the view costs no clicks.</p>
        <p>
          At <Term>HQ</Term>, you normally see one random card from the Corp’s hand. At <Term>R&amp;D</Term>, you
          see the top card of its deck. At <Term>Archives</Term>, you see the discards. You can also access
          cards installed inside any server. Check a new remote before the Corp has time to score.
        </p>
      </details>
      <details hidden={!show.has(topics.ice)}>
        <summary>{topics.ice.title}</summary>
        <p>
          You meet the outermost ice first. Each numbered instruction on active ice is a <Term>subroutine</Term>.
          Unbroken ones take effect in order. Some end your run. You can <Term>jack out</Term> between
          encounters to retreat.
        </p>
        <p>
          Match the ice’s type to an installed <Term>icebreaker</Term>. Read its break ability to see which ice it works on.
          Select a card name to see an example.
        </p>
        <BreakerExamples />
        <p>
          Extra strength won’t help a fracter break a sentry. An <Term>AI icebreaker</Term> can often handle several
          types. Check its limits. Programs take up <Term>memory units</Term> in your rig.
        </p>
        <p>
          <b>Before you discard</b>, check your rig, grip and stack. A spare copy is often safe to discard.
          If every killer is in the heap, you can’t draw one when a sentry turns up. You’ll need a way to recover one
          or get past the ice another way.
        </p>
        <p>
          Your breaker needs at least as much <LessonText>strength</LessonText> as the ice. <Term>Break all</Term> on the breaker
          pays for any needed strength boost and breaks all remaining subroutines for this encounter.
        </p>
        <p>
          To read a subroutine’s keywords without selecting it, use <Glyph name="info" /> beside the line.
          To break only some, select the numbered instructions you want to stop. Choose a breaker
          at the displayed price. <b>Clear</b> or Escape cancels the selection. Use the info button <Glyph name="info" /> on a breaker
          to boost strength or break subroutines individually.
        </p>
      </details>
      <details hidden={!show.has(topics.damage)}>
        <summary>{topics.damage.title}</summary>
        <p>
          Each point of <Term>damage</Term> trashes a random card from the Runner’s <LessonText>grip</LessonText>. <LessonText>Core damage</LessonText> also
          lowers the hand limit. With 2 cards, you survive 2 damage. Take 3 and you <Term>flatline</Term>.
          The Corp wins immediately.
        </p>
        <p>
          The Runner wins if the Corp has to draw from an empty deck. An empty Runner deck is safe.
        </p>
        <p>
          Even one <Term>tag</Term> opens the Runner to attacks. As the Corp, select an installed <LessonText>resource</LessonText> in
          the Runner’s rig and choose <b>Trash</b> for 1 click and 2 credits. The tag stays.
          As the Runner, choose <b>Remove a tag</b> to spend 1 click and 2 credits to clear one.
        </p>
        <p>
          Each point of Corp <Term>bad publicity</Term> gives the Runner 1 extra credit to spend during each run.
        </p>
      </details>
      <details hidden={!show.has(topics.symbols)}>
        <summary>{topics.symbols.title}</summary>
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
          { kind: 'suppressed', description: 'Abilities disabled · Inspect to see why' },
        ]} />
        <p>
          Hover over a card or press and hold it on a touchscreen to see its values. Tap anywhere
          to close the enlarged card. The card explains how to use its counters
          and any credits it holds. A striped edge means the card is facedown even if you see its art.
        </p>
        <p>
          A loop <Glyph name="replay" /> resets each turn. Blue arrows <Glyph name="chevrons" /> reset
          each run. A check <Glyph name="check" /> means the opportunity has passed, even if you declined
          a first-time effect. If you see both a check and a loop or arrows, another ability is still
          unused. Inspect the card to see which one.
        </p>
      </details>
      <details hidden={!show.has(topics.replace)}>
        <summary>{topics.replace.title}</summary>
        <p>
          <b>Add</b> keeps cards already installed. <b>Trash installed ice…</b> and
          <b> Trash installed root cards…</b> let you choose what to remove at that server.
          If an effect picks the server, check <b>Choose installed cards to trash</b> before selecting
          the new card. Nothing is trashed until you confirm. Required replacements always ask.
        </p>
        <p>
          Open Archives when it shows <b>Plays</b> to play an eligible discard.
          Use the discard icon on a player panel to look through <LessonText>Archives or the heap</LessonText> without starting a run.
          On a small screen, tap the arrow beside either identity to show the piles.
        </p>
      </details>
      <details hidden={!show.has(topics.controls)}>
        <summary>{topics.controls.title}</summary>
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
          Between clicks in multiplayer, choose <b>Respond</b> to act before the next play.
          <b> Pause next</b> <Glyph name="pause" /> stops once at your next chance to act.
          Use the arrow beside it to open <b>Timing</b> and choose when to pause, even on the other player’s turn.
        </p>
        <p>
          Press <b>?</b> or select <b>Show keys</b> in <b>Match</b> or <b>Menu</b> to see shortcuts on the table.
          Press paired keys in order. Arrow keys move between targets, Enter chooses and Escape backs out.
          Change or disable shortcuts in <b>Match → Keyboard shortcuts</b> or in <b>Menu</b> on small screens.
        </p>
        <p>
          <b>Undo</b> takes back one decision immediately. Its arrow opens <b>Rewind</b>.
          When you can’t undo directly, select <b>Rewind</b> in the same spot.
          Choose the first decision to undo. Set Timing before replaying to catch a skipped window.
        </p>
        <p>
          On desktop, <b>Chat</b> starts open below the match log. Select its header to close or reopen it.
          Drag the divider to resize or move it to an edge to collapse a panel.
          Press Escape during a drag to cancel. Double-click the divider to reset the split.
        </p>
        <p>
          In multiplayer and Heist, you can rewind your own decisions instantly until a draw, reveal,
          random result or opponent’s move. In multiplayer, your opponent sees how far you rewound.
          Choose <b>Request rewind</b> to go back further with their approval. In Heist, earlier decisions
          and finished raids are final.
        </p>
      </details>
    </>
  )
}
