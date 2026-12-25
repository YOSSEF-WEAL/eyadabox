import SecretForm from "@/components/private-notes/SecretForm";
import TextArea from "@/components/form/input/TextArea";
import { useAuth } from "@/features/auth/AuthProvider";
import {
  privateNotesErrorCode,
  privateNotesErrorKey,
  privateNotesService,
  type PrivateNote,
  type PrivateNotesStatus,
} from "@/features/private-notes";
import { LockIcon, PencilIcon, TrashBinIcon } from "@/icons";
import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";

const TOUCH_INTERVAL_MS = 30_000;
const CHECK_INTERVAL_MS = 15_000;

type PrivateNotesPanelProps = { patientId: string; isArchived: boolean };

function Panel({ patientId, isArchived }: PrivateNotesPanelProps) {
  const { t, i18n } = useTranslation();
  const { user } = useAuth();
  const [status, setStatus] = useState<PrivateNotesStatus | null>(null);
  const [notes, setNotes] = useState<PrivateNote[]>([]);
  // The draft survives an idle lock, hidden, so unsaved work is not lost.
  const [draft, setDraft] = useState("");
  const [editingId, setEditingId] = useState<string | null>(null);
  const [deletingId, setDeletingId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [isBusy, setIsBusy] = useState(false);
  const lastTouch = useRef(0);
  const unlocked = status?.unlocked ?? false;

  const hide = useCallback(() => {
    setNotes([]);
    setDeletingId(null);
    setStatus((current) => (current ? { ...current, unlocked: false } : current));
  }, []);

  const fail = useCallback(
    (cause: unknown) => {
      if (privateNotesErrorCode(cause) === "NOTES_LOCKED") hide();
      setError(t(privateNotesErrorKey(cause)));
    },
    [hide, t],
  );

  const refresh = useCallback(
    () =>
      privateNotesService
        .status()
        .then(async (next) => {
          setNotes(next.unlocked ? await privateNotesService.list(patientId) : []);
          setStatus(next);
        })
        .catch(fail),
    [fail, patientId],
  );
  useEffect(() => {
    void refresh();
  }, [refresh]);

  // Rust owns the idle limit. Activity extends it; the check hides notes once it has passed.
  useEffect(() => {
    if (!unlocked) return;
    const onActivity = () => {
      if (Date.now() - lastTouch.current < TOUCH_INTERVAL_MS) return;
      lastTouch.current = Date.now();
      privateNotesService.touch().catch(fail);
    };
    const timer = window.setInterval(() => {
      privateNotesService
        .status()
        .then((next) => {
          if (!next.unlocked) hide();
        })
        .catch(hide);
    }, CHECK_INTERVAL_MS);
    window.addEventListener("keydown", onActivity);
    window.addEventListener("pointermove", onActivity);
    return () => {
      window.clearInterval(timer);
      window.removeEventListener("keydown", onActivity);
      window.removeEventListener("pointermove", onActivity);
    };
  }, [fail, hide, unlocked]);

  const run = async (action: () => Promise<void>) => {
    setIsBusy(true);
    setError(null);
    try {
      await action();
      await refresh();
    } catch (cause) {
      fail(cause);
    } finally {
      setIsBusy(false);
    }
  };
  const open = async (action: Promise<void>) => {
    await action;
    setError(null);
    await refresh();
  };
  const clearDraft = () => {
    setDraft("");
    setEditingId(null);
  };
  const lock = async () => {
    hide();
    setError(null);
    await privateNotesService.lock().catch(fail);
  };

  const formatter = new Intl.DateTimeFormat(
    i18n.language === "ar" ? "ar-EG" : "en-GB",
    { dateStyle: "medium", timeStyle: "short" },
  );
  const textButton =
    "inline-flex items-center gap-2 rounded-lg px-3 py-2 text-theme-sm font-medium disabled:opacity-50";

  return (
    <section className="mt-7 rounded-xl border border-gray-200 p-4 dark:border-gray-800">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h2 className="flex items-center gap-2 text-theme-sm font-semibold text-gray-800 dark:text-white/90">
          <LockIcon className="size-4 text-brand-500" />
          {t("clinic.privateNotes.title")}
        </h2>
        {unlocked && (
          <button type="button" onClick={() => void lock()} className={`${textButton} text-gray-600 hover:bg-gray-100 dark:text-gray-300 dark:hover:bg-white/5`}>
            {t("clinic.privateNotes.lock")}
          </button>
        )}
      </div>
      <p className="mt-1 text-theme-xs text-gray-500 dark:text-gray-400">{t("clinic.privateNotes.description")}</p>
      {error && <p role="alert" className="mt-4 rounded-lg bg-error-50 p-3 text-theme-sm text-error-600 dark:bg-error-500/15 dark:text-error-400">{error}</p>}

      {!status ? (
        !error && <p className="mt-4 text-theme-sm text-gray-500 dark:text-gray-400">{t("clinic.actions.loading")}</p>
      ) : !status.enabled ? (
        <p className="mt-4 text-theme-sm text-gray-600 dark:text-gray-300">
          {t(user?.role === "admin" ? "clinic.privateNotes.enableInSettings" : "clinic.privateNotes.askAdminToEnable")}
        </p>
      ) : !status.hasAccess ? (
        <>
          <p className="mt-4 text-theme-sm text-gray-600 dark:text-gray-300">{t("clinic.privateNotes.codeNeeded")}</p>
          <SecretForm key="code" withCode submitLabel="clinic.privateNotes.activate" onSubmit={(password, code) => open(privateNotesService.redeemCode(password, code))} />
        </>
      ) : !unlocked ? (
        <SecretForm key="unlock" submitLabel="clinic.privateNotes.unlock" onSubmit={(password) => open(privateNotesService.unlock(password))} />
      ) : (
        <>
          {(!isArchived || editingId) && (
            <div className="mt-4">
              <TextArea rows={4} value={draft} onChange={setDraft} placeholder={t("clinic.privateNotes.placeholder")} disabled={isBusy} />
              <div className="mt-3 flex gap-3">
                <button
                  type="button"
                  disabled={isBusy || !draft.trim()}
                  onClick={() => void run(async () => {
                    await privateNotesService.save(patientId, editingId, draft);
                    clearDraft();
                  })}
                  className="rounded-lg bg-brand-500 px-4 py-2.5 text-theme-sm font-medium text-white hover:bg-brand-600 disabled:cursor-not-allowed disabled:opacity-50"
                >
                  {t(isBusy ? "clinic.actions.saving" : editingId ? "clinic.actions.save" : "clinic.privateNotes.add")}
                </button>
                {editingId && (
                  <button type="button" onClick={clearDraft} className={`${textButton} text-gray-700 hover:bg-gray-100 dark:text-gray-300 dark:hover:bg-white/5`}>
                    {t("clinic.actions.cancel")}
                  </button>
                )}
              </div>
            </div>
          )}
          {notes.length === 0 ? (
            <p className="mt-4 text-theme-sm text-gray-500 dark:text-gray-400">{t("clinic.privateNotes.empty")}</p>
          ) : (
            <ul className="mt-4 divide-y divide-gray-100 dark:divide-gray-800">
              {notes.map((note) => (
                <li key={note.id} className="py-4">
                  <p className={`text-theme-sm whitespace-pre-line ${note.body === null ? "text-error-600 dark:text-error-400" : "text-gray-700 dark:text-gray-300"}`}>
                    {note.body ?? t("clinic.privateNotes.damaged")}
                  </p>
                  <div className="mt-2 flex flex-wrap items-center justify-between gap-2">
                    <p className="text-theme-xs text-gray-500 dark:text-gray-400">
                      {note.authorName ?? "—"} · {formatter.format(new Date(note.createdAt))}
                      {note.updatedAt !== note.createdAt && ` · ${t("clinic.privateNotes.edited", { date: formatter.format(new Date(note.updatedAt)) })}`}
                    </p>
                    {note.canEdit && (
                      <div className="flex flex-wrap gap-1">
                        {deletingId === note.id ? (
                          <>
                            <button type="button" disabled={isBusy} onClick={() => void run(async () => {
                              await privateNotesService.remove(patientId, note.id);
                              setDeletingId(null);
                              if (editingId === note.id) clearDraft();
                            })} className={`${textButton} text-error-600 hover:bg-error-50 dark:text-error-400 dark:hover:bg-error-500/15`}>
                              {t("clinic.privateNotes.confirmDelete")}
                            </button>
                            <button type="button" onClick={() => setDeletingId(null)} className={`${textButton} text-gray-700 hover:bg-gray-100 dark:text-gray-300 dark:hover:bg-white/5`}>
                              {t("clinic.actions.cancel")}
                            </button>
                          </>
                        ) : (
                          <>
                            {note.body !== null && (
                              <button type="button" disabled={isBusy || (draft.trim() !== "" && editingId !== note.id)} onClick={() => { setDraft(note.body ?? ""); setEditingId(note.id); }} className={`${textButton} text-brand-500 hover:bg-brand-50 dark:text-brand-400 dark:hover:bg-brand-500/15`}>
                                <PencilIcon className="size-4" />
                                {t("clinic.actions.edit")}
                              </button>
                            )}
                            <button type="button" disabled={isBusy} onClick={() => setDeletingId(note.id)} className={`${textButton} text-error-600 hover:bg-error-50 dark:text-error-400 dark:hover:bg-error-500/15`}>
                              <TrashBinIcon className="size-4" />
                              {t("clinic.privateNotes.delete")}
                            </button>
                          </>
                        )}
                      </div>
                    )}
                  </div>
                </li>
              ))}
            </ul>
          )}
        </>
      )}
    </section>
  );
}

/** Rendered for doctors and administrators only. Rust enforces the same rule. */
export default function PrivateNotesPanel(props: PrivateNotesPanelProps) {
  const { user } = useAuth();
  if (user?.role !== "admin" && user?.role !== "doctor") return null;
  return <Panel key={props.patientId} {...props} />;
}
