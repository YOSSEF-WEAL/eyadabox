import { useCallback, useEffect, useRef, useState } from "react";
import { queueService, type QueueRow } from "@/features/queue";
import { LatestRequest } from "@/features/appointments/domain/latestRequest";
export function useLiveQueue(practitionerId: string | null) {
  const [data, setData] = useState<{
    filter: string | null;
    rows: QueueRow[];
  } | null>(null);
  const [failed, setFailed] = useState(false),
    [now, setNow] = useState(() => new Date());
  const requests = useRef(new LatestRequest());
  const reload = useCallback(
    () =>
      requests.current.run(
        () => queueService.today(practitionerId),
        (rows) => {
          setData({ filter: practitionerId, rows });
          setFailed(false);
          setNow(new Date());
        },
        () => setFailed(true),
        () => {},
      ),
    [practitionerId],
  );
  useEffect(() => {
    const guard = requests.current;
    const refresh = () => {
      if (document.visibilityState === "visible") void reload();
    };
    refresh();
    const timer = window.setInterval(refresh, 15000);
    window.addEventListener("focus", refresh);
    document.addEventListener("visibilitychange", refresh);
    return () => {
      window.clearInterval(timer);
      window.removeEventListener("focus", refresh);
      document.removeEventListener("visibilitychange", refresh);
      guard.cancel();
    };
  }, [reload]);
  return {
    rows: data?.filter === practitionerId ? data.rows : [],
    loading: data?.filter !== practitionerId && !failed,
    failed,
    now,
    reload,
    invalidate: () => requests.current.cancel(),
  };
}
