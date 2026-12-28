import { canonicalSpelling, cardLabel } from '../cards/names.ts'
import { catalogKey } from '../i18n/messages.ts'
import { display } from '../i18n/slots.ts'
import { useCardArt } from '../cards/artwork.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useLayoutEffect, useRef, useState } from 'react'
import { normalize } from '../../searchText.ts'
import { boardJumpMessage, gameTips, type GameTipId } from '../../gameTips.ts'
import { DiscordLink } from '../DiscordLink.tsx'
import { stored } from '../storage.ts'
import { readBindings } from './shortcuts.ts'
import { keyLabel } from './useTableShortcuts.ts'
import { definitionText, findTerms, type Term as Definition } from './lessonTerms.ts'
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
  const art = useCardArt()
  const [detail, inspect] = useState<string>()
  const cell = (type: string, id: string) => (
    <td>
      <Term>{capitalize(type)}</Term><br />
      <button className="card-mention" data-preview={art(cards[id].art)} aria-label={t('Inspect') + ' ' + card(cards[id]).title}
        aria-haspopup="dialog" onClick={() => inspect(id)}>{cardLabel(card(cards[id]).title)}</button>
    </td>
  )
  return <>
    <table aria-label={t('Ice and matching icebreakers')}>
      <thead><tr><th scope="col" className="corpColumn">{t('Ice')}</th><th scope="col" className="runnerColumn">{t('Matching breaker')}</th></tr></thead>
      <tbody>
        {breakerPairs.map(({ ice, type, iceCard, breaker }) => (
          <tr key={ice}>{cell(ice, iceCard)}{cell(type, breaker)}</tr>
        ))}
      </tbody>
    </table>
    {detail && <Modal label={cardLabel(card(cards[detail]).title)} wide close={() => inspect(undefined)}><Details card={cards[detail]} /></Modal>}
  </>
}

function Term({ children }: { children: string }) {
  return <b><LessonText>{children}</LessonText></b>
}

function topic<Title extends string>(title: Title, ...keywords: string[]) {
  return { title, index: ' ' + normalize([title, ...keywords].join(' ')) }
}

const iceExamples = [...breakerPairs.flatMap(p => [p.iceCard, p.breaker]), 'audrey_v2']
const topics = {
  win: topic('How to win', 'how do I win winning victory goal agenda points scoring stealing'),
  panel: topic('How do I read the player panel?', 'example score badge points clicks credits memory tags bad publicity hand deck discard tap drag'),
  reading: topic('How do I read a card?', 'identity type event program cost ability paid abilities',
    ...examples.map(e => canonicalSpelling(cards[e.card]))),
  rez: topic('What do facedown and rez mean?', 'ice rezzed unrezzed facedown faceup traps assets upgrades Whitespace'),
  piles: topic('Where are my cards?', 'hq grip deck stack hand archives discard heap R&D rig install identity servers score area opponent fan hidden reveal sabotage'),
  turn: topic('What can I do on my turn?', 'draw click credits mulligan redraw priority pass hand limit install drag swipe discard'),
  corp: topic('How does the Corp score and defend?', 'agenda points advance advancement install ice remote root rez Offworld Office'),
  runner: topic('How does the Runner steal an agenda?', 'run access breach hq R&D archives trash servers hand flip pulse'),
  ice: topic('How do I get past ice?', 'run subroutine jack out break icebreakers breakers strength barrier code gate sentry decoder fracter killer grip payment',
    ...iceExamples.map(id => canonicalSpelling(cards[id]))),
  damage: topic('Damage, tags and other ways to win', 'flatline core damage empty deck tags remove tag bad publicity'),
  symbols: topic('What do the symbols on my cards mean?', 'tokens counters power virus strength credits advancement suppression hosted once per turn once per run first time checkmark arrows chevrons'),
  replace: topic('Replacing cards and playing from Archives', 'trash installed replacement discard heap ice root'),
  controls: topic('Slow down, inspect or take back a move', 'settings animation speed motion timing priority pause respond shortcuts keyboard keys undo rewind chat multiplayer heist menu right click double right-click solo lessons skirmish match opponent moves step by step next auto'),
  concede: topic('Concede', 'surrender resign forfeit quit match leave end game 投降'),
}

