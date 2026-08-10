# limitations

runlens is v0.1.0. a lot of stuff isnt perfect. heres what we know
about so you dont discover it the hard way.

## cross-platform

- **windows pseudo terminal** uses portable-pty's ConPTY backend. sometimes
  ConPTY drops the first byte of stdout on certain terminal widths.
  we force 120 cols to avoid it but your mileage may vary.
- **macOS** pseudo terminal support works but we dont test it regularly.
- file watcher uses platform backends (FSEvents on mac, inotify on
  linux, ReadDirectoryChangesW on windows). they all behave slightly
  differently.

## recorder

- **pseudo terminal signal handling is lossy.** portable-pty's ExitStatus has
  signal() as a private field so we only get exit codes.
- **pseudo terminal drain loop sleeps 25ms fixed.** fine for normal use but adds
  latency to session.end.
- **no interactive stdin.** we dont forward terminal input.
  record-only.
- **single-writer mutex around emit.** limits concurrent emitters
  to one. fine in practice since we only have one recorder plus
  occasional profiler writes.

## file watcher

- fixed 50ms debounce. no dynamic adjustment.
- default ignore list is conservative (target/, node_modules/, .git/).
  can be overridden but not enlarged per-project.
- watching 100K files eats noticeable memory. dont watch the whole
  filesystem.

## git

- shells out to `git`. costs 80-100ms on large dirty repos.
- intentionally not using libgit2 (avoids C dep). means no reflog or
  stash capture.

## env fingerprint

- the CLI enumerates process env when env capture is enabled; library callers
  pass the map in.
- preview-then-hash is a heuristic. long values with special chars
  are hash-only.

## privacy

- patterns are regex-based. cloud-issued rotated tokens may slip
  through.
- no differential privacy layer.
- interactive accept/reject for findings is coming later.

## bundle

- gzip only. no zstd yet.
- no incremental export. full export every time.
- symlinks in archives are read as regular files (conservative path
  guard).
- large payloads inflate the archive (in-memory read). streaming
  import is future work.

## compare / investigate

- `compare_sessions` shows explainable divergences but does not claim
  root cause. it can show: new event kinds, count changes (>10%
  threshold), proximity of first error, distinct error kinds.
- weights are hardcoded. config knob coming.

## MCP

- stdio transport handles initialize, tools/list, and tools/call locally. tool
  errors are returned in the MCP result with `isError: true`.
- HTTP transport binds to 127.0.0.1 only. LAN binding intentionally
  not provided. use SSH tunnel if you need it.

## storage

- no encryption at rest.
- WAL mode on. crash recovery is as good as SQLite gets. events
  mid-flight at SIGKILL may be lost.

## testing

- recorder has 12 unit tests but no integration test that spawns a
  real pseudo terminal child end-to-end. reason: ConPTY is flaky on the host we
  develop on. we test manually.
- VS Code extension is compiled-only, not packaged.
- Godot plugin is a source scaffold, not editor-verified.

## subcommands that are reserved, not implemented

these parse, show up in `runlens --help`, and then exit non-zero with
`not implemented yet`. they are a reserved cli surface, nothing more:

- `runlens dap` - no debug adapter client exists in the tree.
- `runlens matrix` - no matrix runner.
- `runlens hypothesis` - no hypothesis store.
- `runlens replay` - no capture or divergence engine.
- `runlens diagnose` - no diagnosis engine.
- `runlens regression` - no baseline store or comparison.
- `runlens checkpoint` - no content-addressed snapshot store, and no
  `checkpoints` table in the schema.

up to v0.1.0 these printed plausible results instead. `diagnose` reported
`No anomaly detected` at confidence `1.00` for every session, `replay analyse`
reported `No divergences detected` for every capture, and `checkpoint restore`
printed `Restored checkpoint ... to ...` without writing a file. a debugging
tool that fabricates a clean verdict is worse than one that refuses, so they
now fail loudly. the stub crates behind them (`runlens-diagnosis`,
`runlens-regression`, `runlens-workspace`) were removed rather than left in
the tree looking implemented.

## what we wont change (ever)

- we will never call the network during recording. all recording data stays local in SQLite under `.runlens/`.
- we will never publish telemetry.
- we will never silently drop redaction findings. redaction persistence is
  best-effort and is grouped into each recording run as `redaction_findings_total`;
  a persistence failure is surfaced as a warning in the record log rather than
  silently swallowed.
