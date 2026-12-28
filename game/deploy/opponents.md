# Optional Skirmish library

The game builds and runs on its own. A Linux host can install an optional
opponent for admin-only Skirmish. Without a valid first load the server
omits the capability and rejects deals at that level. The public three
choices and retired Adaptive level 3 keep their existing meanings.

The protected main release fetches a private x86-64 library by size and
SHA-256, separate from the media lock. Both test and publication builds
verify the pin and install it at `/usr/local/lib/trace7/opponent.so`.
The library runs in the game process with the same permissions. Trust
the library publisher, image registries and repository build cache.
Changing the binary requires a game release.

The [server adapter](../rust/server/src/native/neural/worker.rs) opens
verified weights through a versioned C interface. A decision contains the acting seat's
observation, legal offers, authorized registrations, a private random
sample when applicable and opaque history for that branch. The game applies
its [loop guard](../rust/AI.md) before inference. The library returns an
index into the offered subset and updated history. The game validates that
index, maps it to the full menu and commits both histories with the move.
Check both seats and saved history with the matching
library before changing this interface. The v1 observation includes a
signed integer `event_adjustment` on both players, even at zero. The
server derives it from the same event terms used by the rules.

A development server can set `TRACE7_NEURAL_LIBRARY` to an absolute
library path and `TRACE7_NEURAL_DIR` to a private folder containing
`latest.json` and the referenced object. Hosted servers use
a dedicated read-only private bucket with `TRACE7_NEURAL_R2_ENDPOINT`,
`TRACE7_NEURAL_R2_ACCESS_KEY_ID` and `TRACE7_NEURAL_R2_SECRET_ACCESS_KEY`.
The endpoint ends in `/trace7-neural`. The server fetches only
`v1/latest.json` and `v1/<sha256>.bin` through the HTTPS proxy.
Keep weights out of the checkout and image.

A replica checks the pointer on startup and every five minutes, with shorter
retries while unavailable. Before accepting a higher revision, the server
checks the length and checksum, loads the weights and plays both opening
decisions on a private starter deal through the actual library. The probe
uses no player data and writes no match. A `worker decision` failure means
the loaded model could not complete this check. Check the observation and
reply formats before retrying.
An in-flight decision keeps the previous weights. Roll back by publishing
a newer revision that references the earlier object. A failed refresh keeps
the current weights in service. Reconnect a tab opened before the first load.

## Check or reload one replica

The control listener binds to loopback only. For a local server use the
following commands. For a pod forward its port 4311 to a free local port
and set the HTTP Host header explicitly to `127.0.0.1:4311`.

```sh
curl -fsS http://127.0.0.1:4311/status
curl -fsS -X POST -H 'X-Trace7-Reload: 1' http://127.0.0.1:4311/reload
```

Neither operation accepts a URL or uploaded file. Browser requests with
an Origin are rejected. Check the revision, last successful check time
and failures on [each serving replica](../monitoring/README.md#did-the-latest-neural-policy-load).
A missing row may indicate stale telemetry. The existing AI panels
filter by difficulty, including Neural.
