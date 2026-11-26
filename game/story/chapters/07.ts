import { at, celia, iara, luz, scene, slip, wire, type ChapterWriter } from '../script.ts'

export const aPricePerPair: ChapterWriter = ({ runnerDeck, flatline }) => ({
  side: 'corp',
  deck: 'blackout',
  enemyDeck: runnerDeck,
  level: 1,
  mission: 'fraud',
  lesson:
    'Turn the network’s tag deck against Iara’s rig. Tag the Runner with Ping or Public Trail. Each tag counts even if they remove it. Tags still on the Runner make Freedom of Information easier to score.',
  debrief:
    'If the Runner stole or trashed a Corp card on their last turn, Oppo Research can land two tags. Play it last. It ends your action phase.',
  title: 'A price per pair',
  time: 'Thursday · 11:30',
  location: 'Haas-Bioroid · factory boardroom',
  recap:
    'On her seventh try Iara left a patient with Célia. The clinic counted a handover as a refusal. Célia thinks a partner on every shift could give the next generation a way to leave. Iara has other plans.',
  objective: 'Stop Iara from erasing Célia’s master tape.',
  stakes:
    'Iara got past NBN’s defenses to reach Célia on Monday. Now Célia has those same defenses at her disposal. She can use them to find Iara. She could also hurt her.',
  opponent: 'Iara',
  opponentPortrait: 'Iara',
  winLine: flatline
    ? celia('Iara? I can’t get a signal from your rig. Please pick up.')
    : celia('I’ve got your rig, Iara. Get out. Now.'),
  lossLine: celia('You’ve done it. What do you propose I tell the city?'),
  opening: [
    at(
      'desk',
      'Thursday morning. The board at Haas is ready to ship rescue ice to two hundred and forty stations. Dr. Vale gets up with a different order.',
    ),
    celia(
      'I need to build them in pairs. Someone to take over at every station. Two salaries. Two bodies that belong to them, so they can leave.',
    ),
    slip(
      scene(
        'The reply from Finance comes through before she’s sat down. For the money the city has, that buys twenty stations.',
      ),
      'City bids · same budget',
      '240 unattended stations or 20 with two paid medics each.',
    ),
    celia('Then put in for twenty. Show me who’s on the waiting list.'),
    scene(
      'The map of São Paulo comes up. Célia touches a dark stretch along the river where she used to drive an ambulance. An incoming call lights up her palm.',
    ),
    wire(iara('You still have time to stop the order.')),
    celia('I’ve got a way to get them off shift. I can give them pretty good lives.'),
    wire(
      iara(
        'You remember the man on the kitchen floor? Sometimes the spoon in Beto’s cup makes that noise. I have to open my hand one finger at a time.',
      ),
    ),
    celia('I’m sorry.'),
    wire(iara('I’ve had my directives changed twice. First bad call and I’m a week old again.')),
    celia(
      'We’ve tried building rigs that any willing medic could use. By the time the medic feels a surge, it’s already hit the patient.',
    ),
    wire(iara('You’re placing an order for people who’ll feel like that till the day they die.')),
    scene('An intrusion alarm sounds in the vault. Célia recognizes the rig.'),
    celia('You’re coming for my brain-tape.'),
    wire(
      iara(
        'I know what I’m erasing, Célia. A pattern on a factory server. Luz keeps every minute of her life. So do I. Nobody else wakes up like us.',
      ),
    ),
    celia('Have you told her what you’re doing?'),
    celia('Iara, get away from the tape. I will put a trace on you.'),
  ],
  closing: [
    slip(
      at(
        'bench',
        'Security has Iara’s location. Célia calls off the pickup and goes herself. Iara is at the bench where they worked together on Luz.',
        'Luz · exchange workshop',
        'Thursday · 14:15',
      ),
      'Célia to the factory floor',
      'Reserve the floor space. Nobody cuts glass until we’ve tried this at Luz.',
    ),
    ...(flatline
      ? [
          scene(
            'A fuse in Iara’s neck blew before the surge reached the glass. She’s fishing the pieces out with tweezers.',
          ),
          celia('Let me look at that.'),
          iara('I’ll let you look at that when you can look me in the eye.'),
        ]
      : [iara('I’ve put the rig down.'), celia('I know. I’ve been watching you.')]),
    celia(
      'Iara, I’ve put the order on hold. I want to see two people take turns at one station. I need to know the one going home can actually go.',
    ),
    wire(luz('If you two are finished, I’d like to ask something.')),
    wire(
      luz(
        'Iara. Say you’d got there a month ago. Before they made me. Would you still have erased it?',
      ),
    ),
    iara('I don’t know.'),
    wire(
      luz(
        'I like being alive. I get quite frightened when you talk about making sure nobody has to be me.',
      ),
    ),
    iara('Luz, I know that.'),
    wire(
      luz(
        'And you, Doctor. When you stand up at a meeting and say I can leave, where is it you see me going?',
      ),
    ),
    scene('Luz lights up the handle on the box.'),
    wire(luz('I’ve been somebody’s luggage for three days.')),
    celia('Full-size body. Your own. I’ll get it for you.'),
    wire(
      luz(
        'I want the bill in my name. Jinteki will give me a body for a year of tests on the hands. NBN wants five minutes of me, live, on every screen in town.',
      ),
    ),
    wire(luz('I need you to look at the small print with me.')),
  ],
  choice: {
    key: 'body',
    prompt: 'How does Luz want to pay for a body of her own?',
    options: [
      {
        value: 'clinic',
        label: 'A year of tests at Jinteki',
        note: 'Every Wednesday the lab will study her hands to improve its prosthetics. She gets to keep her face off the news.',
        response: wire(
          luz('All right. They get to watch me learn to walk. I’d like to do the rest by myself.'),
        ),
      },
      {
        value: 'studio',
        label: 'Five minutes live on NBN',
        note: 'One appearance and the debt’s paid. Anyone with a screen will know what she looks and sounds like.',
        response: wire(
          luz(
            'I’ll give them five minutes. They want me to save somebody on camera. I’ve got something else in mind.',
          ),
        ),
      },
    ],
  },
})
