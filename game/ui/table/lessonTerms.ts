import { canonicalSpelling } from '../cards/names.ts'
import { catalogKey } from '../i18n/messages.ts'
import type { Language } from '../i18n/translator.ts'
import { glossaryForms } from '../i18n/glossaryForms.ts'
import { cards } from '../../catalog.ts'
import { normalize } from '../../searchText.ts'
import { symbolParts, type GameSymbol } from '../symbols.ts'

export type Term = { label: string; help: string }
type Part = { text: string; term?: Term }

const forms = new Map<string, Term>()
function define(label: string, help: string, ...aliases: string[]) {
  const term = { label, help }
  for (const form of [label, ...aliases]) forms.set(form.toLowerCase(), term)
}

export const clickHelp = 'Spend clicks on actions. The Runner normally gets 4 per turn and the Corp gets 3. Unspent clicks expire.'
define('Click', clickHelp, 'clicks')
define('Credit', 'Money to pay for cards and abilities. You can spend 1 click to gain 1 credit. Unspent credits carry over.', 'credits')
define('Agenda', 'A Corp card worth agenda points. The Corp can score it. The Runner can steal it.', 'agendas')
define('Agenda points', 'Points from agendas you score or steal. The first to 7 wins a standard game. Starter games go to 6.', 'agenda point')
define('Score area', 'Where you keep agendas you scored or stole. Select your points bar to see them.')
define('Identity', 'The character or organization you play. Select their portrait to read their special ability.', 'identities')
define('Priority', 'Your chance to act, even during the other player’s turn. Passing costs no click. Play moves on once both players pass in a row.', 'pass priority')
define('Mulligan', 'Before play starts, you can shuffle your hand back and draw once. In Heist the Runner keeps the lead card and pin, then redraws the other three.', 'redraw')

define('Expend', 'Reveal and trash this card from HQ to use its printed ability. You still pay the click and credit shown on the card.')
define('HQ', 'The Corp’s hand. When the Runner gets into HQ, they normally see 1 random card from that hand.')
define('R&D', 'The Corp’s deck. When the Runner gets into R&D, they normally see the top card.')
define('Archives', 'The Corp’s discard pile. When the Runner gets in, even facedown discards turn faceup. Agendas here can still be stolen.')
define('Grip', 'The Runner’s hand. Cards here also protect the Runner from damage.')
define('Stack', 'The Runner’s deck. The Runner draws from the top of the stack into their hand.')
define('Heap', 'The Runner’s discard pile. Both players can see these cards.')
define('Rig', 'The Runner’s installed cards. This is where you’ll find their programs, hardware and resources.')
define('Server', 'A place the Runner can attack. The Corp starts with HQ, R&D and Archives and can build new, numbered servers.', 'servers')
define('Central server', 'One of the Corp’s three permanent servers. HQ holds the hand, R&D the deck and Archives the discards.', 'central servers', 'centrals')
define('Remote server', 'A numbered server the Corp creates. Its root can hold one agenda or one asset, plus upgrades.', 'remote servers', 'remote', 'remotes')
define('Root', 'A server’s root holds installed cards. At HQ, R&D and Archives, only upgrades go here. The Corp’s hand, deck and discard pile are separate.', 'roots')
define('Hand limit', 'At the end of your turn, discard down to your maximum hand size, usually 5. These discards don’t count as trashed cards.', 'maximum hand size')