function DefinitionRow({ term }: { term: Definition }) {
  const language = useLanguage()
  const { t } = language
  return <div className="guideDefinition">
    <h3>{t(catalogKey(term.label))}</h3>
    <p>{definitionText(term, language)}</p>
  </div>
}

export function Guide({ mission, chapter, goal = 7, firstTip }: { mission?: MissionId; chapter?: Chapter; goal?: number; firstTip?: GameTipId }) {
  const language = useLanguage()
  const { t, card } = language
  const [query, search] = useState('')
  const input = useRef<HTMLInputElement>(null)
  const pages = useRef<HTMLElement>(null)
  const previousTop = useRef(0)
  const words = normalize(query)
  const terms = findTerms(words, language)
  const parts = words.split(' ')
  const [key] = useState(() => display(stored('tableKeysEnabled', true)
    ? keyLabel(readBindings(stored('tableKeys', {})).hints) : ''))
  const tips = Object.entries(gameTips).filter(([id, tip]) => {
    if (!words) return true
    const variants = 'pickerInstruction' in tip ? [tip.pickerInstruction]
      : id === 'board-jumps' ? [boardJumpMessage('hand'), boardJumpMessage('servers')] : []
    const kind = id === 'discord' ? 'Join Discord' : id === 'opponent-moves' ? 'Opponent moves' : 'Optional shortcut'
    const text = ['Tips', kind, tip.title, tip.message, tip.instruction, ...tip.guide, ...variants] as const
    const index = normalize([...text, ...text.map(s => t(catalogKey(s), { key })), tip.keywords].join(' '))
    return parts.every(word => index.includes(word))
  })
  if (firstTip) tips.sort(([a], [b]) => Number(b === firstTip) - Number(a === firstTip))
  const matches = new Set(Object.values(topics).filter(page => {
    if (!words) return true
    const titles = page === topics.reading ? examples.map(e => e.card)
      : page === topics.ice ? iceExamples : []
    const labels = page === topics.piles ? [t('Opponent’s hand'), t('Sabotage')]
      : page === topics.controls ? [t('Opponent moves'), t('Step by step'), t('Next move'), t('Auto')]
      : page === topics.concede ? [t('Concede match'), t('Concede heist')] : []
    const localized = normalize([t(page.title), ...labels, ...titles.map(id => card(cards[id]).title)].join(' '))
    return parts.every(word => page.index.includes(' ' + word) || localized.includes(word))
  }))
  function filter(value: string) {
    if (!words) previousTop.current = pages.current!.scrollTop
    search(value)
  }
  useLayoutEffect(() => {
    pages.current!.scrollTop = words ? 0 : previousTop.current
  }, [words])
  const count = terms.length + tips.length + matches.size
  return (
    <>
      <header className="guideHeading">
        <small>{t('Field guide')}</small>
        <h2>{t(catalogKey(chapter?.title || 'How to play'))}</h2>
        <div className="ws-search">
          <Glyph name="search" />
          <input type="search" ref={input} aria-label={t('Search the field guide')} placeholder={t('Find a term or topic')}
            value={query} onChange={e => filter(e.target.value)} onKeyDown={e => {
              if (e.nativeEvent.isComposing) return
              if (e.key === 'Escape' && query) { e.preventDefault(); filter('') }
              if (e.key === 'Enter') pages.current?.focus()
            }} />
          {query && <button aria-label={t('Clear guide search')} onClick={() => { filter(''); input.current?.focus() }}>
            <Glyph name="close" />
          </button>}
        </div>
      </header>
      <section className="guidePages" ref={pages} tabIndex={0} aria-label={t('Guide topics')} onToggle={e => {
        const item = e.target
        if (item instanceof HTMLDetailsElement && item.open && item.parentElement === e.currentTarget)
          item.scrollIntoView({ block: 'nearest' })
      }}>
        <div role="status" className="guideCount">
          {words && (count ? t(count === 1 ? '{n} result' : '{n} results', { n: count }) : t('No matches. Try a shorter term.'))}
        </div>
        {terms[0] && <DefinitionRow term={terms[0]} />}
        {!!tips.length && <details open={!!words || !!firstTip}>
          <summary>{t('Tips')}</summary>
          {tips.map(([id, tip]) => <div key={id}>
            <h3>{t(tip.title)}</h3>
            {(id !== 'keyboard-hints' || key) && <p>
              {id === 'discord' ? t(gameTips.discord.message) :
                <LessonText values={{ key }} namesOnly={id === 'card-menu' || id === 'keyboard-hints'}>{tip.message}</LessonText>}
            </p>}
            {tip.guide.map(line => <p key={line}><LessonText>{line}</LessonText></p>)}
            {id === 'discord' && <DiscordLink />}
          </div>)}
        </details>}
        <div hidden={!matches.has(topics.win)}>
          <h3>{t(topics.win.title)}</h3>
          <p><LessonText>The Corp advances and scores agendas. The Runner makes runs to steal them. The first player to 7 agenda points wins a standard game.</LessonText></p>
          {goal !== 7 && <p>{t('Your target here is {n}.', { n: goal })}</p>}
          {chapter && !chapter.fullGame && <p>{t('You can also win by completing the chapter goal below.')}</p>}
          {mission && !chapter && <>
            <h3>{t('Your lesson goal')}</h3>
            <Orders chapter={{ mission }} points={goal} lesson />
          </>}
          {chapter && (
            <details>
              <summary>{t(catalogKey(chapter.objective))}</summary>
              <Orders chapter={chapter} points={goal} />
              <p><b>{t('Chapter deck')}</b> · <LessonText>{chapter.strategy}</LessonText></p>
            </details>
          )}
          <p><LessonText>Hover, focus or tap a word with a dotted underline to read its definition.</LessonText></p>
        </div>
        <Topics goal={goal} show={matches} />
        {terms.slice(1).map(term => <DefinitionRow term={term} key={term.label} />)}
      </section>
    </>
  )
}

