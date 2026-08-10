import { runWithSpan, currentSpan, generateId } from "./context.js";
import type { DaemonClient } from "./_client.js";

export function createFastifyPlugin(client: DaemonClient, sessionId: string, projectId: string) {
  return (fastify: any, _opts: unknown, done: () => void) => {
    fastify.addHook("onRequest", (req: any, _reply: any, done: () => void) => {
      req.spanContext = { trace_id: generateId(), span_id: generateId() };
      req.startTime = Date.now();
      done();
    });
    fastify.addHook("onResponse", (req: any, reply: any, done: () => void) => {
      const span = req.spanContext;
      if (span) {
        client.emit({
          event_id: span.span_id,
          session_id: sessionId,
          project_id: projectId,
          sequence: 0,
          source: { kind: "sdk" },
          kind: "http.server.request",
          severity: reply.statusCode >= 500 ? "error" : reply.statusCode >= 400 ? "warning" : "info",
          utc_timestamp: new Date().toISOString(),
          monotonic_ns: Date.now() * 1_000_000,
          duration_ns: (Date.now() - (req.startTime || Date.now())) * 1_000_000,
          trace_id: span.trace_id,
          span_id: span.span_id,
          span_kind: "server",
          correlation_ids: [],
          payload_version: 1,
          payload: { method: req.method, url: req.url, status: reply.statusCode },
          classification: "public",
          envelope_version: 2,
          schema_version: 1,
        }).catch((error) => console.warn("runlens fastify event persistence failed", error));
      }
      done();
    });
    done();
  };
}
