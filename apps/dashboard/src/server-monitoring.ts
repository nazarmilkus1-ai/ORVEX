export type MetricHealth = "healthy" | "warning" | "critical" | "unknown";

export function classifyTps(value: number | null | undefined): MetricHealth {
  if (value == null || !Number.isFinite(value)) return "unknown";
  if (value >= 18) return "healthy";
  if (value >= 15) return "warning";
  return "critical";
}

export function classifyMspt(value: number | null | undefined): MetricHealth {
  if (value == null || !Number.isFinite(value) || value < 0) return "unknown";
  if (value <= 50) return "healthy";
  if (value <= 75) return "warning";
  return "critical";
}

export function memoryUsagePercent(used: number | null | undefined, maximum: number | null | undefined): number | null {
  if (used == null || maximum == null || !Number.isFinite(used) || !Number.isFinite(maximum) || used < 0 || maximum <= 0) {
    return null;
  }
  return Math.min(100, Math.round((used / maximum) * 100));
}
