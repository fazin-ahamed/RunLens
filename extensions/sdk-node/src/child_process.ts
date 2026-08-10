import { spawn, exec, type ChildProcess, type ExecOptions } from "child_process";
import { runWithSpan, currentSpan, generateId } from "./context.js";
import type { DaemonClient } from "./_client.js";

export function wrapSpawn(client: DaemonClient, sessionId: string, projectId: string) {
  return (command: string, args?: readonly string[], options?: any): ChildProcess => {
    const spanId = generateId();
    const start = Date.now();
    const child = spawn(command, args, options);
    const emitDone = (code: number | null) => {
      client.emit({
        event_id: spanId,
        session_id: sessionId,
        project_id: projectId,
        sequence: 0,
        source: { kind: "sdk" },
        kind: "process.spawn",
        severity: code === 0 ? "info" : "warning",
        utc_timestamp: new Date().toISOString(),
        monotonic_ns: Date.now() * 1_000_000,
        duration_ns: (Date.now() - start) * 1_000_000,
        correlation_ids: [],
        payload_version: 1,
        payload: { command, args, exit_code: code },
        classification: "public",
        envelope_version: 2,
        schema_version: 1,
      }).catch((error) => console.warn("runlens child_process event persistence failed", error));
    };
    child.on("exit", emitDone);
    child.on("error", () => emitDone(null));
    return child;
  };
}

export function wrapExec(client: DaemonClient, sessionId: string, projectId: string) {
  return (command: string, options?: ExecOptions, callback?: (...args: any[]) => void): ChildProcess => {
    const spanId = generateId();
    const start = Date.now();
    const child = exec(command, options, (error, stdout, stderr) => {
      client.emit({
        event_id: spanId,
        session_id: sessionId,
        project_id: projectId,
        sequence: 0,
        source: { kind: "sdk" },
        kind: "process.exec",
        severity: error ? "error" : "info",
        utc_timestamp: new Date().toISOString(),
        monotonic_ns: Date.now() * 1_000_000,
        duration_ns: (Date.now() - start) * 1_000_000,
        correlation_ids: [],
        payload_version: 1,
        payload: { command, exit_code: error?.code || 0, stdout_len: stdout.length },
        classification: "public",
        envelope_version: 2,
        schema_version: 1,
      }).catch((error) => console.warn("runlens child_process event persistence failed", error));
      if (callback) callback(error, stdout, stderr);
    });
    return child;
  };
}
