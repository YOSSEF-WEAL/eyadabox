interface PrintHost {
  print(): void;
  addEventListener(type: "afterprint", listener: () => void): void;
  removeEventListener(type: "afterprint", listener: () => void): void;
}

/** A dismissed dialog also returns from window.print(); both paths must clear the payload. */
export function openPrintDialog(host: PrintHost, clear: () => void): void {
  let cleared = false;
  const finish = () => {
    if (cleared) return;
    cleared = true;
    clear();
  };
  host.addEventListener("afterprint", finish);
  try {
    host.print();
  } finally {
    host.removeEventListener("afterprint", finish);
    finish();
  }
}
