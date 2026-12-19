# Retired Adaptive difficulty

Skirmish and campaign games offer Easy, Medium and Hard. Saved preferences and ongoing games that used Adaptive now use Medium. This keeps the opponent from seeing the player's decklist. Completed results and recordings retain their original history.

The bot no longer estimates player skill or adjusts its difficulty between turns. The [previous experiment and evaluations](https://github.com/PenguinToast/trace-seven/blob/11c045eef836ec4e8db4e7fd97fc89ebd10143de/game/ADAPTIVE.md) document the retired behavior.

## Retirement checks

The [responsive UI checks](CHECKS.md#responsive-ui-checks) passed in 80 Chromium and WebKit configurations, including short landscape phones, all iPhone Duo sizes, both hand preferences, hinges, safe areas and mixed input. They covered the guide, Skirmish and Campaign setup, saved preferences, changing difficulty, Hard's decklist warning, starting a game, opponent details and rematching an old result. Six German setup checks and 20 Japanese crowded-board checks also passed.

These browser checks used real components with local callbacks and synthetic boards. They did not cover physical devices, assistive technology or an end-to-end network game. The [server tests](tests/server/botMemory.test.ts) separately exercise saved matches, rematches and rewinds.
