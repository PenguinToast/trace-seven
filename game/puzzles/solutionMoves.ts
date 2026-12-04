// A single winning line per position for read-only playback. The number
// after a caption picks a particular copy among identical choices (1-based).
export const solutionMoves: Record<string, (string | [string, number])[]> = {
  'pocket-change': [
    'Play Petty Cash from Archives · 3₡', 'Play Nanomanagement · 4₡',
    'Install Project Ingatan → New remote · 0₡', 'Advance Project Ingatan · 1₡',
    'Advance Project Ingatan · 1₡', 'Advance Project Ingatan · 1₡', 'Score Project Ingatan',
  ],
  'impulse-control': [
    'Advance Fujii Asset Retrieval · 1₡', 'Advance Fujii Asset Retrieval · 1₡', 'Score Fujii Asset Retrieval',
    'Prevent 1', 'Play Neurospike · 3₡', 'Decline',
  ],
  'replacement-cost': [
    'Advance Azef Protocol · 1₡', 'Advance Azef Protocol · 1₡', 'Score Azef Protocol', 'Palisade', 'Yes',
    'The Holo Man', 'Server 2', 'Decline', 'Spend 1 click and 4 credits for advancement counters',
    'Off the Books', 'Score Off the Books',
  ],
  'chain-of-title': [
    'Advance Freedom of Information · 1₡', 'Score Freedom of Information', 'Rez Hype Machine · 0₡',
    'Play IP Enforcement · X₡', '2', 'Server 1', 'Decline', 'Yes', 'Stoke the Embers',
    'Trash to add 1 advancement counter', 'Advance Stoke the Embers · 1₡', 'Score Stoke the Embers',
  ],
  'low-tide': [
    'Rez Moon Pool · 3₡', 'Remove · recycle cards and advance', 'Sericulture Expansion', 'Send a Message',
    'Sericulture Expansion', 'Send a Message', 'Blood in the Water', 'Fujii Asset Retrieval',
    'Play Business As Usual · 0₡', 'Place 1 advancement on each of up to 2 cards', 'Blood in the Water',
    'Fujii Asset Retrieval', 'Play Seamless Launch · 1₡', 'Fujii Asset Retrieval',
    'Score Fujii Asset Retrieval', 'Fujii Asset Retrieval', 'Score Blood in the Water',
  ],
  'paid-overtime': [
    'Rez Wage Workers · 2₡', 'Advance Offworld Office · 1₡', 'Advance Offworld Office · 1₡',
    'Advance Offworld Office · 1₡', 'Advance Offworld Office · 1₡', 'Score Offworld Office',
  ],
  'late-edition': [
    'Advance Tomorrowʼs Headline · 1₡', 'Advance Tomorrowʼs Headline · 1₡', 'Score Tomorrowʼs Headline',
    'Draw 2 cards', 'Play End of the Line · 3₡',
  ],
  'liquid-assets': [
    'Play Bigger Picture · 0₡', 'Remove tags · take up to 5₡ each', 'Remove 2 · take 10₡',
    'Play Backroom Machinations · 2₡', 'Play Big Deal · 17₡', 'Yes',
  ],
  'coverage-map': [
    'Play Key Performance Indicators · 1₡', 'Install ice from HQ for free', 'Server 2', 'Place 1 advancement',
    'Play Flood the Market · 3₡', 'Score Project Vacheron',
  ],
  'foregone-conclusion': [
    'Advance See How They Run · 1₡', 'Score See How They Run', '1₡', 'Advance Ontological Dependence · 1₡',
    'Score Ontological Dependence',
  ],
  'third-strike': [
    'Advance Sting! · 1₡', 'Advance Sting! · 1₡', 'Score Sting!', 'Expend for 1 meat damage',
  ],
  'mixed-media': [
    'Install Send a Message → Server 1 · 0₡', 'Decline', 'Advance Send a Message · 1₡',
    'Reveal and trash Slash and Burn Agriculture · 1₡', 'Take a different action',
    'Spend 1 click and 4 credits for advancement counters', 'Send a Message', 'Score Send a Message',
  ],
  'forfeit-clause': [
    'Advance Kingmaking · 1₡', 'Score Kingmaking', '2', 'Greenmail', 'Rez Plutus · 0₡', 'Greenmail',
    'Spend 1 click and 4 credits for advancement counters', 'Project Ingatan', 'Score Project Ingatan',
  ],
  'bad-press': [
    'Advance Witch Hunt · 1₡', 'Score Witch Hunt', 'Yes', 'Reanimation Protocol',
    'Play Reanimation Protocol · 2₡', 'HQ', ['Score Regulatory Capture', 1], 'Score Regulatory Capture',
  ],
  'dead-drop': [
    'Play Seamless Launch · 1₡', 'Hybrid Release', 'Yes', 'Score Hybrid Release', 'Stoke the Embers',
    'Server 2', 'Decline', 'Yes', 'Stoke the Embers', 'Rez Vladisibirsk City Grid · 3₡',
    'Move 2 advancement counters', 'Advance Stoke the Embers · 1₡', 'Score Stoke the Embers',
  ],
  'perfect-pitch': [
    'Play Touch-ups · 2₡', 'event', 'Sure Gamble', 'Jailbreak', 'Rez Vera Ivanovna Shuyskaya · 3₡',
    'Rez Storgotic Resonator · 2₡', 'Score Fujii Asset Retrieval', 'Vera Ivanovna Shuyskaya', 'Yes', 'Carmen',
    'Spend 1 power · 1 net damage',
  ],
  'grand-opening': [
    'Rez Humanoid Resources · 1₡', 'Trash · gain 4, draw 3, install and play', 'Méliès City Luxury Line',
    'Server 1', 'Decline', 'Gain 2 credits', 'Remastered Edition', 'Server 2', 'Decline',
    'Shipment from Vladisibirsk', 'Méliès City Luxury Line', 'Méliès City Luxury Line', 'Remastered Edition',
    'Remastered Edition', 'Rez Vladisibirsk City Grid · 3₡', 'Move 2 advancement counters',
    'Score Remastered Edition', 'Remastered Edition', 'Hype Machine', 'Server 1', 'Decline',
    'Place 1 advancement counter', 'Méliès City Luxury Line', ['Rez Hype Machine · 0₡', 1],
    'Trash to add 1 advancement counter', 'Rez Hype Machine · 0₡', 'Trash to add 1 advancement counter',
    'Score Méliès City Luxury Line', 'Méliès City Luxury Line', 'Decline', 'Advance Offworld Office · 1₡',
    'Score Offworld Office',
  ],
  'closing-bell': [
    'Rez Tranquility Home Grid · 1₡', 'Play Sudden Commandment · 1₡', 'Kakurenbo', 'Send a Message',
    'Send a Message', 'Server 2', 'Decline', 'Gain 2 credits', 'Yes', 'Rez The Holo Man · 2₡',
    'Spend 1 click and 4 credits for advancement counters', 'Send a Message', 'Score Send a Message',
    'Send a Message', 'Ansel 2.0', 'realloc()', 'Score Luminal Transubstantiation', 'Myōshu',
    'Play realloc() · 0₡', 'Whitespace', 'Play Myōshu · 10₡',
  ],
  'geometric-series': [
    'Play Shipment from Vladisibirsk · 1₡', 'Drago Ivanov', 'Drago Ivanov', 'Drago Ivanov',
    'Charlotte Caçador', 'Rez Drago Ivanov · 0₡', 'Spend 2 advancements · tag the Runner',
    'Spend 2 advancements · tag the Runner', 'Rez Charlotte Caçador · 0₡', 'Trash · gain 3',
    'Rez Malapert Data Vault · 1₡', 'Score Freedom of Information', 'Yes', 'Vicsek', ['Play Unleash · 0₡', 1],
    'Vicsek', 'R&D', ['Vicsek', 1],
    'Do X net damage and give the Runner X tags. X is equal to the number of tags the Runner has.',
    'Play Unleash · 0₡',
    'Do X net damage and give the Runner X tags. X is equal to the number of tags the Runner has.',
  ],
  'cover-charge': [
    'Play Clean Getaway · 3₡', 'Archives', 'Approach Archives', 'Run Server 1', 'Approach Server 1',
    'Pay 5 credits', 'Server 1 · root 1', 'Steal Offworld Office',
  ],
  'change-of-address': [
    'Run HQ', 'Fully break Flyswatter · 1₡', 'Approach HQ', 'Steal Project Ingatan', 'Flyswatter',
    'Run Server 1', 'Fully break Flyswatter · 1₡', 'Approach Server 1', 'Steal Offworld Office',
  ],
  'third-from-the-top': [
    'Run R&D', 'Fully break Palisade · 1₡', 'Approach R&D', 'Trash Gourmand to trash this card and draw 1',
    'Yes', 'Run R&D · extra access per virus', 'Fully break Palisade · 1₡', 'Approach R&D', 'Leave card',
    'Steal Orbital Superiority',
  ],
  'seed-money': [
    'Play Jailbreak · 0₡', 'HQ', 'Approach HQ', 'Leave card', 'Leave card', 'Leave card', 'Yes',
    'Load 1 and take all credits', 'Play Mutual Favor · 0₡', 'Carmen', 'Yes', 'Run Server 1',
    'Fully break Ballista · 3₡', 'Approach Server 1', 'Steal Project Ingatan',
  ],
  'pressure-test': [
    'Run a new central · take 3₡ on success', 'Archives', 'Approach Archives', 'Run R&D', 'Approach R&D',
    'Leave card', 'Play Overclock · 1₡', 'HQ', '+1 strength · 2₡', '+1 strength · 2₡', 'Break up to 2 · 1₡',
    ['↳ End the run.', 1], '↳ End the run.', 'Let 1 subroutine fire', 'Approach HQ', 'Leave card',
    'Play Deep Dive · 2₡', 'Offworld Office', 'Steal Offworld Office', 'Orbital Superiority',
    'Steal Orbital Superiority',
  ],
  'fresh-coat': [
    'Play Rejig · 0₡', 'Gauss', 'Run Server 1', 'Fully break Palisade · 1₡', 'Approach Server 1',
    'Steal Offworld Office',
  ],
  'express-delivery': [
    'Run R&D · reveal 3 and trash 1', 'Approach R&D', 'Project Vacheron', 'Run Archives', 'Approach Archives',
    'Steal Project Vacheron',
  ],
  'silent-running': [
    'Run R&D', 'Pay 2 credits to prevent this barrier ending the run', 'Let 2 subroutines fire',
    'Approach R&D', 'Yes', 'Leave card', 'Steal Orbital Superiority',
  ],
  'cold-call': [
    'Run HQ', 'Approach HQ', 'Maglectric Rapid (748 Mod)', 'Yes', 'Manegarm Skunkworks', 'Leave card',
    'Run Server 1', 'Approach Server 1', 'Server 1 · root 1', 'Steal Project Ingatan · return 2 random cards',
  ],
  'inside-job': [
    'Play Transfer of Wealth · 0₡', 'Approach HQ', 'Manuel Lattes de Moura', 'Steal Offworld Office',
    'Steal Project Ingatan', 'Run Server 1', 'Approach Server 1', 'Steal Bellona · 5₡',
  ],
  'last-word': [
    'Run R&D', 'Fully break Kessleroid · 1₡', 'Approach R&D', 'Reorder R&D', 'Offworld Office',
    'Fujii Asset Retrieval', 'Hedge Fund', 'Spend a power counter to breach R&D', 'Spend 1',
    'Steal Offworld Office', 'Steal Fujii Asset Retrieval',
  ],
  'return-to-sender': [
    'Run R&D', 'Approach R&D', 'No', 'Steal Above the Law', 'Server 1 · root 1', 'Play Reprise · 2₡',
    'Server 2 · root 1', 'Yes', 'HQ', 'Approach HQ', 'Yes', 'Steal Vulnerability Audit', 'Leave card',
    'Steal Offworld Office',
  ],
  'six-of-a-kind': [
    'Play In the Groove · 0₡', 'Play Illumination · 0₡', 'Approach R&D', 'Docklands Pass', 'Draw 1 card',
    'Poison Vial', 'Draw 1 card', 'Euler', 'Gain 1₡', 'Leave card', 'Install T400 Memory Diamond · 2₡',
    'Gain 1₡', 'Play Khusyuk · 3₡', 'Approach R&D', '2₡ · Set aside 6', 'Orbital Superiority',
    'Steal Orbital Superiority',
  ],
  'some-assembly-required': [
    'Play The Price · 1₡', 'Strike Fund', 'Yes', 'Yes', 'Pantograph', 'Play Trick Shot · 1₡',
    'Fully break Palisade · 1₡', 'Approach next ice', 'Fully break Palisade · 1₡', 'Approach R&D',
    'Steal Offworld Office', 'Whistleblower', 'Steal SDS Drone Deployment · trash 1 installed program',
    'Cleaver', 'Run Server 1', 'Approach Server 1', 'Pay 5 credits', 'Yes', 'Bellona', 'Server 1 · root 1',
  ],
  'the-fourth-key': [
    'Run HQ', 'Fully break Flyswatter · 1₡', 'Approach HQ',
    'Steal SDS Drone Deployment · trash 1 installed program', 'Mayfly', 'Run R&D',
    'Spend 2 power counters to break up to 2 subroutines', ['↳ End the run.', 1], '↳ End the run.',
    'Approach R&D', 'Steal Greenmail', 'Run Archives', 'Approach Archives', 'Superconducting Hub',
    'Steal Superconducting Hub', 'Leave card', 'Trash to find and install a card for free', 'resource',
    'Hannah "Wheels" Pilintra', 'Spend and regain 1 click to run a remote', 'Approach Server 1',
    'Steal Méliès City Luxury Line · spend 1 click',
  ],
  'wet-paint': [
    'Install Pichação · 1₡', 'Palisade', 'Run HQ', 'Fully break Palisade · 1₡', 'Pichação', 'Yes',
    ['Flyswatter', 1], 'Approach next ice', 'Fully break Palisade · 1₡', 'Yes', 'Approach HQ',
    'Approach server', 'Steal Above the Law', 'Palisade', ['Flyswatter', 2], 'Run R&D',
    'Fully break Palisade · 1₡', 'Approach R&D', 'Approach server',
    'Steal SDS Drone Deployment · trash 1 installed program', 'Cleaver', 'Palisade', ['Flyswatter', 3],
    'Trash Simulchip · Install from heap for 3₡ less', 'Rising Tide', 'Run Server 1',
    'Fully break Palisade · 1₡', 'Approach Server 1', 'Server 1 · root 1',
    'Steal Offworld Office · return 2 random cards',
  ],
  'service-entrance': [
    'Play Always Have a Backup Plan · 2₡', 'Archives', 'Mu Safecracker', 'Let 2 subroutines fire', 'Yes',
    'Lucky Charm', 'Yes', 'Approach Archives', 'Steal Vulnerability Audit', 'Play Privileged Access · 0₡',
    'Boomerang', 'Approach Archives', 'Install a resource from the heap for 2₡ less', 'Eru Ayase-Pessoa',
    'Baker', 'Run Archives · may redirect for 1 stealth credit', 'Docklands Pass', 'Approach Archives', 'HQ',
    'Steal Bellona · 5₡', 'Spend 1 click and take a tag to run Archives', 'Approach Archives',
    'Next card from R&D', 'Leave card', 'Next card from R&D', 'Steal False Lead',
  ],
  'scar-tissue': [
    'Play Finality · 2₡', 'Strike Fund', 'Yes', 'Buffer Drive', 'Strike Fund', 'Yes',
    'Trash 1 grip card for +3 strength', 'Steelskin Scarring', 'Yes',
    'Remove Buffer Drive from the game · Put a heap card on top of your stack',
    'Trash 1 grip card for +3 strength', 'Steelskin Scarring', 'Yes', 'Trash 1 grip card for +3 strength',
    'Steelskin Scarring', 'Yes', 'Break 1 · 1 virus counter', 'Approach R&D', 'Steal Superconducting Hub · 3₡',
    'Steal Offworld Office · 3₡', 'Yes', 'Steal Offworld Office · 3₡', 'Steal Offworld Office · 3₡',
  ],
  'leapfrog': [
    'Play Into the Depths · 1₡', 'R&D', 'Install a program during the run · Only trojans stay', 'Palisade',
    'Spend a virus counter to add an ice subtype', 'barrier', 'Fully break Tithe · 2₡', 'Approach next ice',
    'Fully break Palisade · 2₡', 'Flux Capacitor', 'Curupira', 'Approach next ice', 'Yes', 'Approach R&D',
    'Gain 4₡', 'Charge · add 1 power counter', 'Devadatta Drone', 'The Twinning', 'Spend 2 · +2 accesses',
    'Spend 1', 'Steal Next Big Thing', 'Leave card', 'Leave card', 'Steal Bellona · 5₡',
  ],
  'side-channel': [
    'Play Pinhole Threading · 1₡', 'Archives', 'Approach Archives', 'Djupstad Grid',
    'Carnivore · trash 2 cards from grip to trash this card', 'Jailbreak',
  ],
  'stress-fracture': [
    'Run Archives', 'Approach Archives', 'Run Server 1', 'Take 1 tag to give the ice −2 strength',
    'Ice −1 strength · spend a virus', 'Ice −1 strength · spend a virus',
    'Pay 2₡ · Trash Arruaceiras Crew and the encountered ice',
  ],
  'controlled-burn': [
    'Play Charm Offensive · 0₡', 'Approach Archives', 'The Red Room',
    'Trash Gourmand to trash this card and draw 1', 'Pharos', 'Trash and suffer 1 core damage to run a remote',
    'Fully break Palisade · 3₡', 'Approach Server 1',
  ],
  'paid-in-full': [
    'Advance Drago Ivanov · 1₡', 'Spend 2 advancements · tag the Runner', 'Gain 2 credits',
    'Play Retribution · 1₡', 'Pennyshaver',
  ],
  'margin-call': [
    ['Play Bigger Picture · 0₡', 1], 'Give 1 tag', 'Play Bigger Picture · 0₡',
    'Remove tags · take up to 5₡ each', 'Remove 2 · take 10₡', 'Play Game Over · 4₡', 'hardware · 3',
  ],
  'open-pit': [
    'Play Trust Operation · 0₡', 'The Class Act', 'Ansel 2.0', 'HQ', 'Play Business As Usual · 0₡',
    'Place 1 advancement on each of up to 2 cards', 'Colossus', 'Kimberlite Field', 'Score Kimberlite Field',
    'Ansel 2.0', 'Carnivore', 'Play Unleash · 0₡',
    'Trash 1 installed program. If there are 3 or more hosted advancement counters, instead trash 1 installed program and 1 installed resource.',
    'Cleaver', 'Red Team',
  ],
}
