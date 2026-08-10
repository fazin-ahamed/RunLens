import { describe, it } from "node:test";
import assert from "node:assert";
import { DaemonClient } from "../_client.js";

describe("daemon client event acknowledgements", () => {
  it("waits for durable emit response", async () => {
    const client = new DaemonClient();
    const sent: any[] = [];
    (client as any).ws = {
      send(message: string) {
        const request = JSON.parse(message);
        sent.push(request);
        queueMicrotask(() =>
          (client as any).handleMessage(JSON.stringify({ jsonrpc: "2.0", id: request.id, result: { accepted: 1 } })),
        );
      },
    };

    await client.emit({
      event_id: "01J00000000000000000000000",
      session_id: "01J00000000000000000000001",
      project_id: "01J00000000000000000000002",
      sequence: 0,
      source: { kind: "sdk" },
      kind: "test.event",
      severity: "info",
      utc_timestamp: new Date().toISOString(),
      monotonic_ns: 1,
      correlation_ids: [],
      payload_version: 1,
      payload: {},
      classification: "public",
      envelope_version: 2,
      schema_version: 1,
    } as any);

    assert.strictEqual(sent[0].method, "event.emit");
    assert.ok(sent[0].id);
  });

  it("rejects durable emit errors", async () => {
    const client = new DaemonClient();
    (client as any).ws = {
      send(message: string) {
        const request = JSON.parse(message);
        queueMicrotask(() =>
          (client as any).handleMessage(JSON.stringify({ jsonrpc: "2.0", id: request.id, error: { code: -32000, message: "rejected" } })),
        );
      },
    };

    await assert.rejects(() => client.emit({} as any), /rejected/);
  });

  it("rejects pending calls on disconnect", async () => {
    const client = new DaemonClient();
    (client as any).ws = { send() {}, close() {} };
    const pending = client.call("daemon.status");
    client.disconnect();

    await assert.rejects(() => pending, /Connection closed/);
  });
});