function Topics({ goal, show }: { goal: number; show: Set<ReturnType<typeof topic>> }) {
  const { t, phrase } = useLanguage()
  const [rezzed, rez] = useState(false)
  return (
    <>
      <details hidden={!show.has(topics.panel)}>
        <summary>{t(topics.panel.title)}</summary>
        <dl>
          <dt><Icon name="points" /> 2/{goal}</dt>
          <dd><LessonText values={{ goal }}>{'The three hexagons mark agenda points. Here you have 2 of the {goal} you need.'}</LessonText></dd>
          <dt><ClickPips remaining={2} total={3} /></dt>
          <dd><LessonText>The filled clocks show your 2 remaining clicks. The empty ring marks a spent click.</LessonText></dd>
          <dt className="guideCredits">{richText('5₡')}</dt>
          <dd><LessonText>The gem marks credits. Here you have 5 to spend on cards and abilities. Unspent credits carry over.</LessonText></dd>
          <dt><Icon name="tags" /> 1</dt>
          <dd><LessonText>The Runner has 1 tag. Even one lets the Corp pay to trash a resource the Runner has installed.</LessonText></dd>
          <dt><Icon name="badPub" /> 2</dt>
          <dd><LessonText>The Corp has 2 points of bad publicity. The Runner gets 2 extra credits each run. Any left over expire when the run ends.</LessonText></dd>
          <dt><Icon name="memory" /> 1/4</dt>
          <dd><LessonText>The Runner’s programs use 1 of 4 memory units. That leaves 3 free for new programs.</LessonText></dd>
        </dl>
        <p><LessonText>In either player’s panel, tap the credits, click tracker or status badges for help. You can also hover or focus them with Tab.</LessonText></p>
        <p><LessonText>For the score, hand, deck and discard pile, hover or press and hold for help. A quick tap opens that area.</LessonText></p>
        <p><LessonText>{'A solid badge means tapping the card takes the action. An outlined badge with {launch} lets you choose or review the play first. Tap {info} to read the card and see its other plays without spending anything.'}</LessonText></p>
      </details>
      <details hidden={!show.has(topics.reading)}>
        <summary>{t(topics.reading.title)}</summary>
        <p><LessonText>Start with the type. An event happens once. A program stays in your rig. The number at the top left pays for playing or installing a Runner card. On ice, it’s what the Corp pays to rez it.</LessonText></p>
        <p><LessonText>Read each ability separately. When or whenever tells you what makes it happen. May gives you a choice. In a paid ability, the cost comes before the colon and the effect follows it.</LessonText></p>
        <p><LessonText>Select a card, then a label or a spot on the card to see what it means.</LessonText></p>
        <div className="readingExamples">
          {examples.map(lesson => <ReadingButton key={lesson.card} lesson={lesson} named />)}
        </div>
      </details>
      <details hidden={!show.has(topics.rez)}>
        <summary>{t(topics.rez.title)}</summary>
        <p><LessonText>Facedown means hidden from the other player. The Corp can read its own installed cards. A striped edge and crossed-out eye show which ones the Runner sees only from the back.</LessonText></p>
        <IceExample rezzed={rezzed} />
        <button className="exampleSwitch" onClick={() => rez(!rezzed)}>
          {t(rezzed ? 'Show facedown' : 'Show rez')}
        </button>
        <p aria-live="polite"><LessonText>{rezzed
          ? 'The Corp paid 2 credits and no clicks to rez Whitespace. Now it’s faceup and active. It guards this server on future runs too.'
          : 'This ice is unrezzed (switched off). As the Runner approaches it, the Corp can pay to rez it. Otherwise the Runner passes it.'}</LessonText></p>
        <p><LessonText>The Corp can also rez assets and upgrades inside servers, even outside a run. Some traps work on access while still unrezzed.</LessonText></p>
        <p><LessonText>Agendas never rez. The Corp advances them facedown, then scores them faceup. The Runner can see the counters. Some traps can be advanced too.</LessonText></p>
      </details>
      <details hidden={!show.has(topics.piles)}>
        <summary>{t(topics.piles.title)}</summary>
        <table aria-label={t('Card piles')}>
          <thead><tr><th scope="col">{t('Pile')}</th><th scope="col" className="corpColumn">{t('Corp')}</th><th scope="col" className="runnerColumn">{t('Runner')}</th></tr></thead>
          <tbody>
            <tr><th scope="row">{t('Hand')}</th><td><Icon name={centrals.hq.icon} /> <LessonText>HQ</LessonText></td><td><Icon name="hand" /> <LessonText>Grip</LessonText></td></tr>
            <tr><th scope="row">{t('Deck')}</th><td><Icon name={centrals.rd.icon} /> <LessonText>R&amp;D</LessonText></td><td><Icon name="deck" /> <LessonText>Stack</LessonText></td></tr>
            <tr><th scope="row">{phrase('Discard', 'Discard pile')}</th><td><Icon name={centrals.archives.icon} /> <LessonText>Archives</LessonText></td><td><Icon name={centrals.archives.icon} /> <LessonText>Heap</LessonText></td></tr>
          </tbody>
        </table>
        <p><LessonText>Draw from your deck into your hand, the cards along your edge of the table. Played one-use cards and trashed cards usually go to your discard pile. Open a pile from your player panel. On a small screen, tap the arrow beside either identity to show the piles.</LessonText></p>
        <p><b>{t('Settings')} → {t('Opponent’s hand')}</b> · <LessonText>Auto shows the hand above the board when there’s room. Otherwise, tap the hand count. Hidden cards stay hidden.</LessonText></p>
        <p><LessonText>In the opponent’s hand, hover or hold a faceup card to enlarge it. Tap it for details. In replays, choose “Both” if available to see both hands.</LessonText></p>
        <p><LessonText>For sabotage, the Corp chooses which cards to trash from HQ. The rest come from the top of R&amp;D. They go facedown to Archives. The Runner sees how many came from each pile.</LessonText></p>
        <p><LessonText>When you can use a card in Archives or the heap, open that pile from the action panel. If only one card is available, the button shows its name.</LessonText></p>
        <p><LessonText>Cards you install stay on the board. The Runner’s installed cards form the rig. The Corp installs cards in and around servers. Each player also has an identity with a special ability. Select the portrait to read it.</LessonText></p>
        <p><LessonText>Select a points bar to open that player’s score area. Some agendas there have abilities. Ready means there’s a card you can use or select out of view.</LessonText></p>
      </details>
      <details hidden={!show.has(topics.turn)}>
        <summary>{t(topics.turn.title)}</summary>
        <p><LessonText>Both players usually start with 5 cards and 5 credits. Redraw hand uses your one mulligan. The game shuffles your hand back into your deck and deals again. In Heist, the Runner keeps the lead card and pin and redraws three. The Corp goes first outside raids.</LessonText></p>
        <p><LessonText values={{ draw: t('Draw {0}', { 0: 1 }), gain: t('Gain {0}', { 0: 1 }) }}>{'As the Corp you draw a card for free and get 3 clicks each turn. As the Runner you get 4 clicks. In the action panel, tap {draw} or {gain}. Each costs one click. You can repeat an action.'}</LessonText></p>
        <p><LessonText>{'Select a card in your hand to play or install it. This usually costs one click plus the price on the button. Events and operations have a one-time effect. Each clock {click} before the colon on a card costs one click. Select the installed card to use that ability.'}</LessonText></p>
        <p><LessonText>Swipe sideways to browse a full hand. Drag a card up to see where you can play it. Hold near an edge to scroll. Release outside the highlights or press Escape to cancel.</LessonText></p>
        <p><LessonText>Priority is a chance to act, even on your opponent’s turn. Choose the next step, such as Start turn, to pass without spending a click. Play moves on once both players pass in a row. Turn-start effects resolve before the Corp’s free draw.</LessonText></p>
        <p><LessonText>{'Your hand limit is usually 5. At turn end, 6/5 means you must discard one card. Tap {info} to inspect a card. Tap the card to mark or unmark it, then confirm.'}</LessonText></p>
      </details>
      <details hidden={!show.has(topics.corp)}>
        <summary>{t(topics.corp.title)}</summary>
        <p><LessonText>All the agenda cards start in the Corp’s deck. To install one, select it in HQ, then a numbered server or New remote. Numbered servers are remotes. The agenda goes facedown inside the server, in its root. The Runner can see a card there but doesn’t know if it’s an agenda or, say, an asset that earns money.</LessonText></p>
        <p><LessonText>Spend 1 click and 1 credit to place an advancement counter on an agenda. Once it has enough counters, you can score it for free on your turn. Offworld Office needs 4 counters and is worth 2 agenda points.</LessonText></p>
        <p><LessonText>Ice protects a server. Drag ice onto a server or select the ice and then the server. Installing ice costs 1 credit per piece of ice already there. New ice goes on the outside.</LessonText></p>
        <p><LessonText>Ice is installed facedown. When the Runner approaches it, you can pay its rez cost to turn it faceup. Rezzed ice stays active for future runs. Agendas never rez.</LessonText></p>
      </details>
      <details hidden={!show.has(topics.runner)}>
        <summary>{t(topics.runner.title)}</summary>
        <p><LessonText>Spend a click on a run by selecting a Corp server marked Run. Get past the ice and continue to breach the server. Then you access cards, looking at one at a time. Steal an agenda for its points. You can pay to trash some other cards.</LessonText></p>
        <p>{t('On a small screen, use')} <b>{t('Servers')}</b> {t('or')} <b>{t('Hand')}</b> {t('beside your click count to see the other end of the board.')}</p>
        <p><LessonText>At HQ, you normally see one random card from the Corp’s hand. At R&amp;D, you see the top card of its deck. At Archives, you see the discards. You can also access cards installed inside any server. Check a new remote before the Corp has time to score.</LessonText></p>
        <p><LessonText>When the hand is visible, a card in HQ flips and a pulse points to your choices. The flip hides the card’s real position. Tap the HQ count to review accessed cards until they leave HQ or the breach ends.</LessonText></p>
      </details>
      <details hidden={!show.has(topics.ice)}>
        <summary>{t(topics.ice.title)}</summary>
        <p><LessonText>You meet the outermost ice first. Each numbered instruction on active ice is a subroutine. Unbroken ones take effect in order. Some end your run. You can jack out between encounters to retreat.</LessonText></p>
        <p><LessonText>Match the ice’s type to an installed icebreaker. Read its break ability to see which ice it works on. Select a card name to see an example.</LessonText></p>
        <BreakerExamples />
        <p><LessonText>Extra strength won’t help a fracter break a sentry. An AI icebreaker can often handle several types. Check its limits. Programs take up memory units in your rig.</LessonText></p>
        <p><LessonText>Before you discard, check your rig, grip and stack. A spare copy is often safe to discard. If every killer is in the heap, you can’t draw one when a sentry turns up. You’ll need a way to recover one or get past the ice another way.</LessonText></p>
        <p><LessonText values={{ all: t('Break all'), cost: display('↑ ' + t('Strength') + ' + ' + t('Break')) }}>{'Your breaker needs at least as much strength as the ice. With {all}, choose a breaker to pay for any boost and stop every remaining subroutine. Tap {cost} or its {info} icon to compare prices.'}</LessonText></p>
        <p><LessonText>{'To read a subroutine’s keywords without selecting it, use {info} beside the line. To break only some, select the numbered instructions you want to stop. Choose a breaker at the displayed price. Clear or Escape cancels the selection. Use the info button {info} on a breaker to boost strength or break subroutines individually.'}</LessonText></p>
        <p><LessonText>If Audrey v2 needs one card from your grip, tapping it trashes it immediately. For several cards, mark them in payment order. Tap the count to review your choices, then confirm.</LessonText></p>
      </details>
      <details hidden={!show.has(topics.damage)}>
        <summary>{t(topics.damage.title)}</summary>
        <p><LessonText>Each point of damage trashes a random card from the Runner’s grip. Both players can see it in the Heap. Core damage also lowers the hand limit. With 2 cards, you survive 2 damage. Take 3 and you flatline. The Corp wins immediately.</LessonText></p>
        <p><LessonText>The Runner wins if the Corp has to draw from an empty deck. An empty Runner deck is safe.</LessonText></p>
        <p><LessonText values={{ remove: t('−1 tag') }}>{'Even one tag opens the Runner to attacks. As the Corp, select an installed resource in the Runner’s rig and choose Trash for 1 click and 2 credits. The tag stays. As the Runner, tap {remove} in the action panel to clear one tag for 1 click and 2 credits.'}</LessonText></p>
        <p><LessonText>Each point of Corp bad publicity gives the Runner 1 extra credit to spend during each run.</LessonText></p>
      </details>
      <details hidden={!show.has(topics.symbols)}>
        <summary>{t(topics.symbols.title)}</summary>
        <TokenSummary stats={[
          { kind: 'strength', description: 'Current strength' },
          { kind: 'power', description: 'Power counters' },
          { kind: 'virus', description: 'Virus counters' },
          { kind: 'credit', description: 'Credits on this card' },
          { kind: 'recurringCredit', description: t('Recurring credits') },
          { kind: 'credit', stealthCredit: true, description: t('Stealth') },
          { kind: 'advancement', description: 'Advancement counters' },
          { kind: 'agenda', description: 'Agenda counters' },
          { kind: 'badPub', description: 'Bad publicity counters' },
          { kind: 'hosted', description: 'Cards on this card' },
          { kind: 'facedown', description: 'Facedown' },
          { kind: 'unrezzed', description: 'Switched off (unrezzed)' },
          { kind: 'suppressed', description: 'Abilities disabled · Inspect to see why' },
        ]} />
        <p><LessonText>Hover over a card or press and hold it on a touchscreen to see its values. Tap anywhere to close the enlarged card. The card explains how to use its counters and any credits it holds. A striped edge means the card is facedown even if you see its art.</LessonText></p>
        <p><LessonText>{'A loop {replay} resets each turn. Blue arrows {chevrons} reset each run. A check {check} means the opportunity has passed, even if you declined a first-time effect. If you see both a check and a loop or arrows, another ability is still unused. Inspect the card to see which one.'}</LessonText></p>
      </details>
      <details hidden={!show.has(topics.replace)}>
        <summary>{t(topics.replace.title)}</summary>
        <p><LessonText>Add keeps cards already installed. Trash installed ice… and Trash installed root cards… let you choose what to remove at that server. If an effect picks the server, check “Choose installed cards to trash” before selecting the new card. You can also tap ⓘ on that card and choose “Install &amp; trash ice…” or “Install &amp; trash root cards…”. Nothing is trashed until you confirm. Required replacements always ask.</LessonText></p>
        <p><LessonText>Open Archives when it shows Plays to play an eligible discard. Use the discard icon on a player panel to look through Archives or the heap without starting a run.</LessonText></p>
      </details>
      <details hidden={!show.has(topics.controls)}>
        <summary>{t(topics.controls.title)}</summary>
        <p><LessonText>{gameTips['opponent-moves'].guide[0]}</LessonText></p>
        <p><LessonText>Open Settings → Animation speed and choose Relaxed for more time to follow each play. Reduce motion keeps the readouts still.</LessonText></p>
        <p><LessonText>{'Right-click a playable card for its actions. Double right-click, Shift-click or use {info} to inspect it. Open Settings → Table to turn off one-click actions. Use Timing to choose which credits to spend. The back arrow leaves the table without conceding.'}</LessonText></p>
        <p><LessonText>{'Between clicks in multiplayer, choose Respond to act before the next play. Pause next {pause} stops once at your next chance to act. Use the arrow beside it to open Timing and choose when to pause, even on the other player’s turn.'}</LessonText></p>
        <p><LessonText>{gameTips['keyboard-hints'].guide[0]}</LessonText></p>
        <p><LessonText>Undo takes back one decision immediately. Its arrow opens Rewind. When you can’t undo directly, select Rewind in the same spot. Choose the first decision to undo. Set Timing before replaying to catch a skipped window.</LessonText></p>
        <p><LessonText>On desktop, Chat starts open below the match log. Select its header to close or reopen it. Drag the divider to resize or move it to an edge to collapse a panel. Press Escape during a drag to cancel. Double-click the divider to reset the split.</LessonText></p>
        <p><LessonText>In multiplayer and Heist, you can rewind your own decisions instantly until a draw, reveal, random result or opponent’s move. In multiplayer, your opponent sees how far you rewound. Choose Request rewind to go back further with their approval. In Heist, earlier decisions and finished raids are final.</LessonText></p>
      </details>
      <details hidden={!show.has(topics.concede)}>
        <summary>{t(topics.concede.title)}</summary>
        <p><b>{t('Settings')} → {t('Table')} → {t('Concede')}</b></p>
        <p>{t('This records a loss.')} {t('Use the back arrow to leave and resume later.')}</p>
      </details>
    </>
  )
}
