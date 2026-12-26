import type { PerformanceSnapshot } from "../../../packages/contracts/enums.generated";

export type ByteUsage = { used: number; total: number };

export function formatGib(value: string): string {
  const bytes = Number(value);
  return Number.isFinite(bytes) && bytes >= 0 ? `${(bytes / 1073741824).toFixed(2)} GiB` : "Неизвестно";
}

export function byteUsage(total: string | null, available: string | null): ByteUsage | null {
  if (total === null || available === null ||
    !/^(0|[1-9][0-9]*)$/.test(total) || !/^(0|[1-9][0-9]*)$/.test(available)) return null;
  const totalBytes = Number(total);
  const availableBytes = Number(available);
  return Number.isSafeInteger(totalBytes) && totalBytes > 0 &&
    Number.isSafeInteger(availableBytes) && availableBytes >= 0 && availableBytes <= totalBytes
    ? { used: totalBytes - availableBytes, total: totalBytes }
    : null;
}

export function performanceVram(snapshot: PerformanceSnapshot | null): ByteUsage | null {
  return snapshot?.backend === "vulkan"
    ? byteUsage(snapshot.gpuTotalBytes, snapshot.gpuFreeBytes)
    : null;
}

export function performanceRam(snapshot: PerformanceSnapshot | null): ByteUsage | null {
  return snapshot ? byteUsage(snapshot.ramTotalBytes, snapshot.ramAvailableBytes) : null;
}

export function measuredNumber(value: number | null): number | null {
  return value !== null && Number.isFinite(value) && value >= 0 ? value : null;
}