define('Install', 'Put a card on the board where it can stay for later turns. The Runner builds a rig. The Corp builds and protects servers.', 'installs', 'installed', 'installing')
define('Event', 'A Runner card you play for its effect. Once it finishes, it usually goes to the heap.', 'events')
define('Operation', 'A Corp card you play for its effect. Once it finishes, it usually goes to Archives.', 'operations')
define('Asset', 'A Corp card installed inside a remote. Some assets earn money. Others are traps.', 'assets')
define('Trap', 'A hidden danger. Ambush cards can hurt the Runner during access. Ice with the Trap subtype often trashes itself after its subroutines fire.', 'traps')
define('Upgrade', 'A Corp card installed inside a server. It can share the space with an agenda or asset.', 'upgrades')
define('Program', 'Software the Runner installs in the rig. Most programs take up memory. Icebreakers are programs.', 'programs')
define('Hardware', 'Equipment the Runner installs in the rig. Some hardware adds memory so the Runner can install more programs.')
define('Memory unit', 'A measure of space for programs. The Runner starts with 4 units and may trash installed programs when installing another, even with memory to spare.', 'memory units', 'memory')
define('Resource', 'An installed source of help for the Runner. While the Runner is tagged, the Corp can pay to trash their resources.', 'resources')
define('Counter', 'A marker on a card. Its type tells you what it tracks, such as progress toward scoring an agenda.', 'counters')
define('Virus counter', 'A marker on a card. The card explains its effect. The Corp can spend 3 clicks to purge them all.', 'virus counters')
define('Trash', 'Send a card to its owner’s discard pile. When accessing a Corp card, the Runner can often pay its trash cost to do this.', 'trashes', 'trashed', 'trashing')

define('Facedown', 'The other player sees the card back. The Corp can read its own installed cards even while they’re facedown.')
define('Faceup', 'Both players can see the card. The Corp turns ice faceup to activate it and agendas faceup to score them.')
define('Expose', 'Show a facedown installed card to both players. It stays unrezzed and facedown afterward.', 'exposes', 'exposed', 'exposing')
define('Reveal', 'Show the card to both players. Unless the ability says to move it, the card stays where it is.', 'reveals', 'revealed', 'revealing')
define('Set aside', 'Keep these cards separate until the effect tells you what happens to them.')
define('Unique', 'A diamond before the card title means you can have only one active copy of that card at a time.')
define('Rez', 'The Corp pays the rez cost to turn an installed card faceup and activate it. This takes no click. Agendas are scored instead.', 'rezzes', 'rezzed', 'rezzing')
define('Unrezzed', 'Still switched off. The Runner passes unrezzed ice. Some traps can work even while unrezzed.')
define('Derez', 'Switch a Corp card off and turn it facedown again. It stays installed and can be rezzed later.', 'derezzes', 'derezzed', 'derezzing')
define('Advance', 'The Corp spends 1 click and 1 credit to put a counter on an agenda or another card that allows it.', 'advances', 'advanced', 'advancing', 'advancement')
define('Advancement counter', 'A marker both players can see, even on a facedown card. An agenda needs enough of these for the Corp to score it.', 'advancement counters')
define('Score', 'Once an installed agenda has enough advancement counters, the Corp can reveal it on their turn and claim its points. Scoring costs no click.', 'scores', 'scored', 'scoring')
define('Steal', 'The Runner claims an agenda they access and gets its points, even if the Corp never advanced it.', 'steals', 'stealing', 'stole', 'stolen')

