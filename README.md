# Trace Seven

An unofficial implementation of Null Signal Games’ Netrunner with an original rules engine, the Second Shift campaign, AI opponents and multiplayer.

## Play locally

Install Bun 1.4.4, Node.js 22.13+, npm 10+ and PostgreSQL. From the repository root, run `./play` and open [Trace Seven](http://127.0.0.1:4310).

The first launch installs the locked npm dependencies and builds the game. Artwork and voice clips are included, so you can play offline after setup. Local saves and generated builds stay out of Git.

Start with the teaching games, then try [faction sparring](game/SPARRING.md). All seven decks meet the bundled [Startup and Standard ban lists](game/FORMATS.md).

## Work on the game

- [Game guide](game/README.md) covers controls, development commands and saves.
- [Checks](game/CHECKS.md) and [AI results](game/AI.md) document test coverage and match results.
- [Card library](library/README.md) and [reference index](reference/README.md) supply card data, artwork, rules and rulings for the build. The library also includes [Worlds decklists](library/meta-decks/README.md).

For remote play, follow the [hosting and security guide](game/SECURITY.md). Keep the local launcher and database off the network.
