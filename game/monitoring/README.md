# Trace Seven in Grafana

The two admin dashboards link to each other and carry over the selected time range. [Production monitoring](../README.md#production-monitoring) covers collector setup and publishing.

## Is the game working?

Start with [Service health](https://grafana.home.penguintoast.net/d/trace7-overview). The first two rows show status at the **end** of the selected range. A green HTTPS probe alone says little about gameplay. Check that the public guest probe got a WebSocket hello from the expected release and both workloads are ready.

| Symptom | Investigate |
| --- | --- |
| Unknown status or gaps | Check Monitor collection for scrape and workload read failures. Game telemetry is recent when **at least one** replica reported within 90 seconds. Use Sample age by replica to find partial gaps. |
| Moves feel slow | Compare queue and command p95. Rising queue wait means work is waiting to start. If write latency rises too, compare bot think time and unsuccessful commands. The two percentiles cannot be added. |
| Problems after rollout | Compare Public release with the releases serving requests and sockets. Open sockets count connections, including spectators and extra tabs. |
| Database size grows | Compare **Database size** with **Storage by game table** to see which tables account for the growth. Table sizes include indexes and large values. Expired data may leave reusable pages allocated. |
| Low disk space or stale backups | Check PostgreSQL disk available and Time since verified backup. Disk samples expire after 15 minutes. |

Every five minutes after cleanup, each instrumented replica reads PostgreSQL file sizes. `trace7_postgres_bytes` uses a fixed set of component labels for the database and game tables. Take the maximum by component because the pods share a database. Samples older than ten minutes drop out of the exporter. The panels also exclude replica series with no scrape in the last 90 seconds. Database size excludes WAL and backups. Use **PostgreSQL disk available** to see how much space is left for writes.

HTTP errors turn amber at 1% and red at 5%. Disk free turns amber below 20% and red below 10%. Home Assistant sends push notifications for sustained critical conditions. The [critical notifications runbook](https://github.com/PenguinToast/penguintoast-infrastructure/blob/main/infrastructure/trace7/monitoring.md#critical-notifications) lists the paging thresholds and delivery settings.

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
| AI workload | Time spent choosing a move, including attempts that never commit. Excludes scripted openings, Adaptive's evaluation of the human, pacing, queue wait and storage. Pauses can also come from quota or database failures. |
| Adaptive tiers | Number of decisions at each effective tier. Higher is stronger. A long game can contribute more decisions and span multiple tiers. |

Production win rates reflect the people, decks and formats actually played. Player skill, repeated games by one player, rewinds, early concessions and small samples can all affect them. Use controlled self-play to investigate a suspected imbalance.

### Missing data and estimates

Exports run every 10 seconds when enabled. Gameplay counters start at zero so rare events can register after a baseline scrape. Histograms start with their first observation. Events before the first scrape or immediately before a crash may be lost. There is no historical backfill.

Counts use Prometheus [`increase`](https://prometheus.io/docs/prometheus/latest/querying/functions/#increase) per series before summing across replicas. It accounts for resets and extrapolates to the edges of the window. Counts are rounded for display. Percentages use the unrounded estimates. Medians and p95 are estimated from histogram buckets. Empty panels can indicate too few observations, an idle cohort or missing instrumentation.

## Verify after rollout

Dashboard publication and game deployment run independently. A dashboard receipt confirms that Grafana serves the definitions. To check data flow, select a window covering the new release.

1. Confirm the serving release and fresh connection samples in Service health.
2. In Gameplay and AI, select that release. After a few scrapes, start a skirmish, play a few turns and finish it. Check for a start, choices, AI timing and a first finish. Conceding should only add to the concession column in the AI results table.
3. If the release is visible but no gameplay data arrives, inspect `trace7_matches_started_total{job="trace7-game",cluster="trace7-production"}` in Explore. Check that the collector forwards the new instruments and the `service_version` label.

The [dashboard definitions](dashboards/) are the source of truth. Each results table uses one instant query and Grafana’s [Grouping to matrix](https://grafana.com/docs/grafana/latest/visualizations/panels-visualizations/query-transform-data/transform-data/#grouping-to-matrix) transformation. Keep one numeric value per row and column pair when editing a table.