define('Run', 'An attack on a Corp server. The Runner can spend 1 click to start a run or use a card that starts one.', 'runs', 'running')
define('Ice', 'A Corp card that protects a server. The Runner approaches the outermost ice first. The Corp can rez it then.')
define('Approach', 'Move up to the next piece of ice, or to the server if no ice is left ahead. The Corp still has a chance to act.', 'approaches', 'approaching')
define('Encounter', 'The Runner is facing active ice. They can use a breaker before the ice’s unbroken instructions take effect.', 'encounters')
define('Movement', 'The Runner moves closer to the server. They can usually choose to jack out or keep going.')
define('Pass ice', 'Move past this piece of ice toward the server. You can pass unrezzed ice, or active ice if its unbroken subroutines didn’t end the run.', 'pass a piece of ice', 'passing ice')
define('Subroutine', 'An instruction on ice. Unbroken instructions take effect from top to bottom. Breaking one stops it for this encounter.', 'subroutines')
define('Icebreaker', 'A Runner program that can break subroutines on ice. Check its type and strength against the ice.', 'icebreakers', 'breaker', 'breakers')
define('Barrier', 'A type of ice. A breaker called a fracter, such as Cleaver, can break its subroutines.', 'barriers')
define('Fracter', 'An icebreaker for barriers. Cleaver is a fracter.', 'fracters')
define('Code gate', 'A type of ice. A breaker called a decoder, such as Unity, can break its subroutines.', 'code gates')
define('Decoder', 'An icebreaker for code gates. Unity is a decoder.', 'decoders')
define('Sentry', 'A type of ice that often deals damage or trashes programs. A killer such as Carmen can break sentry subroutines.', 'sentries')
define('Killer', 'An icebreaker for sentries. Carmen is a killer.', 'killers')
define('Strength', 'To break a subroutine, an icebreaker must be at least as strong as the ice. Many breakers let you pay to raise their strength.')
define('Break all', 'Pays for any needed strength boost and breaks every remaining subroutine. To break only some, select those lines individually.')
define('Jack out', 'End the run voluntarily. You can usually do this after passing ice or before approaching an unguarded server.', 'jacking out', 'jacks out', 'jacked out')
define('Breach', 'Get inside a server and access its cards. A successful run usually lets the Runner breach the server.', 'breaches', 'breached', 'breaching')
define('Access', 'Look at one Corp card. Its effects may trigger. The Runner can steal an agenda or pay to trash certain cards.', 'accesses', 'accessed', 'accessing')

define('Tag', 'The Corp has tracked the Runner and can attack them or trash their resources. Clearing 1 tag normally costs 1 click and 2 credits.', 'tags', 'tagged', 'tagging')
define('Bad publicity', 'The Runner starts each run with 1 credit in a separate fund for each point of bad publicity the Corp has. Unspent credits in the fund expire when the run ends.', 'bad publicity fund')
define('Damage', 'Each point trashes 1 random card from the Runner’s hand. If damage exceeds the number of cards there, the Corp wins.')
define('Meat damage', 'Physical harm to the Runner. Each point trashes 1 random card from their hand.')
define('Net damage', 'Harm to the Runner through the network. Each point trashes 1 random card from their hand.')
define('Core damage', 'Each point trashes 1 random card from the Runner’s hand and reduces their hand limit by 1 for the rest of the game.')
define('Flatline', 'The Corp wins immediately. With 3 cards in hand, the Runner can survive 3 damage. Taking 4 would flatline them.', 'flatlines', 'flatlined')

