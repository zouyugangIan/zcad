import { describe, expect, it } from "vitest";

import { OperationJournalQueue } from "./operationJournal";

describe("operation journal queue", () => {
  function createQueue() {
    return new OperationJournalQueue({
      maxEntries: 4,
      maxBytes: 10_000,
    });
  }

  function appendSample(
    queue: OperationJournalQueue,
    id: string,
    createdAtMs: number,
  ) {
    return queue.append({
      opId: id,
      kind: "modify",
      entityIds: ["b", "a", "a"],
      payload: {
        dx: 1,
        dy: 2,
      },
      createdAtMs,
    });
  }

  it("accepts entries with deterministic sequence and normalized entity ids", () => {
    const queue = createQueue();
    const first = appendSample(queue, "op-1", 100);
    const second = appendSample(queue, "op-2", 200);

    expect(first.status).toBe("accepted");
    expect(second.status).toBe("accepted");
    expect(first.entry?.localSeq).toBe(1);
    expect(second.entry?.localSeq).toBe(2);
    expect(first.entry?.entityIds).toEqual(["a", "b"]);
  });

  it("rejects duplicate op ids", () => {
    const queue = createQueue();
    appendSample(queue, "dup-op", 100);

    const duplicate = appendSample(queue, "dup-op", 101);
    expect(duplicate.status).toBe("duplicate_op_id");
    expect(duplicate.entry).toBeNull();
  });

  it("rejects queue append when entry would exceed budget", () => {
    const queue = new OperationJournalQueue({
      maxEntries: 1,
      maxBytes: 220,
    });

    const first = appendSample(queue, "op-1", 100);
    const second = appendSample(queue, "op-2", 101);

    expect(first.status).toBe("accepted");
    expect(second.status).toBe("queue_budget_exceeded");
  });

  it("creates bounded sync batches and removes acknowledged entries", () => {
    const queue = createQueue();
    appendSample(queue, "op-1", 100);
    appendSample(queue, "op-2", 110);
    appendSample(queue, "op-3", 120);

    const batch = queue.createSyncBatch({
      docId: "doc-1",
      clientId: "client-a",
      baseServerRevision: 42,
      maxEntries: 2,
      maxBytes: 9_999,
      nowMs: 500,
    });

    expect(batch).not.toBeNull();
    expect(batch?.fromSeq).toBe(1);
    expect(batch?.toSeq).toBe(2);
    expect(batch?.operations).toHaveLength(2);

    const removed = queue.acknowledgeBatch(batch!);
    expect(removed).toBe(2);
    expect(queue.snapshot().map((item) => item.localSeq)).toEqual([3]);
  });

  it("returns null when no pending entries exist", () => {
    const queue = createQueue();
    const batch = queue.createSyncBatch({
      docId: "doc-1",
      clientId: "client-a",
      baseServerRevision: 1,
      maxEntries: 10,
      maxBytes: 10_000,
      nowMs: 500,
    });

    expect(batch).toBeNull();
  });

  it("reports queue stats with oldest age", () => {
    const queue = createQueue();
    appendSample(queue, "op-1", 100);
    appendSample(queue, "op-2", 300);

    const stats = queue.getStats(1000);
    expect(stats.pendingEntries).toBe(2);
    expect(stats.firstSeq).toBe(1);
    expect(stats.lastSeq).toBe(2);
    expect(stats.oldestAgeMs).toBe(900);
    expect(stats.pendingBytes).toBeGreaterThan(0);
  });
});
