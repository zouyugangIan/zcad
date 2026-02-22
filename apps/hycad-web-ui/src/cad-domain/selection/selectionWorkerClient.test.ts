import { describe, expect, it } from "vitest";

import { SelectionWorkerClient } from "./selectionWorkerClient";

class FakeWorker {
  private listeners: {
    message: Array<
      (
        event: MessageEvent<{
          ids: number[];
          source: "worker";
          generation: number;
          stale: boolean;
        }>,
      ) => void
    >;
  } = {
    message: [],
  };

  addEventListener(
    name: "message" | "error",
    callback: (
      event: MessageEvent<{
        ids: number[];
        source: "worker";
        generation: number;
        stale: boolean;
      }>,
    ) => void,
  ) {
    if (name === "message") {
      this.listeners.message.push(callback);
    }
  }

  removeEventListener(
    name: "message" | "error",
    callback: (
      event: MessageEvent<{
        ids: number[];
        source: "worker";
        generation: number;
        stale: boolean;
      }>,
    ) => void,
  ) {
    if (name === "message") {
      this.listeners.message = this.listeners.message.filter(
        (item) => item !== callback,
      );
    }
  }

  postMessage(payload: { ids: number[]; query: string; generation: number }) {
    const filtered = payload.ids.filter((id) =>
      String(id).includes(payload.query),
    );
    const event = {
      data: {
        ids: filtered,
        source: "worker" as const,
        generation: payload.generation,
        stale: false,
      },
    } as MessageEvent<{
      ids: number[];
      source: "worker";
      generation: number;
      stale: boolean;
    }>;

    for (const callback of this.listeners.message) {
      callback(event);
    }
  }
}

describe("selection worker client", () => {
  it("falls back to main thread when worker is unavailable", async () => {
    const client = new SelectionWorkerClient(null);
    const result = await client.run({
      ids: [1, 12, 23],
      query: "2",
      generation: 1,
    });

    expect(result.source).toBe("main");
    expect(result.ids).toEqual([12, 23]);
    expect(result.generation).toBe(1);
    expect(result.stale).toBe(false);
    expect(client.getTelemetry().fallbackJobs).toBe(1);
  });

  it("uses worker mode when worker factory succeeds", async () => {
    const client = new SelectionWorkerClient(
      () => new FakeWorker() as unknown as Worker,
    );
    const result = await client.run({
      ids: [1, 11, 21],
      query: "1",
      generation: 2,
    });

    expect(result.source).toBe("worker");
    expect(result.ids).toEqual([1, 11, 21]);
    expect(result.generation).toBe(2);
    expect(result.stale).toBe(false);
    expect(client.getTelemetry().mode).toBe("worker");
    expect(client.getTelemetry().dispatchedJobs).toBe(1);
  });

  it("drops stale worker payloads based on generation", async () => {
    const client = new SelectionWorkerClient(
      () => new FakeWorker() as unknown as Worker,
    );

    await client.run({ ids: [1, 2, 3], query: "", generation: 4 });
    const stale = await client.run({
      ids: [9, 8, 7],
      query: "",
      generation: 3,
    });

    expect(stale.stale).toBe(true);
    expect(stale.ids).toEqual([]);
    expect(stale.generation).toBe(3);
  });
});
