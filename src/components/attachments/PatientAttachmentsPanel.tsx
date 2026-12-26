import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useAuth } from "@/features/auth/AuthProvider";
import { attachmentService, type Attachment } from "@/features/attachments";
import { isImage } from "@/features/attachments/domain/validation";
import { attachmentErrorKey } from "@/features/attachments/domain/errors";
import { LatestRequest } from "@/features/appointments/domain/latestRequest";
import { useModal } from "@/hooks/useModal";
import { Modal } from "@/components/ui/modal";
import Button from "@/components/ui/button/Button";
import AttachmentUploadForm from "./AttachmentUploadForm";
interface Props {
  patientId: string;
  appointments: { id: string; startsAt: string }[];
}
export default function PatientAttachmentsPanel(props: Props) {
  const { user } = useAuth();
  return user ? (
    <Attachments
      key={JSON.stringify([props.patientId, user.id, user.role])}
      {...props}
      clinical={user.role !== "receptionist"}
    />
  ) : null;
}
function Attachments({
  patientId,
  appointments,
  clinical,
}: Props & { clinical: boolean }) {
  const { t, i18n } = useTranslation();
  const upload = useModal(),
    preview = useModal(),
    deletion = useModal();
  const [rows, setRows] = useState<Attachment[]>([]),
    [loading, setLoading] = useState(true),
    [busy, setBusy] = useState(false),
    [uploadBusy, setUploadBusy] = useState(false),
    [error, setError] = useState<string | null>(null),
    [notice, setNotice] = useState<string | null>(null),
    [selected, setSelected] = useState<Attachment | null>(null),
    [url, setUrl] = useState<string | null>(null);
  const requests = useRef(new LatestRequest()),
    imageRequests = useRef(new LatestRequest());
  const reload = useCallback(() => {
    setLoading(true);
    return requests.current.run(
      () => attachmentService.list(patientId),
      (items) => {
        setRows(items);
        setError(null);
      },
      () => setError(t("clinic.attachments.loadError")),
      () => setLoading(false),
    );
  }, [patientId, t]);
  useEffect(() => {
    const timer = window.setTimeout(() => {
      void reload();
    }, 0);
    const guard = requests.current;
    return () => {
      window.clearTimeout(timer);
      guard.cancel();
    };
  }, [reload]);
  useEffect(() => {
    const guard = imageRequests.current;
    return () => guard.cancel();
  }, []);
  const closePreview = () => {
    imageRequests.current.cancel();
    setUrl(null);
    preview.closeModal();
  };
  const openImage = (row: Attachment) => {
    if (!clinical) return;
    setSelected(row);
    setUrl(null);
    setError(null);
    preview.openModal();
    void imageRequests.current.run(
      () => attachmentService.image(row.id),
      setUrl,
      () => {
        setError(t("clinic.attachments.errors.failed"));
        preview.closeModal();
      },
      () => {},
    );
  };
  const saveCopy = async (row: Attachment) => {
    if (!clinical) return;
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const saved = await attachmentService.saveCopy(row.id);
      setNotice(
        t(
          saved
            ? "clinic.attachments.copySaved"
            : "clinic.attachments.copyCancelled",
        ),
      );
    } catch (error) {
      setError(t(attachmentErrorKey(error)));
    } finally {
      setBusy(false);
    }
  };
  const remove = async () => {
    if (!clinical || !selected) return;
    setBusy(true);
    setError(null);
    try {
      await attachmentService.delete(selected.id, selected.revision);
      deletion.closeModal();
      setSelected(null);
      await reload();
    } catch (error) {
      setError(t(attachmentErrorKey(error)));
    } finally {
      setBusy(false);
    }
  };
  const date = new Intl.DateTimeFormat(
      i18n.language === "ar" ? "ar-EG" : "en-GB",
      { dateStyle: "medium", timeZone: "UTC" },
    ),
    dateTime = new Intl.DateTimeFormat(
      i18n.language === "ar" ? "ar-EG" : "en-GB",
      { dateStyle: "medium", timeStyle: "short" },
    );
  return (
    <section className="my-7 space-y-4 rounded-xl border border-gray-200 p-4 dark:border-gray-800">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h2 className="text-theme-lg font-semibold text-gray-800 dark:text-white/90">
          {t("clinic.attachments.title")}
        </h2>
        <div className="flex gap-2">
          <Button
            variant="outline"
            size="sm"
            disabled={busy || uploadBusy}
            onClick={() => void reload()}
          >
            {t("clinic.attachments.refresh")}
          </Button>
          <Button
            size="sm"
            disabled={busy || uploadBusy}
            onClick={() => {
              setError(null);
              upload.openModal();
            }}
          >
            {t("clinic.attachments.upload")}
          </Button>
        </div>
      </div>
      <p className="text-theme-sm text-gray-500 dark:text-gray-400">
        {t(
          clinical
            ? "clinic.attachments.description"
            : "clinic.attachments.receptionDescription",
        )}
      </p>
      {error && (
        <p
          role="alert"
          className="text-theme-sm text-error-600 dark:text-error-400"
        >
          {error}
        </p>
      )}
      {notice && (
        <p
          role="status"
          className="text-theme-sm text-gray-600 dark:text-gray-300"
        >
          {notice}
        </p>
      )}
      {loading ? (
        <p
          role="status"
          className="text-theme-sm text-gray-500 dark:text-gray-400"
        >
          {t("clinic.actions.loading")}
        </p>
      ) : rows.length === 0 ? (
        <p className="text-theme-sm text-gray-500 dark:text-gray-400">
          {t("clinic.attachments.empty")}
        </p>
      ) : (
        <ul className="space-y-3">
          {rows.map((row) => (
            <li
              key={row.id}
              className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-gray-200 p-3 dark:border-gray-700"
            >
              <div className="min-w-0">
                <p className="font-medium break-words text-gray-800 dark:text-white/90">
                  {row.title ?? t("clinic.attachments.untitled")}
                </p>
                <p className="text-theme-sm text-gray-600 dark:text-gray-300">
                  {t(`clinic.attachments.categories.${row.category}`)} ·{" "}
                  {date.format(new Date(`${row.fileDate}T12:00:00Z`))}
                </p>
                {row.appointmentId && (
                  <p className="text-theme-xs text-gray-500 dark:text-gray-400">
                    {t("clinic.attachments.linkedVisit", {
                      date: appointments.some((a) => a.id === row.appointmentId)
                        ? dateTime.format(
                            new Date(
                              appointments.find(
                                (a) => a.id === row.appointmentId,
                              )!.startsAt,
                            ),
                          )
                        : t("clinic.attachments.visitUnavailable"),
                    })}
                  </p>
                )}
              </div>
              {clinical && (
                <div className="flex flex-wrap gap-2">
                  {isImage(row) && (
                    <Button
                      variant="outline"
                      size="sm"
                      disabled={busy}
                      onClick={() => openImage(row)}
                    >
                      {t("clinic.attachments.preview")}
                    </Button>
                  )}
                  <Button
                    variant="outline"
                    size="sm"
                    disabled={busy}
                    onClick={() => void saveCopy(row)}
                  >
                    {t("clinic.attachments.saveCopy")}
                  </Button>
                  <Button
                    variant="outline"
                    size="sm"
                    disabled={busy}
                    onClick={() => {
                      setSelected(row);
                      setError(null);
                      deletion.openModal();
                    }}
                  >
                    {t("clinic.actions.delete")}
                  </Button>
                </div>
              )}
            </li>
          ))}
        </ul>
      )}
      <Modal
        isOpen={upload.isOpen}
        onClose={() => {
          if (!uploadBusy) upload.closeModal();
        }}
        closeLabel={t("clinic.actions.cancel")}
        className="max-w-xl"
      >
        <AttachmentUploadForm
          key={String(upload.isOpen)}
          patientId={patientId}
          appointments={appointments}
          onUploaded={() => {
            upload.closeModal();
            void reload();
          }}
          onClose={upload.closeModal}
          onBusyChange={setUploadBusy}
        />
      </Modal>
      {clinical && (
        <>
          <Modal
            isOpen={preview.isOpen}
            onClose={closePreview}
            closeLabel={t("clinic.actions.cancel")}
            className="max-w-4xl"
          >
            <div className="space-y-4 p-6 sm:p-8">
              <h3 className="text-title-sm font-semibold text-gray-800 dark:text-white/90">
                {selected?.title ?? t("clinic.attachments.preview")}
              </h3>
              {url ? (
                <img
                  src={url}
                  decoding="async"
                  onError={() => {
                    setError(t("clinic.attachments.errors.damaged"));
                    closePreview();
                  }}
                  alt={t("clinic.attachments.imageAlt", {
                    title: selected?.title ?? t("clinic.attachments.untitled"),
                  })}
                  className="max-h-160 w-full rounded-lg object-contain"
                />
              ) : (
                <p className="text-theme-sm text-gray-500 dark:text-gray-400">
                  {t("clinic.actions.loading")}
                </p>
              )}
            </div>
          </Modal>
          <Modal
            isOpen={deletion.isOpen}
            onClose={() => {
              if (!busy) deletion.closeModal();
            }}
            closeLabel={t("clinic.actions.cancel")}
            className="max-w-lg"
          >
            <div className="space-y-4 p-6 sm:p-8">
              <h3 className="text-title-sm font-semibold text-gray-800 dark:text-white/90">
                {t("clinic.attachments.deleteTitle")}
              </h3>
              <p className="text-theme-sm text-gray-600 dark:text-gray-300">
                {t("clinic.attachments.deleteHint", {
                  title: selected?.title ?? t("clinic.attachments.untitled"),
                })}
              </p>
              {error && (
                <p
                  role="alert"
                  className="text-theme-sm text-error-600 dark:text-error-400"
                >
                  {error}
                </p>
              )}
              <div className="flex justify-end gap-3">
                <Button
                  variant="outline"
                  disabled={busy}
                  onClick={deletion.closeModal}
                >
                  {t("clinic.actions.cancel")}
                </Button>
                <Button disabled={busy} onClick={() => void remove()}>
                  {t(busy ? "clinic.actions.saving" : "clinic.actions.delete")}
                </Button>
              </div>
            </div>
          </Modal>
        </>
      )}
    </section>
  );
}
