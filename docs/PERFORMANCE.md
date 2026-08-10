# performance

RunLens has no checked-in benchmark suite or reproducible host measurements.
Older exact timings and throughput claims were removed rather than presented as
general guarantees.

## Current cost centers

- Each recorded event is redacted, sealed into the hash chain, and persisted in
  SQLite before the recorder continues.
- A shared storage connection serializes writes so event order remains
  deterministic.
- Git snapshots, environment fingerprints, file watching, and profiling add
  work only when enabled by the recording options.
- Bundle export and import use gzip tar archives and one JSON file per event.

Actual cost depends on event volume, payload size, enabled collectors, storage,
filesystem, and host workload.

## Measure locally

Use a release build and compare the same command with optional collectors
enabled and disabled. Record wall-clock time, event count, archive size, and
chain verification time for your workload. Treat those measurements as local
observations, not project-wide limits.

When a reproducible benchmark harness exists, publish its workload, host,
toolchain, build profile, and raw results here.
