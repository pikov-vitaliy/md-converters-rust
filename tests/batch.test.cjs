"use strict";

const test = require("node:test");
const assert = require("node:assert/strict");
const { queueActions, nextFailed, nextCombineError } = require("../ui/batch.js");

const ready = (id) => ({ id, status: "ready", source: id + ".pdf" });
const failure = (id) => ({ id, status: "error", source: id + ".pdf" });
const options = { folder: null, language: "en", metadata: false, saving: false };
const state = (items, changes = {}) => queueActions(items, { ...options, ...changes });
const documents = (n) => Array.from({ length: n }, (_, i) => ready(i + 1));

test("an empty, failed, in-progress or busy queue never advertises an available batch", () => {
  for (const items of [[], [failure(1)], [ready(1), { status: "queued" }], [ready(1), { status: "working" }]]) {
    const view = state(items);
    assert.equal(view.canSave, false);
    assert.equal(view.highlight, false);
  }
  assert.equal(state(documents(1)).highlight, false);
  const busy = state(documents(3), { saving: true });
  assert.equal(busy.canSave, false);
  assert.equal(busy.label, "Saving…");
  assert.equal(busy.highlight, false);
});

test("Russian agreement and English labels are tied to the pending count", () => {
  for (const [n, word] of [[1,"файл"],[2,"файла"],[4,"файла"],[5,"файлов"],[11,"файлов"],[12,"файлов"],[14,"файлов"],[21,"файл"],[22,"файла"],[34,"файла"],[100,"файлов"]]) {
    const items = documents(n);
    assert.equal(state(items, { language: "ru" }).label, "Сохранить " + n + " " + word + " .md");
    assert.equal(state(items).label, "Save " + n + (n === 1 ? " .md file" : " .md files"));
    assert.equal(state(items).highlight, n > 1);
  }
});

test("34 of 38, saving, retry, and removing failed files do not duplicate results", () => {
  const items = [...documents(34), ...[35,36,37,38].map(failure)];
  const dir = "D:\\Course material\\Итоги";
  const initial = state(items, { folder: dir });
  assert.equal(initial.location, dir);
  assert.equal(initial.label, "Save 34 .md files");
  assert.match(initial.hint, /4/);
  assert.equal(initial.errors.length, 4);
  assert.equal(initial.canSave, true);
  assert.equal(initial.highlight, true);
  for (const item of items.slice(0, 34)) item.saved = "done";
  assert.equal(state(items).highlight, false);
  assert.equal(state(items).canSave, false);
  items[34] = ready(35);
  const after = state(items);
  assert.equal(after.label, "Save 1 .md file");
  assert.equal(after.counter, "Saved 34 of 38");
  assert.equal(after.errors.length, 3);
  assert.equal(after.highlight, true);
  items[34].saved = "done";
  items.length = 35;
  assert.equal(state(items).canSave, false);
  assert.equal(state(items).saved, 35);
  items[0].saved = null;
  assert.equal(state(items).label, "Save 1 .md file");
});

test("note selection and changed destinations recalculate the forecast before writing", () => {
  const items = [{ ...ready(1), saved: "a" }, { id: 2, status: "ready" }];
  assert.equal(state(items).needsFolder, true);
  assert.equal(state(items).label, "Choose folder…");
  assert.match(state(items).hint, /previous/);
  items[0].saved = null;
  const after = state(items, { folder: "C:\\Output" });
  assert.equal(after.needsFolder, false);
  assert.equal(after.label, "Save 2 .md files");
  assert.equal(state([ready(1)]).location, "Next to the original files");
});

test("metadata overflow must not be counted as an exportable file", () => {
  const items = [{ ...ready(1), tooLargeWithMetadata: true }, ready(2)];
  const view = state(items, { metadata: true });
  assert.equal(view.label, "Save 1 .md file");
  assert.match(view.hint, /6 MiB/);
  items[1].saved = "ok";
  assert.equal(state(items, { metadata: true }).canSave, false);
  assert.equal(state(items).label, "Save 1 .md file");
});

test("error navigation starts at the first error and wraps with stable IDs", () => {
  const errors = [3,18,55,61].map(failure);
  assert.equal(nextFailed([], 7), undefined);
  assert.equal(nextFailed(errors, 2).id, 3);
  assert.equal(nextFailed(errors, 18).id, 55);
  assert.equal(nextFailed(errors, 61).id, 3);
  assert.equal(nextFailed([errors[0]], 3).id, 3);
});

