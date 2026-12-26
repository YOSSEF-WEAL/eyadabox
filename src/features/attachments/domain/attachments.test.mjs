import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { validateAttachment, safeImageUrl, isImage } from "./validation.ts";
import { AttachmentService } from "../services/attachmentService.ts";
import { attachmentErrorKey } from "./errors.ts";
const input = {
  patientId: "p",
  appointmentId: null,
  title: null,
  category: "lab",
  fileDate: "2026-07-10",
};
test("attachment metadata validates calendar dates and Unicode titles and drops paths and bytes", () => {
  assert.deepEqual(
    validateAttachment({
      ...input,
      title: "  نتيجة تحليل  ",
      path: "C:/secret.pdf",
      bytes: [1, 2, 3],
      mimeType: "forged",
    }),
    { ...input, title: "نتيجة تحليل" },
  );
  for (const change of [
    { fileDate: "2026-02-30" },
    { category: "executable" },
    { title: "x".repeat(201) },
    { title: "bad\0title" },
    { patientId: "" },
  ])
    assert.throws(
      () => validateAttachment({ ...input, ...change }),
      /ATTACHMENT_INVALID/,
    );
  assert.equal(
    validateAttachment({ ...input, title: "😀".repeat(200) }).title.length,
    400,
  );
});
test("image preview accepts only raster data URLs and refuses PDFs SVGs and remote URLs", async () => {
  for (const mimeType of ["image/jpeg", "image/png", "image/webp"])
    assert.equal(isImage({ mimeType }), true);
  for (const mimeType of ["application/pdf", "image/svg+xml", null])
    assert.equal(isImage({ mimeType }), false);
  assert.equal(safeImageUrl("data:image/png;base64,TQ=="), true);
  for (const url of [
    "data:application/pdf;base64,TQ==",
    "data:image/svg+xml;base64,TQ==",
    "https://example.com/image.png",
    "javascript:alert(1)",
  ]) {
    assert.equal(safeImageUrl(url), false);
    const service = new AttachmentService({ image: async () => url });
    await assert.rejects(() => service.image("id"), /ATTACHMENT_DAMAGED/);
  }
});
test("metadata loading never requests content; picking saving and confirmed deletion are explicit separate calls", async () => {
  const calls = [];
  const service = new AttachmentService({
    list: async (id) => {
      calls.push(["list", id]);
      return [];
    },
    upload: async (value) => {
      calls.push(["upload", value]);
      return null;
    },
    image: async () => {
      throw new Error("unexpected bytes read");
    },
    saveCopy: async (id) => {
      calls.push(["copy", id]);
      return false;
    },
    delete: async (id, rev) => {
      calls.push(["delete", id, rev]);
    },
  });
  await service.list("patient");
  assert.deepEqual(calls, [["list", "patient"]]);
  await service.upload({ ...input, path: "ignored", bytes: "ignored" });
  assert.equal("path" in calls[1][1], false);
  assert.equal("bytes" in calls[1][1], false);
  await service.saveCopy("file");
  await service.delete("file", 3);
  assert.deepEqual(calls.slice(2), [
    ["copy", "file"],
    ["delete", "file", 3],
  ]);
});
test("attachment errors have complete English and Arabic messages", () => {
  const codes = [
    "INVALID",
    "TYPE",
    "EXTENSION",
    "EMPTY",
    "TOO_LARGE",
    "FILE_UNAVAILABLE",
    "FILE_CHANGED",
    "SESSION_CHANGED",
    "APPOINTMENT",
    "DAMAGED",
    "PDF_SAVE_ONLY",
    "CONFIRMATION",
    "STALE",
    "DESTINATION_PROTECTED",
    "UNKNOWN",
  ];
  for (const locale of ["en", "ar"]) {
    const dictionary = JSON.parse(
      readFileSync(
        new URL(`../../../locales/${locale}/common.json`, import.meta.url),
        "utf8",
      ),
    );
    for (const code of codes) {
      const key = attachmentErrorKey(new Error(`ATTACHMENT_${code}`));
      const value = key.split(".").reduce((node, k) => node?.[k], dictionary);
      assert.equal(typeof value, "string", `${locale}: ${code}`);
      assert.ok(value.length > 0);
    }
  }
});
