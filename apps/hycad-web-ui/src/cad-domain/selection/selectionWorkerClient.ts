export interface SelectionTelemetry {
  mode: "worker" | "main";
  dispatchedJobs: number;
  fallbackJobs: number;
}

export interface SelectionWorkerResult {
  ids: number[];
  source: "worker" | "main";
  generation: number;
  stale: boolean;
}

export interface SelectionFilterTask {
  ids: number[];
  query: string;
  generation: number;
}

export class SelectionWorkerClient {
  private telemetry: SelectionTelemetry = {
    mode: "main",
    dispatchedJobs: 0,
    fallbackJobs: 0,
  };

  private worker: Worker | null = null;
  private latestAcceptedGeneration = 0;

  constructor(private readonly workerFactory: (() => Worker) | null) {
    if (workerFactory) {
      try {
        this.worker = workerFactory();
        this.telemetry.mode = "worker";
      } catch {
        this.worker = null;
      }
    }
  }

  getTelemetry(): SelectionTelemetry {
    return { ...this.telemetry };
  }

  async run(task: SelectionFilterTask): Promise<SelectionWorkerResult> {
    this.latestAcceptedGeneration = Math.max(
      this.latestAcceptedGeneration,
      task.generation,
    );

    if (this.worker) {
      this.telemetry.dispatchedJobs += 1;
      const result = await this.runInWorker(task);
      if (result.generation < this.latestAcceptedGeneration) {
        return {
          ids: [],
          source: result.source,
          generation: result.generation,
          stale: true,
        };
      }
      return result;
    }

    this.telemetry.fallbackJobs += 1;
    const query = task.query.trim();
    const ids = !query
      ? task.ids
      : task.ids.filter((id) => String(id).includes(query));
    return {
      ids,
      source: "main",
      generation: task.generation,
      stale: false,
    };
  }

  private runInWorker(
    task: SelectionFilterTask,
  ): Promise<SelectionWorkerResult> {
    return new Promise((resolve, reject) => {
      if (!this.worker) {
        reject(new Error("worker unavailable"));
        return;
      }

      const onMessage = (event: MessageEvent<SelectionWorkerResult>) => {
        this.worker?.removeEventListener("message", onMessage);
        this.worker?.removeEventListener("error", onError);
        const payload = event.data;
        resolve({
          ids: payload.ids,
          source: payload.source,
          generation: payload.generation ?? task.generation,
          stale: payload.stale ?? false,
        });
      };

      const onError = (event: ErrorEvent) => {
        this.worker?.removeEventListener("message", onMessage);
        this.worker?.removeEventListener("error", onError);
        this.telemetry.fallbackJobs += 1;
        reject(new Error(event.message));
      };

      this.worker.addEventListener("message", onMessage);
      this.worker.addEventListener("error", onError);
      this.worker.postMessage(task);
    });
  }
}