test("explain which files will be skipped, including in the Russian preview", () => {
  const files = [...documents(34), ...[35, 36, 37, 38].map(failure)];
  const mixed = state(files);
  assert.equal(mixed.location, "Next to the original files");
  assert.match(mixed.hint, /skip 4 files/i);
  assert.match(state(files, { language: "ru" }).hint, /Пропустим 4 файла с ошибками/);
  files.forEach((f) => { if (f.status === "ready") f.saved = "x"; });
  assert.equal(state(files).counter, "Saved 34 of 38");
  assert.equal(state(files, { language: "ru" }).counter, "Сохранено 34 из 38");
  assert.equal(state(files).label, "Saved 34 .md files");
  assert.match(state(files).hint, /^Skipped 4/);
  assert.doesNotMatch(state(files.slice(-4)).hint, /Skipped/);
});

test("Russian error messages agree with 1, 11, 21 and 22 files", () => {
  for (const [count, phrase] of [
    [1, "1 файл с ошибкой"],
    [11, "11 файлов с ошибками"],
    [21, "21 файл с ошибкой"],
    [22, "22 файла с ошибками"],
  ]) {
    const errors = Array.from({ length: count }, (_, i) => failure(i + 2));
    const view = state([ready(1), ...errors], { language: "ru" });
    assert.equal(view.hint, "Пропустим " + phrase + ".");
  }
});

test("a write failure remains discoverable and eligible for a retry", () => {
  const files = [{ ...ready(1), saved: "x" }, { ...ready(2), saveError: { en: "Full" } }, failure(3)];
  const current = state(files);
  assert.deepEqual(current.errors.map((file) => file.id), [2, 3]);
  assert.match(current.hint, /skip 1 file/i);
  assert.equal(current.label, "Save 1 .md file");
  assert.equal(current.canSave, true);
  files[1].saveError = null;
  files[1].saved = "y";
  assert.equal(state(files).canSave, false);
  assert.deepEqual(state(files).errors.map((file) => file.id), [3]);
});

test("a blocked export never reports a completed action", () => {
  const files = [{ ...ready(1), tooLargeWithMetadata: true }, failure(2)];
  const withMetadata = state(files, { metadata: true });
  assert.equal(withMetadata.canSave, false);
  assert.equal(withMetadata.label, "Save separately");
  assert.match(withMetadata.hint, /Turn off Metadata/);
  assert.doesNotMatch(withMetadata.hint, /skipped/i);

  const withoutMetadata = state(files, { metadata: false });
  assert.equal(withoutMetadata.canSave, true);
  assert.equal(withoutMetadata.label, "Save 1 .md file");
  assert.match(withoutMetadata.hint, /skip 1 file/i);

  files.push(ready(3));
  assert.match(state(files, { metadata: true }).hint, /skip 1 file.*6 MiB/i);
});

test("the combined export warning persists across unrelated actions and individual saves", () => {
  for (const kind of ["limit", "write"]) {
    const message = kind === "limit"
      ? { en: "Over 6 MiB", ru: "Больше 6 МиБ" }
      : { en: "Cannot write", ru: "Ошибка записи" };
    const issue = nextCombineError(null, { event: "combineFailed", kind, message });
    assert.deepEqual(issue, { kind, message });
    for (const action of [
      { event: "settings", language: "ru", dark: true },
      { event: "settings", language: "en", folder: "C:\\Output" },
      { event: "preview", id: 2 },
      { event: "edited", id: 2 },
      { event: "removed", id: 3 },
      { event: "saveFailed", id: 2, message: { en: "Separate file failed" } },
      { event: "saved", id: 1 },
      { event: "batchFinished" },
      { event: "toast", text: "Saved" },
    ]) {
      assert.equal(nextCombineError(issue, action), issue);
    }
    for (const event of ["combined", "combineCleared", "clear"]) {
      assert.equal(nextCombineError(issue, { event }), null);
    }
  }
});

test("a new combined failure replaces the old explanation in both languages", () => {
  const size = nextCombineError(null, { event: "combineFailed", kind: "limit", message: { en: "Limit" } });
  const message = { en: "Choose another folder.", ru: "Выберите другую папку." };
  const write = nextCombineError(size, { event: "combineFailed", kind: "write", message });
  assert.deepEqual(write, { kind: "write", message });
  assert.equal(nextCombineError(write, { event: "settings", language: "ru" }).message.ru, message.ru);
});
