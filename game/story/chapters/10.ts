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
    lesson: eraseTape
      ? 'Face the defenses you chose for Célia. Breach all three centrals in any order, even an empty Archives. Run while the Corp is too poor to rez its ice. Steal 3 points wherever you can find them. You have ten Runner turns.'
      : 'Protect Archives even if it’s empty. The Runner wins on its third breach there. You have eight Corp turns to score 4 points. Start an agenda behind ice while you can still afford to rez it.',
    debrief: eraseTape
      ? 'Use Docklands Pass or Jailbreak to see more cards. A remote with fresh advancement counters may hold the points you need. Draw first if you suspect a trap.'
      : 'Try scoring Offworld Office first. Its 7 credits can pay for ice and your next score. Play Seamless Launch on an agenda you installed on an earlier turn.',
    title: 'Second shift',
    time: 'Week three · Friday · 05:50',
    location: 'Luz · bus stop',
    recap: eraseTape
      ? 'Gil is safe. It took a forced handover to save Luz. At the bus stop, Célia agreed to help Iara erase the tape. Luz asked them to keep it.'
      : 'Gil is safe. It took a forced handover to save Luz. Célia and Luz still want the twenty pairs. Iara wanted the tape erased. She’s stayed to see what protection the contract offers.',
    objective: eraseTape
      ? 'Erase every factory copy of Célia’s tape.'
      : 'Bind the factory to the twenty pairs.',
    stakes: eraseTape
      ? 'Célia has given Iara the codes. The factory keeps copies on all three central servers. Leave even one and Haas can make the next Luz without a partner or a day off.'
      : 'The broker who tried to buy a copy of Luz is back. If they take the tape from Archives, they can build rescuers with none of the rights Célia promised.',
    opponent: eraseTape ? 'HB · asset protection' : 'Runner · tape broker',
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
              'Célia deletes her own copy. Three more to go, on three factory servers. Haas will fight to keep every one. Célia passes Iara the codes.',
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
            iara('I’ll watch.'),
            scene(
              'Opening the factory for production opens an old backup of the raw brain-tape. A familiar Runner starts probing Archives.',
            ),
            celia('It’s the broker who tried to get a scan of Luz.'),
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
