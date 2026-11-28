import { cards } from '../../catalog.ts'

type Term = { label: string; help: string }
type Part = { text: string; term?: Term }

const forms = new Map<string, Term>()
function define(label: string, help: string, ...aliases: string[]) {
  const term = { label, help }
  for (const form of [label, ...aliases]) forms.set(form.toLowerCase(), term)
}

define('Click', 'Each filled diamond is one click to spend on an action. On a card, a clock stands for a click. The Runner normally gets 4 clicks per turn and the Corp gets 3.', 'clicks')
define('Credit', 'Money to pay for cards and abilities. You can spend 1 click to gain 1 credit. Unspent credits carry over.', 'credits')
define('Agenda', 'A Corp project worth points. The Corp tries to complete it before the Runner can steal it.', 'agendas')
define('Agenda points', 'Points from agendas you score or steal. The first to 7 wins a standard game. Starter games go to 6.', 'agenda point')
define('Score area', 'Where you keep agendas you scored or stole. Select your points bar to see them.')
define('Identity', 'The character or organization you play. Select their portrait to read their special ability.')
define('Priority', 'Your chance to use an ability, even during the other player’s turn. Passing skips this chance and costs no click.', 'pass priority')
define('Mulligan', 'Before play starts, you can shuffle your whole hand back into your deck and draw a new hand once.', 'redraw')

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
define('Root', 'The space inside a server, behind any ice. A Runner who gets in can access the cards installed here.')
define('Hand limit', 'If you have more cards than this at the end of your turn, choose which ones to discard. The usual limit is 5.')

define('Install', 'Put a card on the board where it can stay for later turns. The Runner builds a rig. The Corp builds and protects servers.', 'installs', 'installed', 'installing')
define('Event', 'A Runner card you play for its effect. Once it finishes, it usually goes to the heap.', 'events')
define('Operation', 'A Corp card you play for its effect. Once it finishes, it usually goes to Archives.', 'operations')
define('Asset', 'A Corp card installed inside a remote. Some assets earn money. Others are traps.', 'assets')
define('Trap', 'A card that can hurt the Runner when they access it. Some traps can be advanced facedown, just like agendas.', 'traps')
define('Upgrade', 'A Corp card installed inside a server. It can share the space with an agenda or asset.', 'upgrades')
define('Program', 'Software the Runner installs in the rig. Most programs take up memory. Icebreakers are programs.', 'programs')
define('Hardware', 'Equipment the Runner installs in the rig. Some hardware adds memory so the Runner can install more programs.')
define('Memory unit', 'A measure of space for programs. The Runner starts with 4 units and can trash installed programs to make room.', 'memory units')
define('Resource', 'An installed source of help for the Runner. While the Runner is tagged, the Corp can pay to trash their resources.', 'resources')
define('Counter', 'A marker on a card. Its type tells you what it tracks, such as progress toward scoring an agenda.', 'counters')
define('Virus counter', 'A marker on a card. The card explains its effect. The Corp can purge virus counters.', 'virus counters')
define('Trash', 'Send a card to its owner’s discard pile. When accessing a Corp card, the Runner can often pay its trash cost to do this.', 'trashes', 'trashed', 'trashing')

define('Facedown', 'The other player sees the card back. The Corp can read its own installed cards even while they’re facedown.')
define('Faceup', 'Both players can see the card. The Corp turns ice faceup to activate it and agendas faceup to score them.')
define('Rez', 'The Corp pays the rez cost to turn an installed card faceup and activate it. This takes no click. Agendas are scored instead.', 'rezzes', 'rezzed', 'rezzing')
define('Unrezzed', 'Still switched off. The Runner passes unrezzed ice. Some traps can work even while unrezzed.')
define('Derez', 'Switch a Corp card off and turn it facedown again. It stays installed and can be rezzed later.', 'derezzes', 'derezzed', 'derezzing')
define('Advance', 'The Corp spends 1 click and 1 credit to put a counter on an agenda or another card that allows it.', 'advances', 'advanced', 'advancing', 'advancement')
define('Advancement counter', 'A marker both players can see, even on a facedown card. An agenda needs enough of these for the Corp to score it.', 'advancement counters')
define('Score', 'Once an agenda has enough counters, the Corp can reveal it on their turn and claim its points. Scoring costs no click.', 'scores', 'scored', 'scoring')
define('Steal', 'The Runner claims an agenda they access and gets its points, even if the Corp never advanced it.', 'steals', 'stealing', 'stole', 'stolen')

