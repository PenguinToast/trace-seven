import { at, beto, celia, iara, luz, scene, type ChapterWriter } from '../script.ts'
import { ending } from './ending.ts'

export const secondShift: ChapterWriter = context => {
  const { eraseTape, runnerDeck, corpDeck } = context
  return {
    side: eraseTape ? 'runner' : 'corp',
    deck: eraseTape ? runnerDeck : corpDeck,
    enemyDeck: eraseTape ? corpDeck : runnerDeck,
    level: 2,
    mission: eraseTape ? 'renew' : 'seal',
    strategy: eraseTape
      ? 'You chose Célia’s defenses. Now you have to get past them. Jailbreak can help you find points at HQ or R&D while you erase those copies.'
      : 'Archives and your scoring remote draw on the same credits. Scoring Offworld Office pays 7, enough to fund a defense while you work on the next agenda.',
    debrief: eraseTape
      ? 'If the factory spends heavily to stop one run, try another central before it can recover. Even a breach of an empty Archives counts.'
      : 'The broker can breach Archives several times in a single turn. Rezzing ice elsewhere may leave you too short of credits to protect the tape.',
    title: 'Second shift',
    time: 'Week three · Friday · 05:50',
    location: 'Luz station · bus stop',
    recap: eraseTape
      ? 'Gil is safe. It took a forced handover to save Luz. At the bus stop, Célia agreed to help Iara erase the tape. Luz asked them to keep it.'
      : 'Gil is safe. It took a forced handover to save Luz. Célia and Luz still want the twenty pairs. Iara wanted the tape erased. She’s stayed to see what protection the contract offers.',
    objective: eraseTape
      ? 'Erase every factory copy of Célia’s tape.'
      : 'Secure the contract for forty paid medics.',
    stakes: eraseTape
      ? 'Célia has given Iara the codes. The factory keeps copies on all three central servers. Leave even one and Haas can make the next Luz without a partner or a day off.'
      : 'As Célia, score agendas to get the contract approved. Guard the backup in Archives. A broker could sell it to a factory that never agreed to pay anyone.',
    opponent: eraseTape ? 'Haas · factory security' : 'Runner · tape broker',
    winLine: eraseTape
      ? iara('The master’s gone. Célia, you can unplug me now.')
      : celia('It’s through. They’re cutting the first piece of glass.'),
    lossLine: eraseTape
      ? iara('They’ve taken the tape offline. We can’t get at it.')
      : celia('Halt production. I can’t guarantee the terms.'),
    opening: [
      at(
        'stop',
        'They’re still at the bus stop. In the lenses over Célia’s eyes the factory is coming to life. At six it will lock in the morning’s orders.',
      ),
      ...(eraseTape
        ? [
            luz('Célia, what about the copy you kept for yourself?'),
            scene(
              'Célia watches the last full scan of her thirty-two-year-old brain revolve in her hand.',
            ),
            celia(
              'I’ve been listening to a boy shake out a sheet for thirty years. I think I’d like to call him up and ask about the pools.',
            ),
            scene(
              'Célia deletes her private copy. Haas keeps three more. She has clearance to use them, but no authority to destroy them. She gives Iara her access codes and watches her log in.',
            ),
            iara('Luz. Will you sit with me while I do it?'),
            luz('I’ll stay right here. You remember I asked you not to.'),
          ]
        : [
            scene(
              'Iara pulls the contract across the bench. On the back is a list of forty places for signatures. The people who’ll sign haven’t been born yet.',
            ),
            iara(
              'Célia, say the Automata Initiative passes. Tomorrow they can buy and sell us. What happens to all the people on this list?',
            ),
            celia(
              'There’s a fund to get them out of the country. We’ll need a shop steward to watch that money. Finance will go for that first.',
            ),
            iara('I still want that tape gone. But if you’re going to wake forty people up, yes. I’ll watch every cent.'),
            scene(
              'Opening the factory for production opens an old backup of the raw brain-tape. A familiar Runner starts probing Archives.',
            ),
            celia('It’s the same buyer who wanted that scan of Luz. They’ve sent a Runner after my tape.'),
            beto('Could they make their own?'),
            celia('Yes. Without a single one of the promises we’re making.'),
            luz('Let me have a look at the contract while you work.'),
            celia('I’d like that.'),
            scene(
              'Célia pulls her defenses around the tape. She needs the factory to commit to the bodies and the wages before a broker walks away with the brains.',
            ),
          ]),
    ],
    closing: ending(context),
  }
}
