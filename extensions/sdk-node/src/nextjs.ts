import { runWithSpan, currentSpan, generateId, type SpanContext } from "./context.js";
import type { DaemonClient } from "./_client.js";

interface NextHandler {
  (req: any, res: any): Promise<any>;
}

export function wrapNextApiHandler(client: DaemonClient, sessionId: string, projectId: string, handler: NextHandler): NextHandler {
  return async (req: any, res: any) => {
    const spanId = generateId();
    const start = Date.now();
    let span: SpanContext | undefined;
    try {
      await runWithSpan(() => {
        span = currentSpan();
        return handler(req, res);
      });
    } finally {
      client.emit({
        event_id: spanId,
        session_id: sessionId,
        project_id: projectId,
        sequence: 0,
        source: { kind: "sdk" },
        kind: "next.api",
        severity: (res.statusCode || 200) >= 500 ? "error" : (res.statusCode || 200) >= 400 ? "warning" : "info",
        utc_timestamp: new Date().toISOString(),
        monotonic_ns: Date.now() * 1_000_000,
        duration_ns: (Date.now() - start) * 1_000_000,
        trace_id: span?.trace_id,
        span_id: span?.span_id,
        parent_span_id: span?.parent_span_id,
        span_kind: "server",
        correlation_ids: [],
        payload_version: 1,
        payload: { url: req.url, method: req.method, status: res.statusCode },
        classification: "public",
        envelope_version: 2,
        schema_version: 1,
      }).catch((error) => console.warn("runlens nextjs event persistence failed", error));
    }
  };
}