define('Run', 'An attack on a Corp server. The Runner can spend 1 click to start a run or use a card that starts one.', 'runs', 'running')
define('Ice', 'A defense installed in front of a server. The Runner meets the outermost ice first. The Corp can rez it as the Runner approaches.')
define('Approach', 'Move up to the next piece of ice, or to the server if no ice is left ahead. The Corp still has a chance to act.', 'approaches', 'approaching')
define('Encounter', 'The Runner is facing active ice. They can use a breaker before the ice’s unbroken instructions take effect.', 'encounters')
define('Subroutine', 'An instruction on ice. Unbroken instructions take effect from top to bottom. Breaking one stops it for this encounter.', 'subroutines')
define('Icebreaker', 'A Runner program that can stop instructions on ice. Check its type and strength against the ice.', 'icebreakers', 'breaker', 'breakers')
define('Barrier', 'A type of ice. A breaker called a fracter, such as Cleaver, can break its subroutines.', 'barriers')
define('Fracter', 'An icebreaker for barriers. Cleaver is a fracter.', 'fracters')
define('Code gate', 'A type of ice. A breaker called a decoder, such as Unity, can break its subroutines.', 'code gates')
define('Decoder', 'An icebreaker for code gates. Unity is a decoder.', 'decoders')
define('Sentry', 'A type of ice. A breaker called a killer can break its subroutines.', 'sentries')
define('Killer', 'An icebreaker for sentries. Many sentries can deal damage or trash the Runner’s programs.', 'killers')
define('Strength', 'To break a subroutine, an icebreaker must be at least as strong as the ice. Many breakers let you pay to raise their strength.')
define('Break all', 'Pays for any needed strength boost and breaks every remaining subroutine. To break only some, select those lines individually.')
define('Jack out', 'End the run voluntarily. You can usually do this after passing ice or before approaching an unguarded server.', 'jacking out', 'jacks out', 'jacked out')
define('Breach', 'Get inside a server and access its cards. A successful run usually lets the Runner breach the server.', 'breaches', 'breached', 'breaching')
define('Access', 'Look at one Corp card. Its effects may trigger. The Runner can steal an agenda or pay to trash certain cards.', 'accesses', 'accessed', 'accessing')

define('Tag', 'The Corp has tracked the Runner and can attack them or trash their resources. Clearing 1 tag normally costs 1 click and 2 credits.', 'tags', 'tagged', 'tagging')
define('Bad publicity', 'For each point the Corp has, the Runner gets 1 extra credit on every run. Any left over expire at the end of that run.')
define('Damage', 'Each point trashes 1 random card from the Runner’s hand. If damage exceeds the number of cards there, the Corp wins.')
define('Meat damage', 'Physical harm to the Runner. Each point trashes 1 random card from their hand.')
define('Net damage', 'Harm to the Runner through the network. Each point trashes 1 random card from their hand.')
define('Core damage', 'Each point trashes 1 random card from the Runner’s hand and reduces their hand limit by 1 for the rest of the game.')
define('Flatline', 'The Corp wins immediately. With 3 cards in hand, the Runner can survive 3 damage. Taking 4 would flatline them.', 'flatlines', 'flatlined')

// Match whole phrases before individual words. Skip card titles containing
// a keyword, such as Cohort Guidance Program, including in generated advice.
function alternatives(words: string[]) {
  return words.sort((a, b) => b.length - a.length)
    .map(s => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('|')
}
const words = alternatives([...forms.keys()])
const keyword = new RegExp('\\b(?:' + words + ')\\b', 'i')
const names = Object.values(cards).map(c => c.title).filter(name => keyword.test(name))
const pattern = new RegExp('\\b(?:' + alternatives(names) + '|' + words + ')\\b', 'gi')

// Each paragraph keeps its original text and offers help once per concept.
export function lessonTerms(text: string): Part[] {
  const parts: Part[] = []
  const seen = new Set<Term>()
  let start = 0
  for (const match of text.matchAll(pattern)) {
    const term = forms.get(match[0].toLowerCase())
    if (!term || seen.has(term)) continue
    if (match.index > start) parts.push({ text: text.slice(start, match.index) })
    parts.push({ text: match[0], term })
    seen.add(term)
    start = match.index + match[0].length
  }
  if (start < text.length) parts.push({ text: text.slice(start) })
  return parts
}
