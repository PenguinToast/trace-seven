# Trace Seven in Grafana

The two admin dashboards link to each other and carry over the selected time range. [Production monitoring](../README.md#production-monitoring) covers collector setup and publishing.

## Is the game working?

Start with [Service health](https://grafana.home.penguintoast.net/d/trace7-overview). The first two rows show status at the **end** of the selected range. A green HTTPS probe alone says little about gameplay. Check that the public guest probe got a WebSocket hello from the expected release and both workloads are ready.

| Symptom | Investigate |
| --- | --- |
| Unknown status or gaps | **Game telemetry** requires a connection sample from at least one replica within 90 seconds. **Gameplay feed** in Monitor collection checks for a fresh skirmish counter on every replica with fresh connection data. An idle replica still exports zero. Check Sample age by replica for missing pods. |
| Moves feel slow | Compare queue wait and command p95. The two percentiles cannot be added. If jobs are piling up, check which tasks occupy the queue. For slow bots compare think time with overall bot queue time. |
| Players cannot connect | Check upgrades before looking at hello outcomes. A refusal at the origin, rate or capacity check never becomes a command. The guest probe contributes regular upgrades and closes. |
| Frequent disconnects | Compare closes with upgrades and rollout times. Look for hello or heartbeat timeouts, frame limits and send backpressure. An abnormal close alone does not identify the cause. |
| A saved board opens without controls | Check **Save recovery** in Gameplay and AI for the serving release. Failed verification can leave a recording readable even when play cannot resume. |
| Slow or restarting pods | Compare CPU use with the fraction of time all runnable tasks were stalled. Check memory against the container limit and recent OOM events. These panels cover game, proxy and database containers and omit source samples 90 seconds old or older. |
| Problems after rollout | Compare Public release with the releases serving requests and sockets. Open sockets count connections, including spectators and extra tabs. |
| Database size grows | Compare **Database size** with **Storage by game table** to see which tables account for the growth. Table sizes include indexes and large values. Expired data may leave reusable pages allocated. |
| Low disk space or stale backups | Check PostgreSQL disk available and Time since verified backup. Disk samples expire after 15 minutes. |

Every five minutes after cleanup, each instrumented replica reads PostgreSQL file sizes. `trace7_postgres_bytes` uses a fixed set of component labels for the database and game tables. Take the maximum by component because the pods share a database. Samples older than ten minutes drop out of the exporter. The panels also exclude replica series with no scrape in the last 90 seconds. Database size excludes WAL and backups. Use **PostgreSQL disk available** to see how much space is left for writes.

The five-minute HTTP error percentage excludes health checks so probes cannot dilute player traffic. It includes 5xx responses and aborted requests, turns amber at 1% and red at 5%, and stays blank without traffic. The long-term HTTP rollups include probes. Disk free turns amber below 20% and red below 10%. Home Assistant sends push notifications for sustained critical conditions. The [critical notifications runbook](https://github.com/PenguinToast/penguintoast-infrastructure/blob/main/infrastructure/trace7/monitoring.md#critical-notifications) lists the paging thresholds and delivery settings.

### Live play

- `trace7_websocket_upgrades_total` counts accepted and refused handshakes that reach the server. Capacity means all pending hello slots were occupied. Protocol includes interrupted handshakes. `trace7_websocket_closes_total` assigns one reason per accepted connection. Local limits and timeouts take priority over the observed close class. Close capacity refers to the per-socket or process frame limit. The server exports neither raw codes nor close text.
- Each replica runs a single queue. The rate of `trace7_queue_busy_seconds_total` gives the fraction of wall time spent on commands, bots, cluster updates, presence or maintenance. It includes in-flight work and database waits. A bot's pacing timer runs outside the queue. `trace7_queue_waiting` excludes the running job and can miss short bursts.
- `trace7_queue_errors_total` counts exceptions reaching the shared error handler. Commands and bot moves that handle their own failures appear in command outcomes and AI pauses instead.

The final section uses long-term, five-minute service rollups. All other panels, including gameplay, depend on raw Prometheus retention.

## What are players and bots experiencing?

[Gameplay and AI](https://grafana.home.penguintoast.net/d/trace7-game) opens on the last day across all releases. **Release** filters by the build that emitted the event. A match can start on one build and finish on another. Use the table filters and sort by sample size before comparing results.

| Measure | What counts |
| --- | --- |
| Starts and finishes | New tables and first finishes within the window. A finish can come from an earlier start. Reopening a finished game preserves its original result in telemetry. Lesson free play remains a lesson. |
| AI win rate | Bot wins divided by non-conceded skirmish finishes for each AI seat and selected difficulty. Concessions appear separately. A cohort with only concessions has no win rate. |
| Faction win rate | Corp wins divided by non-conceded finishes with both factions known. Skirmish pools difficulties and AI seats. Multiplayer has its own rows. |
| Decisions and runs | Committed choices and run outcomes, including branches later rewound. Multiple choices can belong to a single click action. Remotes share one category. |
| Match time and rounds | Wall time through first finish, including time offline, and Corp turns begun. Both include concessions. |
| AI workload | `trace7_ai_attempts_total` counts unscripted choices, including attempts that never commit. The separate think-time histogram excludes Adaptive's evaluation of the human, pacing, queue wait and storage. Pauses can also come from quota or database failures. |
| First endings | Heist distinguishes project scored, job complete, bonus secured and lockdown. Older builds grouped these under alternate. |
| Adaptive tiers | Number of decisions at each effective tier. Higher is stronger. A long game can contribute more decisions and span multiple tiers. |

Production win rates reflect the people, decks and formats actually played. Player skill, repeated games by one player, rewinds, early concessions and small samples can all affect them. Use controlled self-play to investigate a suspected imbalance.

### Save recovery

`trace7_restores_total` counts live engine requests, including repeated reads, rewinds and attempts inside rolled-back transactions. One command may request the engine several times. A cached request reuses the exact head. Incremental recovery loads missing moves from a cached parent. Cold recovery starts at the opening. A successful cold retry after incremental verification fails counts once as fallback.

Invalid covers failed verification and release incompatibility. Error covers unexpected exceptions. Neither outcome establishes data loss. `trace7_restore_duration_seconds` times only successful rebuilds, including the failed incremental work on a fallback. Exact cache hits stay out of the percentile.

### Missing data and estimates

Exports run every 10 seconds when enabled. Gameplay counters start at zero so rare events can register after a baseline scrape. Histograms start with their first observation. Events before the first scrape or immediately before a crash may be lost. There is no historical backfill.

Counts use Prometheus [`increase`](https://prometheus.io/docs/prometheus/latest/querying/functions/#increase) per series before summing across replicas. It accounts for resets and extrapolates to the edges of the window. Counts are rounded for display. Percentages use the unrounded estimates. Medians and p95 are estimated from histogram buckets. Empty panels can indicate too few observations, an idle cohort or missing instrumentation.

## Verify after rollout

Dashboard publication and game deployment run independently. A dashboard receipt confirms that Grafana serves the definitions. Update the [raw scrape](https://github.com/PenguinToast/penguintoast-infrastructure/blob/main/infrastructure/kubernetes/apps/prometheus/raw-prometheus.yml) before the [collector](https://github.com/PenguinToast/penguintoast-infrastructure/blob/main/infrastructure/trace7/kubernetes/otel-collector.yaml). The game owns metric types and bounded label values. The collector keeps a single list of game label names. New `trace7_` metrics can reuse them. Reserve `trace7_container_` and `trace7_postgres_filesystem_` for the worker and disk receivers. Size the scrape for overlapping releases because exceeding a scrape limit drops the entire response. Select a window covering the new release.

1. Confirm the serving release, fresh connection samples and green Gameplay feed in Service health. Check upgrades and closes around a reconnect, and queue occupancy during play.
2. In Gameplay and AI, select that release. After a few scrapes, start a skirmish, play a few turns and finish it. Check for a start, choices, AI timing and a first finish. Conceding should only add to the concession column in the AI results table.
3. Reopen an active save and check Restore attempts. A warm replica can report only cache hits. A first rebuild needs another observation after the initial sample to show latency.
4. If the release is visible but no gameplay data arrives, inspect `trace7_matches_started_total{job="trace7-game",cluster="trace7-production"}` in Explore. Check the collector’s shared label list, the `service_version` label and the scrape sample count.

### Refactor the dashboards

Put one JSON definition per dashboard directly in the [dashboards directory](dashboards/). CI publishes the complete set to the **Trace Seven** folder. Add a file to create a dashboard, or remove it to retire that dashboard. To keep a dashboard's URL when moving panels or renaming its file, keep its `uid`. Removing all definitions deliberately clears the managed set. Keep the directory's tracked `.gitattributes` file so CI can verify that checkout succeeded.

Give each dashboard a unique title and a unique UID starting with `trace7-` (40 characters maximum). Use lowercase ASCII letters, digits, underscores and hyphens for filenames and UIDs. Start filenames and UID suffixes with a letter or digit. Filenames, including `.json`, can be up to 120 characters. Dashboard links use `/d/<uid>` for a dashboard in the same set.

The publisher discovers the dashboards on each run. Each file can have up to 48 panels including rows and 128 KiB of UTF-8 JSON. All source files plus their filenames share a 400 KiB budget to fit the publication and rollback data in Kubernetes. Run `python3 -B game/monitoring/publish_dashboards.py check` before pushing. A successful CI receipt covers the exact filenames and contents and reports Grafana's version for each file.

Service health currently uses all 48 panels. Each results table uses one instant query and Grafana’s grouping-to-matrix transformation. Keep one numeric value per row and column pair when editing a table. [Grafana transformation reference](https://grafana.com/docs/grafana/latest/visualizations/panels-visualizations/query-transform-data/transform-data/#grouping-to-matrix)
