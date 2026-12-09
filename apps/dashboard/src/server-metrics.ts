export type HistoryMetric = "tps" | "mspt" | "memory";

export type MetricHistoryPoint = {
  bucket: string;
  avg_tps: number | null;
  avg_mspt: number | null;
  avg_memory_used_bytes: number | null;
  avg_memory_max_bytes: number | null;
  avg_online_players: number | null;
  max_players: number | null;
  sample_count: number;
};

export function metricValue(point: MetricHistoryPoint, metric: HistoryMetric): number | null {
  const value = metric === "tps"
    ? point.avg_tps
    : metric === "mspt"
      ? point.avg_mspt
      : point.avg_memory_used_bytes != null && point.avg_memory_max_bytes != null && point.avg_memory_max_bytes > 0
        ? (point.avg_memory_used_bytes / point.avg_memory_max_bytes) * 100
        : null;
  return value != null && Number.isFinite(value) && value >= 0 ? value : null;
}

export function buildMetricChart(
  points: MetricHistoryPoint[],
  metric: HistoryMetric,
  width = 720,
  height = 180,
): { coordinates: string; min: number; max: number; latest: number | null } {
  const values = points.map((point) => metricValue(point, metric));
  const valid = values.filter((value): value is number => value !== null);
  const maximum = metric === "tps"
    ? 20
    : metric === "memory"
      ? 100
      : Math.max(100, Math.ceil(Math.max(...valid, 0) / 50) * 50);
  const coordinates = values
    .map((value, index) => {
      if (value === null) return null;
      const x = points.length <= 1 ? width / 2 : (index / (points.length - 1)) * width;
      const y = height - (Math.min(value, maximum) / maximum) * height;
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .filter((value): value is string => value !== null)
    .join(" ");
  return { coordinates, min: 0, max: maximum, latest: valid.at(-1) ?? null };
}
