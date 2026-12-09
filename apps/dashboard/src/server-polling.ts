export type PollingOptions<T> = {
  fetchSnapshot: () => Promise<T>;
  onSnapshot: (snapshot: T) => void;
  onError: (error: unknown) => void;
  intervalMs: number;
  schedule?: (callback: () => void, intervalMs: number) => unknown;
  cancel?: (handle: unknown) => void;
};

export function startPolling<T>(options: PollingOptions<T>): () => void {
  if (!Number.isFinite(options.intervalMs) || options.intervalMs < 1) {
    throw new RangeError("Polling interval must be a positive finite number.");
  }

  const schedule = options.schedule ?? ((callback, intervalMs) => window.setInterval(callback, intervalMs));
  const cancel = options.cancel ?? ((handle) => window.clearInterval(handle as number));
  let active = true;
  let inFlight = false;

  const refresh = async () => {
    if (!active || inFlight) return;
    inFlight = true;
    try {
      const snapshot = await options.fetchSnapshot();
      if (active) options.onSnapshot(snapshot);
    } catch (error) {
      if (active) options.onError(error);
    } finally {
      inFlight = false;
    }
  };

  void refresh();
  const timer = schedule(() => void refresh(), options.intervalMs);
  return () => {
    if (!active) return;
    active = false;
    cancel(timer);
  };
}
