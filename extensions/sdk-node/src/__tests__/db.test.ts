import { describe, it, mock } from "node:test";
import assert from "node:assert";
import { wrapPg, wrapMysql2 } from "../db.js";

describe("db adapters", () => {
  const mockClient = { emit: mock.fn((_: any) => Promise.resolve()) };

  it("wrapPg returns wrapped client with query method", () => {
    const client = { query: mock.fn() };
    const wrapped = wrapPg(client, "sid", "pid", { daemonClient: mockClient as any });
    assert.ok(wrapped);
    assert.strictEqual(typeof wrapped.query, "function");
  });

  it("wrapPg wrapped query calls original", async () => {
    let called = false;
    const client = { query: mock.fn((_text: string) => { called = true; }) };
    const wrapped = wrapPg(client, "sid", "pid", { daemonClient: mockClient as any });
    await wrapped.query("SELECT 1");
    assert.ok(called);
  });

  it("emits EventV2 wire fields", async () => {
    const emit = mock.fn((_: any) => Promise.resolve());
    const client = { query: mock.fn(() => Promise.resolve()), emit };
    const wrapped = wrapPg(client, "sid", "pid", { daemonClient: client as any });

    await wrapped.query("SELECT 1");

    const event = emit.mock.calls[0].arguments[0];
    assert.strictEqual(event.event_id.length > 0, true);
    assert.strictEqual(event.session_id, "sid");
    assert.strictEqual(event.project_id, "pid");
    assert.deepStrictEqual(event.source, { kind: "sdk" });
    assert.deepStrictEqual(event.correlation_ids, []);
    assert.strictEqual(event.payload_version, 1);
    assert.strictEqual(event.envelope_version, 2);
    assert.strictEqual(event.schema_version, 1);
    assert.strictEqual("eventId" in event, false);
  });

  it("does not change query result when telemetry persistence fails", async () => {
    const client = {
      query: mock.fn(() => Promise.resolve("query result")),
      emit: mock.fn(() => Promise.reject(new Error("daemon rejected event"))),
    };
    const wrapped = wrapPg(client, "sid", "pid", { daemonClient: client as any });

    assert.strictEqual(await wrapped.query("SELECT 1"), "query result");
  });

  it("wrapMysql2 returns wrapped pool with execute method", () => {
    const pool = { execute: mock.fn() };
    const wrapped = wrapMysql2(pool, "sid", "pid", { daemonClient: mockClient as any });
    assert.ok(wrapped);
    assert.strictEqual(typeof wrapped.execute, "function");
  });

  it("wrapMysql2 wrapped execute calls original", async () => {
    let called = false;
    const pool = { execute: mock.fn((_sql: string) => { called = true; return Promise.resolve([[], []]); }) };
    const wrapped = wrapMysql2(pool, "sid", "pid", { daemonClient: mockClient as any });
    await wrapped.execute("SELECT 1");
    assert.ok(called);
  });
});
