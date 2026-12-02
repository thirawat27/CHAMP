/** Decimals shown for a unit: whole bytes, one decimal above that. */
const precisionFor = (unit: number) => (unit === 0 ? 0 : 1);

/** Human-readable byte counts: "0 B", "512 B", "1.5 MB". */
export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";

  const units = ["B", "KB", "MB", "GB", "TB"];
  const last = units.length - 1;
  // Clamped at 0: below 1 byte the logarithm is negative (no unit).
  let exponent = Math.max(0, Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), last));
  // The unit is chosen before rounding, so 1048575 B would print as
  // "1024.0 KB"; step up when rounding reaches the next unit.
  if (
    exponent < last &&
    Number((bytes / 1024 ** exponent).toFixed(precisionFor(exponent))) >= 1024
  ) {
    exponent += 1;
  }
  const value = bytes / 1024 ** exponent;

  return `${value.toFixed(precisionFor(exponent))} ${units[exponent]}`;
}

/** Whole megabytes, for download size labels such as "Enable AI (29 MB)". */
export const formatModelSize = (bytes: number): string => `${Math.round(bytes / 1024 / 1024)} MB`;
