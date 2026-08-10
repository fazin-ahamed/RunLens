import type { DaemonClient } from "./_client.js";
import { currentSpan, generateId } from "./context.js";
import type { EventV2 } from "./types.js";

async function makeDbEvent(
  client: DaemonClient,
  sessionId: string,
  projectId: string,
  sql: string,
  durationNs: number,
  kind: "query" | "execute",
): Promise<void> {
  const span = currentSpan();
  const normalized = sql.replace(/'[^']*'/g, "?").replace(/\b\d+\b/g, "?").replace(/\?+/g, "?").replace(/\s+/g, " ").trim();
  const ev: EventV2 = {
    event_id: generateId(),
    session_id: sessionId,
    project_id: projectId,
    sequence: 0,
    source: { kind: "sdk" },
    kind: "db.query",
    severity: "info",
    utc_timestamp: new Date().toISOString(),
    monotonic_ns: Date.now() * 1_000_000,
    duration_ns: durationNs,
    trace_id: span?.trace_id,
    span_id: span?.span_id,
    parent_span_id: span?.parent_span_id,
    span_kind: "client",
    correlation_ids: [],
    payload_version: 1,
    payload: { sql, sql_normalized: normalized, kind },
    classification: "public",
    envelope_version: 2,
    schema_version: 1,
  };
  await client.emit(ev);
}

export function wrapPg(
  client: any,
  sessionId: string,
  projectId: string,
  opts?: { daemonClient?: DaemonClient },
): any {
  const dc = opts?.daemonClient!;
  const origQuery = client.query.bind(client);
  client.query = async function wrappedQuery(text: string, params?: any[], callback?: Function) {
    const start = process.hrtime.bigint();
    try {
      return await origQuery(text, params, callback);
    } finally {
      const dur = Number(process.hrtime.bigint() - start);
      try { await makeDbEvent(dc, sessionId, projectId, text, dur, "query"); }
      catch (error) { console.warn("RunLens failed to persist database event", error); }
    }
  };
  return client;
}

export function wrapMysql2(
  pool: any,
  sessionId: string,
  projectId: string,
  opts?: { daemonClient?: DaemonClient },
): any {
  const dc = opts?.daemonClient!;
  const origExecute = pool.execute.bind(pool);
  pool.execute = async function wrappedExecute(sql: string, params?: any[], callback?: Function) {
    const start = process.hrtime.bigint();
    try {
      return await origExecute(sql, params, callback);
    } finally {
      const dur = Number(process.hrtime.bigint() - start);
      try { await makeDbEvent(dc, sessionId, projectId, sql, dur, "execute"); }
      catch (error) { console.warn("RunLens failed to persist database event", error); }
    }
  };
  return pool;
}
