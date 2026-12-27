import type { QueueRow, QueueAction, QueueActionInput } from "./types";
const LATE_CLINIC_MS = 8 * 60 * 60 * 1000;
/** Left open since an earlier day. A clinic working past midnight keeps its current patients. */
export function isLeftOpen(row: QueueRow, now: Date): boolean {
  if (row.status !== "arrived") return false;
  const since = Date.parse(row.arrivedAt ?? row.startsAt);
  const today = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  return since < today.getTime() && now.getTime() - since > LATE_CLINIC_MS;
}
export function queueGroups(rows: QueueRow[], now = new Date()) {
  const current = rows.filter((r) => !isLeftOpen(r, now));
  return {
    waiting: current.filter((r) => r.status === "arrived" && !r.calledAt),
    room: current.filter((r) => r.status === "arrived" && r.calledAt),
    leftOpen: rows.filter((r) => isLeftOpen(r, now)),
    expected: rows.filter((r) => r.status !== "arrived"),
  };
}
export function elapsedMinutes(
  arrivedAt: string | null,
  now = new Date(),
): number | null {
  if (!arrivedAt) return null;
  return Math.max(
    0,
    Math.floor((now.getTime() - Date.parse(arrivedAt)) / 60000),
  );
}
export function queueAction(
  row: QueueRow,
  action: QueueAction,
  practitionerId: string | null,
  neighbor?: QueueRow,
): QueueActionInput {
  return {
    appointmentId: row.appointmentId,
    expectedStatus: row.status,
    expectedUpdatedAt: row.updatedAt,
    expectedRevision: row.revision,
    action,
    practitionerId,
    neighbor:
      neighbor && neighbor.revision !== null
        ? { appointmentId: neighbor.appointmentId, revision: neighbor.revision }
        : null,
  };
}