define('Successful run', 'The Runner has reached the server. This usually leads to a breach. The run can succeed even if the Runner finds no agenda.', 'successful runs')
define('End the run', 'The Runner stops here. If this happens on ice, the run is unsuccessful and the Runner won’t access the server.', 'ends the run')
define('Break', 'Stop a subroutine from firing this encounter. Breaking every subroutine lets you pass the ice without any of them firing.', 'breaks', 'breaking', 'broken', 'unbroken')
define('Bypass', 'Pass the ice immediately. Its remaining subroutines don’t fire or count as broken.', 'bypasses', 'bypassed')
define('Interface', 'You can use this ability during an encounter if the breaker’s strength matches or exceeds the ice’s. Check which types of ice the ability works on.')
define('AP', 'An ice subtype. AP ice often harms the Runner directly.')
define('Destroyer', 'A subtype of ice that often trashes the Runner’s installed cards.')
define('Observer', 'A subtype of ice that often gives the Runner tags.')
define('Harmonic', 'A subtype of ice. Cards with this subtype often refer to other pieces of harmonic ice.')
define('Trojan', 'A Runner program installed on another card, often a piece of ice. Losing the host can trash the program.')
define('Virus', 'A Runner program subtype. Many viruses collect counters. Each card tells you what they do.')
define('AI icebreaker', 'An icebreaker that often works on multiple types of ice. Check for limits on which subroutines it can break.')
define('Bioroid', 'Many pieces of bioroid ice let the Runner lose clicks to break subroutines without a breaker. Read the ice for the cost.')
define('Console', 'A type of Runner hardware. You can have only one console installed at a time.')
define('Ambush', 'A Corp card that can hurt the Runner when accessed. Read its text to see where it works and whether the Corp must pay.')
define('Hosted', 'A card or counter sits on another card called its host. “Hosted counters” on an ability usually means the counters on that copy.', 'host', 'hosts', 'hosting')
define('Power counter', 'A marker whose use is printed on the card. Some cards spend one per use. Others count how many are left.', 'power counters')
define('Agenda counter', 'A marker on an agenda. The card explains how to use it. Spending a counter normally leaves the agenda in your score area.', 'agenda counters')
define('Purge', 'Remove all virus counters from cards. The Corp can spend 3 clicks to do this. The programs usually stay installed.', 'purges', 'purged', 'purging')
define('Charge', 'Add 1 power counter to a card that already holds at least 1 power counter.', 'charging')
define('Load', 'Put the indicated credits or counters on the card. It becomes empty when the last of those counters is gone.', 'loaded')
define('Recurring credit', 'A credit on a card. Spend it as the card allows. At the start of your turn the card refills up to the printed amount.', 'recurring credits')
define('Hosted credit', 'Money held on a card. Its text tells you when you can spend or take those credits.', 'hosted credits', 'credits on this card')
define('Stealth', 'Some abilities require credits from cards with the Stealth subtype. Credits in your ordinary pool can’t pay that part of the cost.')
define('Trash cost', 'The Runner can usually pay this price when accessing the card to send it to Archives.')
define('Play cost', 'Pay this many credits when you play an operation or event. Playing one from your hand normally takes a click too.')
define('Advancement requirement', 'How many advancement counters an agenda needs before the Corp can score it.')
define('Removed from the game', 'This card goes to a separate pile. Abilities that retrieve cards from the discard pile cannot find it there.', 'remove from the game')
define('Forfeit', 'Remove an agenda in your score area from the game. You lose the points it was worth.', 'forfeits', 'forfeiting', 'forfeited')
define('Dividends', 'When scoring, count the advancement counters beyond the requirement. Gain the listed number of agenda counters for each extra one.')
define('Threat', 'This ability is active if either player has at least the listed number of agenda points.')
define('Persistent', 'If the Runner trashes this rezzed card while accessing it, the ability stays active for the rest of the run.')
define('Interrupt', 'An ability you use just before an effect happens. It may change or prevent that effect.', 'interrupts')
define('Paid ability window', 'Both players get a chance to use abilities here, starting with the player whose turn it is. Some windows also let the Corp rez a card or score an agenda.', 'paid ability windows')
define('Paid ability', 'Pay the cost before the colon to use the effect after it. If the cost includes spending a click, use it as an action on your turn.', 'paid abilities')
define('Once per turn', 'Each copy can use this ability only once this turn. Declining an optional effect usually leaves it available for later.')
define('Expendable', 'The Corp can use an ability on this card in HQ by revealing and trashing it. Pay any other listed costs too.')
define('Trace', 'The Corp spends credits first to raise the trace. Then the Runner can spend credits to raise their link. The trace succeeds only if the Corp’s total is higher.', 'traces')
define('Link', 'The Runner’s starting strength in a trace. Each credit spent adds 1 for that trace. The Runner wins ties.')
define('Psi game', 'Both players secretly choose 0, 1 or 2 credits, then reveal and pay. The card checks whether the bids match.', 'psi')
define('Your mark', 'Identifying your mark picks a random central server. It stays your mark for the rest of the turn. Your cards tell you what you gain by attacking it.', 'the mark', 'their mark')
define('Sabotage', 'The Corp trashes the indicated number of cards facedown. They choose how many to take from HQ and how many from the top of R&D.', 'sabotages')
define('Terminal operation', 'Your action phase ends when this operation resolves. Any clicks you had left are lost.')
define('Priority event', 'Play this Runner event as your first click of the turn.')
define('Double subtype', 'Playing this card normally takes 2 clicks in total.')
define('Triple subtype', 'Playing this card normally takes 3 clicks in total.')
define('Lockdown operation', 'A Corp operation that stays active until the start of the Corp’s next turn. Only one lockdown can be active at a time.', 'lockdown')

