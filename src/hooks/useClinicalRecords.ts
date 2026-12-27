import { useCallback, useEffect, useRef, useState } from "react";
import { useAuth } from "@/features/auth/AuthProvider";
import { clinicalService, type ClinicalPage } from "@/features/clinical";
import { LatestRequest } from "@/features/appointments/domain/latestRequest";
export function useClinicalRecords(patientId: string | undefined) {
  const { user } = useAuth();
  const allowed = user?.role === "admin" || user?.role === "doctor";
  const key = JSON.stringify([patientId, user?.id, user?.role]);
  const [paging, setPaging] = useState({ key, active: 0, earlier: 0 });
  const offset = paging.key === key ? paging.active : 0, earlierOffset = paging.key === key ? paging.earlier : 0;
  const setOffset = (active: number) => setPaging({ key, active, earlier: earlierOffset });
  const setEarlierOffset = (earlier: number) => setPaging({ key, active: offset, earlier });
  const [state, setState] = useState<{ key: string; active: ClinicalPage | null; earlier: ClinicalPage | null; failed: boolean } | null>(null);
  const guard = useRef(new LatestRequest());
  const reload = useCallback(() => {
    if (!allowed || !patientId) return Promise.resolve();
    return guard.current.run(() => Promise.all([clinicalService.list(patientId, "active", offset), clinicalService.list(patientId, "earlier", earlierOffset)]),
      ([active, earlier]) => setState({ key, active, earlier, failed: false }), () => setState((previous) => previous?.key === key ? { ...previous, failed: true } : { key, active: null, earlier: null, failed: true }), () => {});
  }, [key, allowed, patientId, offset, earlierOffset]);
  useEffect(() => { void reload(); const onFocus = () => { void reload(); }; window.addEventListener("focus", onFocus); const requests = guard.current; return () => { requests.cancel(); window.removeEventListener("focus", onFocus); }; }, [reload]);
  return { allowed, sessionKey: key, active: allowed && state?.key === key ? state.active : null, earlier: allowed && state?.key === key ? state.earlier : null,
    failed: allowed && state?.key === key && state.failed, reload, offset, earlierOffset, setOffset, setEarlierOffset };
}
