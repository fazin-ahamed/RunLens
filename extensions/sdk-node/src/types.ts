// Generated - do not edit. Regen via: cd extensions/sdk-protocol && python generate.py

export interface EventV2 {
  event_id: string;
  session_id: string;
  project_id: string;
  sequence: number;
  source: Record<string, unknown>;
  kind: string;
  severity: string;
  utc_timestamp: string;
  monotonic_ns: number;
  correlation_ids: string[];
  payload_version: number;
  payload: unknown;
  classification: string;
  envelope_version: number;
  schema_version: number;
  source_clock?: Record<string, unknown>;
  duration_ns?: number;
  thread_id?: string;
  task_id?: string;
  trace_id?: string;
  span_id?: string;
  parent_span_id?: string;
  span_kind?: string;
  correlation_id?: string;
  parent_event_id?: string;
  previous_hash?: string;
  current_hash?: string;
}

export const METHODS = {
  SESSION_START: "session.start",
  SESSION_STOP: "session.stop",
  EVENT_EMIT: "event.emit",
  EVENT_EMIT_BATCH: "event.emit_batch",
  DAEMON_STATUS: "daemon.status",
} as const;

export const DAEMON_URL = "ws://127.0.0.1:9876";