// The cost symbol means specifically trashing the card with the ability.
const trashCost = { label: 'Trash this card', help: 'This card goes to its owner’s discard pile as part of paying for the ability. You still get the effect after the colon.' }

// Some subtype names have a different meaning in ordinary play instructions.
const subtypes = new Map([
  ['priority', 'priority event'], ['terminal', 'terminal operation'],
  ['double', 'double subtype'], ['triple', 'triple subtype'], ['ai', 'ai icebreaker'],
])

export const glossaryTerms = [...new Set(forms.values())]

export function definitionText(term: Term, { t, names }: Pick<Language, 't' | 'names'>) {
  return names(t(catalogKey(term.help)))
}

export function glossaryEntry(label: string) {
  return forms.get(label.toLowerCase())
}

export function symbolTerm({ icon, unit }: Pick<GameSymbol, 'icon' | 'unit'>) {
  if (icon === 'trash') return trashCost
  return glossaryEntry(unit === 'point' ? 'Agenda points' : unit)
}

type GlossaryLanguage = Pick<Language, 't' | 'name' | 'locale'>
type Dictionary = { aliases: Map<string, Term[]>; match: ReturnType<typeof phraseMatcher>; titles: Set<string> }

// Search every meaning, including those that share one translated spelling.
export function findTerms(query: string, language?: GlossaryLanguage) {
  const name = normalize(query)
  if (!name) return []
  const hits = new Map<Term, number>()
  for (const [form, terms] of glossary(language).aliases) {
    const alias = normalize(form)
    const rank = alias === name ? 0 : alias.startsWith(name) ? 1 : alias.includes(' ' + name) ? 2 : 3
    for (const term of terms) if (rank < (hits.get(term) ?? 3)) hits.set(term, rank)
  }
  const label = ({ label }: Term) => language ? language.t(catalogKey(label)) : label
  return [...hits.keys()].sort((a, b) => hits.get(a)! - hits.get(b)! || label(a).localeCompare(label(b), language?.locale))
}

export function subtypeEntry(subtype: string) {
  return glossaryEntry(subtypes.get(subtype) ?? subtype)
}

// A quantity can touch a keyword in Japanese, Korean and Chinese
// (1クリック, 2크레딧, 威胁3). Keep word boundaries on names like AP3.
const wordStart = /(?<![\p{Script=Latin}\p{Script=Cyrillic}\p{N}\p{M}])\S|(?<=\p{N})[\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Hangul}]/giu
const wordEnd = /(?:(?![\p{Script=Latin}\p{Script=Cyrillic}\p{N}\p{M}])|(?<=[\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}ー])(?=[\p{N}X]))/iyu

// Compile only the boundary rules. A regexp containing every translated
// phrase and card name is costly to compile again on the first two-byte caption.
function phraseMatcher(words: string[]) {
  const initials = new Map<string, string[]>()
  for (const word of words.sort((a, b) => b.length - a.length)) {
    const first = word[0]
    const bucket = initials.get(first)
    if (bucket) bucket.push(word)
    else initials.set(first, [word])
  }
  return (text: string, link?: (phrase: string, index: number) => void) => {
    // Lowercasing expands İ into two characters. Leave it intact
    // to keep indices aligned and preserve its distinction from i.
    const lower = text.includes('İ') ? text.split('İ').map(s => s.toLowerCase()).join('İ') : text.toLowerCase()
    let consumed = 0
    for (const { index } of text.matchAll(wordStart)) {
      if (index < consumed) continue
      const bucket = initials.get(lower[index])
      if (!bucket) continue
      for (const word of bucket) {
        if (!lower.startsWith(word, index)) continue
        wordEnd.lastIndex = index + word.length
        if (!wordEnd.test(text)) continue
        if (!link) return true
        consumed = index + word.length
        link(text.slice(index, consumed), index)
        break
      }
    }
    return consumed > 0
  }
}
const allTitles = Object.values(cards).flatMap(card => [canonicalSpelling(card), ...card.faces.map(face => canonicalSpelling(face))])
const titleSet = new Set<string>(allTitles)
const dictionaries = new WeakMap<Language['t'], Dictionary>()
let english: Dictionary | undefined

