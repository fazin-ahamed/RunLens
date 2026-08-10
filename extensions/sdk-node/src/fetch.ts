import { runWithSpan, currentSpan, generateId } from "./context.js";
import type { DaemonClient } from "./_client.js";

export function wrapFetch(client: DaemonClient, sessionId: string, projectId: string): typeof globalThis.fetch {
  const orig = globalThis.fetch;
  return async (input: RequestInfo | URL, init?: RequestInit) => {
    const spanId = generateId();
    const start = Date.now();
    try {
      const response = await runWithSpan(() => orig(input, init));
      const url = typeof input === "string" ? input : input instanceof URL ? input.href : input.url;
      try { await client.emit({
        event_id: spanId,
        session_id: sessionId,
        project_id: projectId,
        sequence: 0,
        source: { kind: "sdk" },
        kind: "http.client.request",
        severity: response.status >= 500 ? "error" : response.status >= 400 ? "warning" : "info",
        utc_timestamp: new Date().toISOString(),
        monotonic_ns: Date.now() * 1_000_000,
        duration_ns: (Date.now() - start) * 1_000_000,
        span_kind: "client",
        correlation_ids: [],
        payload_version: 1,
        payload: { url, method: (init?.method || "GET"), status: response.status },
        classification: "public",
        envelope_version: 2,
        schema_version: 1,
      }); } catch (emitError) { console.warn("RunLens failed to persist fetch event", emitError); }
      return response;
    } catch (err) {
      const url = typeof input === "string" ? input : input instanceof URL ? input.href : input.url;
      try {
        await client.emit({
        event_id: spanId,
        session_id: sessionId,
        project_id: projectId,
        sequence: 0,
        source: { kind: "sdk" },
        kind: "http.client.error",
        severity: "error",
        utc_timestamp: new Date().toISOString(),
        monotonic_ns: Date.now() * 1_000_000,
        duration_ns: (Date.now() - start) * 1_000_000,
        span_kind: "client",
        correlation_ids: [],
        payload_version: 1,
        payload: { url, method: (init?.method || "GET"), error: String(err) },
        classification: "sensitive",
        envelope_version: 2,
        schema_version: 1,
        });
      } catch (emitError) {
        console.error("RunLens failed to persist fetch error event", emitError);
      }
      throw err;
    }
  };
}
