# Playing the contact loans

I played the Runner by hand against the Corp bot using the Runner’s projected board, hand and action list. The opponent made its own choices. I advanced single-option prompts automatically. The probes below test choices and timing. There are too few games to estimate a win rate. The two finale samples were constructed openings with two safe exits and earned loans. I stopped once the relevant interaction played out.

## Technician

With Padma, Pichação and an invited Technician, I played the same Lab deal twice (`loan-hands-t-1`, attempt 6, III, HB). The Lab wanted two R&D breaches on different turns, then HQ for Ghost Probe.

On my first line I played Sure Gamble and used Window of Opportunity to install Pichação on the R&D ice. Scatter Field stopped me. Window only derezzes an already active guard. I fetched Unity with Mutual Favor, installed it and spent four credits on each R&D breach. Pichação let me recover the click on both passes. At the end I had to throw it away to fit Pressure Spike. I got through HQ on my last click of turn four.

On the replay I played Sure Gamble, fetched Unity, then used Window to install Unity and run R&D in the same click. This got the first breach on turn one and freed the memory I had spent on Pichação. On turn two I made the second breach, took the risk and saved up to install Pressure Spike. I finished HQ on turn three with zero credits. My first run mattered because of the install, even though the Corp had no rezzed ice to turn off yet.

I also tried spending Window on an already rezzed Jaguarundi with Pichação in a Padma finale (`loan-hands-tf-1`). The Corp paid to rez it again. This made the Corp spend four credits but left the encounter intact, and my decision to pass it unbroken cost me another tag and core damage. Save a way to handle the ice if the Corp is rich.

**Change.** The Technician preset pins Window and pairs it with Into the Depths when Pichação is available. The Lab hint calls out the tutor first, the installation fee and the compressed turn. Outside the Lab, the hint explains the risk of a second rez.

## Journalist

In an earlier Audit setup (`loan-hands-j-1`, attempt 6, III, Zahya, Jinteki), I pinned Solidarity Badge, installed it and chose HQ first. The Badge went unused. Both central breaches and the project were competing for clicks. I lost my grip to Boto on Server 1 and left with the safe payout. On another try I played Overclock without a fracter. Extra credits did nothing for me against Boto's barrier subroutines.

With the updated Audit setup on the same seed, I saw two advancement counters and Boto already rezzed. I played Sure Gamble, installed Makler, then used Overclock to pay five of the six credits needed to break Boto. After the successful theft I could fetch and install Sang Kancil in a single click with Mutual Favor. I breached HQ and R&D on turn two and published. The visible guard, pin and route all changed, so this is an example of a playable opening, not a controlled comparison.

In a separate finale (`loan-hands-jf-1`) I opened with the Badge, Azimat and Docklands Pass. A fruitless run at a guarded remote left me on three credits. I switched to an unguarded remote and paid for Reaper Function’s trash with Azimat. The Badge drew Clean Getaway at the start of my next turn. I subsequently tried running a Spin Doctor that disappeared before I could collect. A visible target still has to survive until access.

**Change.** The Journalist preset pins Overclock during raids and suggests the Badge at Headquarters. Reapply the preset at Headquarters to switch the opening pick. A saved raid loadout stays pinned until explicitly changed. The finale build includes a second Gourmand for turning accesses into trash and draws.

## The other loans

The Courier pairs Virtuoso with mark support when Zahya is available. The Dockworker offers Pennyshaver with cheap runs to build a payout. The Fence pairs Eye for an Eye with Steelskin Scarring for trashing directly from grip and Lie Low for tag management. These three are design candidates. They were checked for deck legality and correct opening cards, without manual matchup trials. The editor warns when a console competes with Swift.

With a loan unlocked, invite its contact, open **Edit 6 cards**, then **Use preset**. Adjust the six cards or pin a different one before choosing **Apply**. No loan costs a permanent slot, and accepting a preset is optional. The tests in [loans.test.ts](../tests/heist/loans.test.ts) cover all five contacts, all three Runners and eight signatures, raid and finale deck size, loan eligibility and preservation of the selected opener.
