import type { Request, Response, NextFunction } from "express";
import { runWithSpan, currentSpan } from "./context.js";
import type { DaemonClient } from "./_client.js";

export function createExpressMiddleware(client: DaemonClient, sessionId: string, projectId: string) {
  return (req: Request, res: Response, next: NextFunction) => {
    try {
      runWithSpan(() => {
        const span = currentSpan()!;
        const start = Date.now();
        res.on("finish", () => {
          client.emit({
            event_id: span.span_id,
            session_id: sessionId,
            project_id: projectId,
            sequence: 0,
            source: { kind: "sdk" },
            kind: "http.server.request",
            severity: res.statusCode >= 500 ? "error" : res.statusCode >= 400 ? "warning" : "info",
            utc_timestamp: new Date().toISOString(),
            monotonic_ns: Date.now() * 1_000_000,
            duration_ns: (Date.now() - start) * 1_000_000,
            trace_id: span.trace_id,
            span_id: span.span_id,
            parent_span_id: span.parent_span_id,
            span_kind: "server",
            correlation_ids: [],
            payload_version: 1,
            payload: { method: req.method, path: req.path, status: res.statusCode },
            classification: "public",
            envelope_version: 2,
            schema_version: 1,
          }).catch((error) => console.warn("runlens express event persistence failed", error));
        });
        next();
      });
    } catch (e) {
      next(e);
    }
  };
}
