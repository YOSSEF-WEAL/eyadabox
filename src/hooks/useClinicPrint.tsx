import { useCallback, useEffect, useRef, useState } from "react";
import { createPortal, flushSync } from "react-dom";
import { openPrintDialog } from "@/features/printing/services/printDialog";
import PrintDocument from "@/components/printing/PrintDocument";
import type { PrintJob } from "@/features/printing/domain/types";

export function useClinicPrint() {
  const [document, setDocument] = useState<{
    job: PrintJob;
    printedAt: string;
  } | null>(null);
  const live = useRef(false);
  const frame = useRef(0);
  const finish = useRef<(() => void) | undefined>(undefined);
  useEffect(() => {
    live.current = true;
    return () => {
      live.current = false;
      cancelAnimationFrame(frame.current);
      finish.current?.();
    };
  }, []);
  const print = useCallback((job: PrintJob): Promise<void> => {
    if (!live.current || finish.current) return Promise.resolve();
    return new Promise((resolve, reject) => {
      let done = false;
      const cleanup = () => {
        if (done) return;
        done = true;
        if (live.current) flushSync(() => setDocument(null));
        finish.current = undefined;
      };
      finish.current = () => {
        cleanup();
        resolve();
      };
      flushSync(() =>
        setDocument({ job, printedAt: new Date().toISOString() }),
      );
      frame.current = requestAnimationFrame(() => {
        frame.current = requestAnimationFrame(() => {
          try {
            openPrintDialog(window, cleanup);
            resolve();
          } catch (error) {
            reject(error);
          } finally {
            cleanup();
          }
        });
      });
    });
  }, []);
  return {
    print,
    portal: document
      ? createPortal(<PrintDocument {...document} />, window.document.body)
      : null,
  };
}
