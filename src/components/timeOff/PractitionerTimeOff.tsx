import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useAuth } from "@/features/auth/AuthProvider";
import { timeOffService, type TimeOff } from "@/features/timeOff";
import { timeOffErrorKey } from "@/features/timeOff/domain/errors";
import { LatestRequest } from "@/features/appointments/domain/latestRequest";
import { useModal } from "@/hooks/useModal";
import { Modal } from "@/components/ui/modal";
import Button from "@/components/ui/button/Button";
import TimeOffEditorModal from "./TimeOffEditorModal";

export default function PractitionerTimeOff({
  practitionerId,
}: {
  practitionerId: string;
}) {
  const { t, i18n } = useTranslation();
  const { user } = useAuth();
  const canManage = user?.role === "admin";
  const [rows, setRows] = useState<TimeOff[]>([]),
    [selected, setSelected] = useState<TimeOff | undefined>();
  const [loading, setLoading] = useState(true),
    [busy, setBusy] = useState(false),
    [error, setError] = useState<string | null>(null);
  const editor = useModal(),
    deletion = useModal();
  const requests = useRef(new LatestRequest());
  const load = useCallback(
    () =>
      requests.current.run(
        () => timeOffService.list({ practitionerId }),
        (rows) => {
          setRows(rows);
          setError(null);
        },
        () => setError(t("clinic.timeOff.errors.unavailable")),
        () => setLoading(false),
      ),
    [practitionerId, t],
  );
  useEffect(() => {
    void load();
    const guard = requests.current;
    return () => guard.cancel();
  }, [load]);
  const remove = async () => {
    if (!selected || busy) return;
    setBusy(true);
    setError(null);
    try {
      await timeOffService.delete(selected);
      deletion.closeModal();
      await load();
    } catch (error) {
      deletion.closeModal();
      await load();
      setError(t(timeOffErrorKey(error)));
    } finally {
      setBusy(false);
    }
  };
  const format = (date: string) =>
    new Intl.DateTimeFormat(i18n.language === "ar" ? "ar-EG" : "en-GB", {
      dateStyle: "medium",
    }).format(new Date(`${date}T12:00:00`));
  return (
    <section className="mx-auto mt-6 max-w-4xl rounded-2xl border border-gray-200 bg-white p-5 sm:p-6 dark:border-gray-800 dark:bg-white/3">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h2 className="text-theme-lg font-semibold text-gray-800 dark:text-white/90">
          {t("clinic.timeOff.title")}
        </h2>
        {canManage && (
          <Button
            size="sm"
            onClick={() => {
              setSelected(undefined);
              editor.openModal();
            }}
          >
            {t("clinic.timeOff.add")}
          </Button>
        )}
      </div>
      {error && (
        <p
          role="alert"
          className="mt-4 text-theme-sm text-error-600 dark:text-error-400"
        >
          {error}
        </p>
      )}
      {loading ? (
        <p className="mt-4 text-theme-sm text-gray-500 dark:text-gray-400">
          {t("clinic.actions.loading")}
        </p>
      ) : (
        <ul className="mt-4 space-y-3">
          {rows.map((row) => (
            <li
              key={row.id}
              className="rounded-xl border border-gray-200 p-4 text-theme-sm text-gray-700 dark:border-gray-700 dark:text-gray-200"
            >
              <p className="font-medium">
                {format(row.firstDate)} — {format(row.lastDate)}
              </p>
              {row.reason && (
                <p className="mt-2 whitespace-pre-wrap">{row.reason}</p>
              )}
              {canManage && (
                <div className="mt-3 flex gap-3">
                  <Button
                    variant="outline"
                    size="sm"
                    onClick={() => {
                      setSelected(row);
                      editor.openModal();
                    }}
                  >
                    {t("clinic.actions.edit")}
                  </Button>
                  <Button
                    variant="outline"
                    size="sm"
                    onClick={() => {
                      setSelected(row);
                      deletion.openModal();
                    }}
                  >
                    {t("clinic.timeOff.delete")}
                  </Button>
                </div>
              )}
            </li>
          ))}
          {!rows.length && (
            <li className="text-theme-sm text-gray-500 dark:text-gray-400">
              {t("clinic.timeOff.empty")}
            </li>
          )}
        </ul>
      )}
      {canManage && (
        <>
          <TimeOffEditorModal
            isOpen={editor.isOpen}
            practitionerId={practitionerId}
            record={selected}
            onClose={editor.closeModal}
            onSaved={() => {
              editor.closeModal();
              void load();
            }}
          />
          <Modal
            isOpen={deletion.isOpen}
            onClose={() => {
              if (!busy) deletion.closeModal();
            }}
            closeLabel={t("common.close")}
            className="max-w-lg"
          >
            <div className="p-6">
              <h3 className="font-semibold text-gray-800 dark:text-white/90">
                {t("clinic.timeOff.deleteConfirmation")}
              </h3>
              <p className="mt-2 text-theme-sm text-gray-600 dark:text-gray-300">
                {t("clinic.timeOff.noAutomaticChanges")}
              </p>
              <div className="mt-6 flex justify-end gap-3">
                <Button
                  variant="outline"
                  disabled={busy}
                  onClick={deletion.closeModal}
                >
                  {t("clinic.actions.cancel")}
                </Button>
                <Button disabled={busy} onClick={() => void remove()}>
                  {t("clinic.timeOff.delete")}
                </Button>
              </div>
            </div>
          </Modal>
        </>
      )}
    </section>
  );
}
