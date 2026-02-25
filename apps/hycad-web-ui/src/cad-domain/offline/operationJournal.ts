export type JournalOperationKind = "draw" | "modify" | "delete" | "meta";

export interface JournalOperationInput {
  opId: string;
  kind: JournalOperationKind;
  entityIds: string[];
  payload: Record<string, unknown>;
  createdAtMs: number;
}

export interface JournalEntry extends JournalOperationInput {
  localSeq: number;
  estimatedBytes: number;
}

export interface JournalQueueOptions {
  maxEntries?: number;
  maxBytes?: number;
}

export interface JournalQueueStats {
  pendingEntries: number;
  pendingBytes: number;
  firstSeq: number | null;
  lastSeq: number | null;
  oldestAgeMs: number | null;
}

export type JournalAppendStatus =
  | "accepted"
  | "duplicate_op_id"
  | "entry_too_large"
  | "queue_budget_exceeded";

export interface JournalAppendResult {
  status: JournalAppendStatus;
  entry: JournalEntry | null;
}

export interface CreateSyncBatchInput {
  docId: string;
  clientId: string;
  baseServerRevision: number;
  maxEntries: number;
  maxBytes: number;
  nowMs: number;
}

export interface OfflineSyncBatch {
  batchId: string;
  docId: string;
  clientId: string;
  baseServerRevision: number;
  createdAtMs: number;
  fromSeq: number;
  toSeq: number;
  estimatedBytes: number;
  operations: JournalEntry[];
}

const DEFAULT_MAX_ENTRIES = 20_000;
const DEFAULT_MAX_BYTES = 16 * 1024 * 1024;

function estimateJournalEntryBytes(operation: JournalOperationInput): number {
  const text = JSON.stringify({
    opId: operation.opId,
    kind: operation.kind,
    entityIds: operation.entityIds,
    payload: operation.payload,
    createdAtMs: operation.createdAtMs,
  });
  return new TextEncoder().encode(text).byteLength;
}

function normalizeEntityIds(entityIds: string[]): string[] {
  const deduplicated = new Set(entityIds);
  return [...deduplicated].sort();
}

export class OperationJournalQueue {
  private readonly maxEntries: number;
  private readonly maxBytes: number;
  private entries: JournalEntry[] = [];
  private operationIds = new Set<string>();
  private pendingBytes = 0;
  private nextSeq = 1;

  constructor(options: JournalQueueOptions = {}) {
    this.maxEntries = options.maxEntries ?? DEFAULT_MAX_ENTRIES;
    this.maxBytes = options.maxBytes ?? DEFAULT_MAX_BYTES;
  }

  append(operation: JournalOperationInput): JournalAppendResult {
    if (this.operationIds.has(operation.opId)) {
      return {
        status: "duplicate_op_id",
        entry: null,
      };
    }

    const normalized: JournalOperationInput = {
      ...operation,
      entityIds: normalizeEntityIds(operation.entityIds),
    };

    const estimatedBytes = estimateJournalEntryBytes(normalized);
    if (estimatedBytes > this.maxBytes) {
      return {
        status: "entry_too_large",
        entry: null,
      };
    }

    if (
      this.entries.length + 1 > this.maxEntries ||
      this.pendingBytes + estimatedBytes > this.maxBytes
    ) {
      return {
        status: "queue_budget_exceeded",
        entry: null,
      };
    }

    const entry: JournalEntry = {
      ...normalized,
      localSeq: this.nextSeq,
      estimatedBytes,
    };
    this.nextSeq += 1;
    this.entries.push(entry);
    this.operationIds.add(entry.opId);
    this.pendingBytes += entry.estimatedBytes;

    return {
      status: "accepted",
      entry,
    };
  }

  snapshot(): JournalEntry[] {
    return this.entries.map((entry) => ({ ...entry }));
  }

  createSyncBatch(input: CreateSyncBatchInput): OfflineSyncBatch | null {
    if (this.entries.length === 0) {
      return null;
    }

    const selected: JournalEntry[] = [];
    let estimatedBytes = 0;

    for (const entry of this.entries) {
      if (selected.length >= input.maxEntries) {
        break;
      }

      if (estimatedBytes + entry.estimatedBytes > input.maxBytes) {
        if (selected.length === 0) {
          selected.push(entry);
          estimatedBytes += entry.estimatedBytes;
        }
        break;
      }

      selected.push(entry);
      estimatedBytes += entry.estimatedBytes;
    }

    if (selected.length === 0) {
      return null;
    }

    const fromSeq = selected[0].localSeq;
    const toSeq = selected[selected.length - 1].localSeq;
    return {
      batchId: `${input.docId}:${fromSeq}-${toSeq}:${input.nowMs}`,
      docId: input.docId,
      clientId: input.clientId,
      baseServerRevision: input.baseServerRevision,
      createdAtMs: input.nowMs,
      fromSeq,
      toSeq,
      estimatedBytes,
      operations: selected.map((entry) => ({ ...entry })),
    };
  }

  acknowledgeBatch(batch: OfflineSyncBatch): number {
    return this.acknowledgeThroughSeq(batch.toSeq);
  }

  acknowledgeThroughSeq(localSeqInclusive: number): number {
    if (this.entries.length === 0) {
      return 0;
    }

    let removed = 0;
    while (this.entries.length > 0) {
      const first = this.entries[0];
      if (first.localSeq > localSeqInclusive) {
        break;
      }

      this.entries.shift();
      this.operationIds.delete(first.opId);
      this.pendingBytes -= first.estimatedBytes;
      removed += 1;
    }
    return removed;
  }

  getStats(nowMs: number): JournalQueueStats {
    const first = this.entries[0];
    const last = this.entries.at(-1);

    return {
      pendingEntries: this.entries.length,
      pendingBytes: this.pendingBytes,
      firstSeq: first?.localSeq ?? null,
      lastSeq: last?.localSeq ?? null,
      oldestAgeMs: first ? Math.max(0, nowMs - first.createdAtMs) : null,
    };
  }
}
