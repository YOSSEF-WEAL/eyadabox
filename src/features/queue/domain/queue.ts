import type { QueueRow, QueueAction, QueueActionInput } from "./types";
export function queueGroups(rows: QueueRow[]) {
  return {
    waiting: rows.filter((r) => r.status === "arrived" && !r.calledAt),
    room: rows.filter((r) => r.status === "arrived" && r.calledAt),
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
