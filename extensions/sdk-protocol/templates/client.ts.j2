// Generated - do not edit
import WebSocket from "ws";
import { EventV2, DAEMON_URL } from "./types.js";

export interface BatchResult {
  accepted: number;
  rejected: Array<{ index: number; reason: string }>;
}

const CALL_TIMEOUT_MS = 10_000;

export class DaemonClient {
  private ws: WebSocket | null = null;
  private pending = new Map<string, { resolve: (v: any) => void; reject: (e: any) => void; timer: ReturnType<typeof setTimeout> }>();
  private id = 0;

  constructor(private url: string = DAEMON_URL) {}

  connect(): Promise<void> {
    return new Promise((resolve, reject) => {
      this.ws = new WebSocket(this.url);
      let settled = false;
      this.ws.on("open", () => { settled = true; resolve(); });
      this.ws.on("message", (data) => this.handleMessage(data));
      this.ws.on("error", (err) => { if (!settled) reject(err); });
      this.ws.on("close", () => {
        const error = new Error("Connection closed");
        if (!settled) reject(error);
        this.failPending(error);
      });
    });
  }

  async call(method: string, params?: any): Promise<any> {
    if (!this.ws) throw new Error("Not connected");
    const id = ++this.id;
    return new Promise((resolve, reject) => {
      const key = String(id);
      const timer = setTimeout(() => {
        if (this.pending.delete(key)) reject(new Error(`daemon request timed out: ${method}`));
      }, CALL_TIMEOUT_MS);
      this.pending.set(key, { resolve, reject, timer });
      try {
        this.ws!.send(JSON.stringify({ jsonrpc: "2.0", id, method, params }));
      } catch (error) {
        clearTimeout(timer);
        this.pending.delete(key);
        reject(error);
      }
    });
  }

  async emit(event: EventV2): Promise<void> {
    await this.call("event.emit", { event });
  }

  async emitBatch(events: EventV2[]): Promise<BatchResult> {
    return this.call("event.emit_batch", { events });
  }

  disconnect() {
    this.ws?.close();
    this.ws = null;
    this.failPending(new Error("Connection closed"));
  }

  private handleMessage(data: WebSocket.Data) {
    let msg: any;
    try { msg = JSON.parse(data.toString()); } catch { return; }
    if (msg.id != null) {
      const p = this.pending.get(String(msg.id));
      if (p) {
        this.pending.delete(String(msg.id));
        clearTimeout(p.timer);
        if (msg.error) {
          const error = new Error(msg.error.message ?? "daemon request failed");
          Object.assign(error, msg.error);
          p.reject(error);
        } else {
          p.resolve(msg.result);
        }
      }
    }
  }

  private failPending(error: Error) {
    for (const { reject, timer } of this.pending.values()) {
      clearTimeout(timer);
      reject(error);
    }
    this.pending.clear();
  }
}