function glossary(language?: GlossaryLanguage) {
  if (language?.locale === 'en') language = undefined
  const cached = language ? dictionaries.get(language.t) : english
  if (cached) return cached
  const aliases = new Map<string, Term[]>()
  const add = (label: string, term: Term) => {
    const key = label.toLowerCase()
    const entries = aliases.get(key)
    if (!entries) aliases.set(key, [term])
    else if (!entries.includes(term)) entries.push(term)
  }
  for (const [form, term] of forms) {
    add(form, term)
    if (language) {
      add(language.t(catalogKey(form)), term)
      add(language.t(catalogKey(term.label)), term)
    }
  }
  if (language) for (const [label, variants] of Object.entries(glossaryForms[language.locale] ?? {})) {
    for (const variant of variants) add(variant, glossaryEntry(label)!)
  }
  // Han and kana need no spaces between a keyword and the surrounding text.
  // Consume whole names first, including roles such as 潛襲者 (Runner) that
  // begin with a shorter keyword such as 潛襲 (Run).
  const words = [...aliases.keys()]
  const keyword = phraseMatcher(words)
  const candidates = language
    ? [...allTitles, ...allTitles.map(title => language.name(title) ?? title), language.t('Runner'), language.t('Corp')]
    : allTitles
  const titles = new Set<string>()
  for (const title of candidates) if (keyword(title)) titles.add(title.toLowerCase())
  const dictionary = { aliases, titles, match: phraseMatcher([...titles, ...words]) }
  if (language) dictionaries.set(language.t, dictionary)
  else english = dictionary
  return dictionary
}

// Keep the English concept IDs, independent of word order or inflection.
// A translated word is a link only if the source used that concept. When
// two readings are still possible, the guide search offers both instead.
export function lessonTerms(text: string, seen = new Set<Term>(), language?: GlossaryLanguage, source?: string): Part[] {
  // Lockdown is a card title and an alias for the longer glossary label.
  // Explicit glossary labels still take precedence over colliding titles.
  if (source && titleSet.has(source) && !glossaryTerms.some(t => t.label === source) &&
      (text === source || text === language?.name(source))) return [{ text }]
  const matchers = glossary(language)
  let allowed: Set<Term> | undefined
  if (language && language.locale !== 'en' && source !== undefined) {
    allowed = new Set()
    lessonTerms(source, allowed)
  }
  const parts: Part[] = []
  for (const part of symbolParts(text) ?? [text]) {
    if (typeof part !== 'string') {
      const term = symbolTerm(part)
      parts.push({ text: part.raw, term: term && !seen.has(term) ? term : undefined })
      if (term) seen.add(term)
      continue
    }
    let start = 0
    const link = (text: string, index: number) => {
      const word = text.toLowerCase()
      // A glossary term can itself be a card name (Breach).
      if (matchers.titles.has(word) && !allowed && !glossaryEntry(text)) return
      const candidates = matchers.aliases.get(word)
      if (!candidates) return
      const meanings = allowed ? candidates.filter(term => allowed.has(term)) : candidates
      // French "fin du piratage" can end a run or refer to its end.
      // If the instruction uses only Run, keep the link on "piratage".
      // Never split a protected title or guess between possible meanings.
      if (allowed && text.includes(' ') && !matchers.titles.has(word) &&
          candidates.length === 1 && candidates[0].label.includes(' ') &&
          (!meanings.length || seen.has(candidates[0]))) {
        for (const piece of text.matchAll(/[^\s’']+/gu)) link(piece[0], index + piece.index)
        return
      }
      const term = meanings.length === 1 ? meanings[0] : undefined
      if (!term || seen.has(term)) return
      if (index > start) parts.push({ text: part.slice(start, index) })
      parts.push({ text, term })
      seen.add(term)
      start = index + text.length
    }
    matchers.match(part, link)
    if (start < part.length) parts.push({ text: part.slice(start) })
  }
  return parts
}
