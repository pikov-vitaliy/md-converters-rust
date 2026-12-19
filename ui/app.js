"use strict";
const $ = (id) => document.getElementById(id);
const paths = {
  combine: "M5 3v4a4 4 0 0 0 4 4h3m7-8v4a4 4 0 0 1-4 4h-3v10m-4-4 4 4 4-4",
  moon: "M20 14A9 9 0 0 1 10 3a9 9 0 1 0 10 11Z",
  sun: "M12 2v2m0 16v2M2 12h2m16 0h2M4.93 4.93l1.42 1.42m11.3 11.3 1.42 1.42M4.93 19.07l1.42-1.42m11.3-11.3 1.42-1.42M17 12a5 5 0 1 1-10 0 5 5 0 1 1 10 0",
  help: "M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M9.3 9a2.8 2.8 0 1 1 4.25 2.45C12.2 12.22 12 12.5 12 14m0 3h.01",
  lock: "M6 10h12a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2v-7a2 2 0 0 1 2-2Zm1 0V7a5 5 0 1 1 10 0v3m-5 5v2",
  folder: "M4 5h5l2.5 2.5H20a2 2 0 0 1 2 2V18a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2Zm-1.5 6H21",
  filePlus: "M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8ZM14 2v6h6M9 15h6m-3-3v6",
  document: "M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8ZM14 2v6h6M8 13h8m-8 4h6",
  right: "m9 6 6 6-6 6",
  clipboard:
    "M9 5H6a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2h-3M9 2h6v5H9ZM9 12h6m-6 4h5",
  book: "M12 6C9 4 5 4 2 5v14c3-1 7-1 10 1 3-2 7-2 10-1V5c-3-1-7-1-10 1Zm0 0v14",
  trash: "M3 6h18M9 6V3h6v3m-9 0 1 15h10l1-15m-8 4v7m4-7v7",
  plus: "M12 5v14M5 12h14",
  close: "M6 6l12 12M6 18 18 6",
  undo: "M3 11a9 9 0 1 1 2.3 7M3 4v7h7",
  eye: "M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12Zm13 0a3 3 0 1 1-6 0 3 3 0 1 1 6 0",
  code: "M7 6l-5 6 5 6m10-12 5 6-5 6M14 4l-4 16",
  save: "M12 3v12m-5-5 5 5 5-5M4 15v4a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-4",
  copy: "M10 8h9a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2h-9a2 2 0 0 1-2-2v-9a2 2 0 0 1 2-2ZM15 5V4a1 1 0 0 0-1-1H5a2 2 0 0 0-2 2v9a1 1 0 0 0 1 1h1",
  stack: "m12 3 10 5-10 5L2 8Zm-10 9 10 5 10-5M2 16l10 5 10-5",
  more: "M5 12h.2M12 12h.2M19 12h.2",
  split: "M3 4h18v16H3zM12 4v16M6 9h3m-3 3h3m6-3h3m-3 3h3",
  panel: "M4 4h16a1 1 0 0 1 1 1v14a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1ZM10 4v16M6 8h1m-1 4h1",
  package: "m3 7 9-5 9 5v10l-9 5-9-5ZM3 7l9 5 9-5M12 12v10M7.5 4.5l9 5",
  computer: "M3 4h18v13H3zM8 21h8m-4-4v4",
  info: "M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M12 11v6m0-10v.4",
  keyboard:
    "M2 5h20v14H2zM5 9h.1m3.3 0h.1m3.3 0h.1m3.3 0h.1m3.3 0h.1M5 12h.1m3.3 0h.1m3.3 0h.1m3.3 0h.1m3.3 0h.1M8 15h8",
};
function icon(name) {
  const box = document.createElement("i");
  box.dataset.icon = name;
  box.setAttribute("aria-hidden", "true");
  box.innerHTML =
    '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="' +
    (name === "more" ? 3.4 : 1.75) +
    '" stroke-linecap="round" stroke-linejoin="round"><path d="' +
    paths[name] +
    '"/></svg>';
  return box;
}
function addIcons(root) {
  root.querySelectorAll("i[data-icon]").forEach((node) => node.replaceWith(icon(node.dataset.icon)));
}
addIcons(document);

// Only capture built-in interface labels. Never translate document or editor text.
let language = null;
const t = (en, ru) => (language === "ru" ? ru : en);
const labels = [];
for (const attr of ["", "title", "aria-label", "placeholder"]) {
  const key = attr ? "data-ru-" + attr : "data-ru";
  for (const node of document.querySelectorAll("[" + key + "]")) {
    const original = attr ? node.getAttribute(attr) : node.textContent;
    labels.push(() => {
      const text = t(original, node.getAttribute(key));
      if (attr) node.setAttribute(attr, text);
      else node.textContent = text;
    });
  }
}
function setLanguage(code) {
  if (language === code) return;
  language = code;
  document.documentElement.lang = language;
  document.querySelectorAll("[data-language]").forEach((button) => {
    button.setAttribute("aria-pressed", button.dataset.language === language);
  });
  labels.forEach((refresh) => refresh());
  $("guide").replaceChildren($("help-" + language).content.cloneNode(true));
  addIcons($("guide"));
  $("findLib").addEventListener("input", filterLibraries);
  $("message").hidden = true;
  updateQueue();
  sync();
}

const files = new Map();
let readySent = false;
let outputFolder = null;
let saving = false;
let combineError = null;
let selected = null,
  mode = "view",
  loaded = null,
  toastTimer,
  renderTimer;
let maxPreview,
  maxFiles,
  draft = false,
  submitting = false,
  queueChoice = null;
const bytes = (text) => new TextEncoder().encode(text).length;
const send = (cmd, params = {}) => window.ipc.postMessage(JSON.stringify({ cmd, ...params }));
function toast(text) {
  clearTimeout(toastTimer);
  $("message").textContent = text;
  $("message").hidden = false;
  toastTimer = setTimeout(() => ($("message").hidden = true), 4200);
}
function formatSize(bytes) {
  return bytes < 1024
    ? bytes + t(" B", " Б")
    : bytes < 1048576
      ? Math.ceil(bytes / 1024) + t(" KiB", " КиБ")
      : (bytes / 1048576).toLocaleString(t("en-US", "ru-RU"), { maximumFractionDigits: 1 }) +
        t(" MiB", " МиБ");
}
function formatColor(ext) {
  if (ext === "pdf") return "red";
  if (["docx", "html", "htm", "odt", "md", "markdown", "txt"].includes(ext)) return "blue";
  if (["xlsx", "xlsm", "xlsb", "xls", "ods", "csv", "tsv"].includes(ext)) return "green";
  return "orange";
}
const stage = () => ({
  queued: t("Queued", "В очереди"),
  working: t("Converting…", "Обработка…"),
  error: t("Error", "Ошибка"),
  ready: t("Ready", "Готово"),
});
function status(f) {
  if (f.saveError) return t("Save failed", "Ошибка записи");
  if (f.saved) return t("Saved", "Сохранено");
  return f.edited ? t("Edited", "Изменён") : stage()[f.status];
}
function makeRow(f) {
  const row = document.createElement("div");
  row.className = "file";
  const select = document.createElement("button");
  select.className = "fileEntry";
  select.title = f.source || f.name;
  select.innerHTML =
    '<span class="format" aria-hidden="true"></span><span><span class="filename"></span><small></small></span>';
  select.querySelector(".format").dataset.color = formatColor(f.ext);
  select.querySelector(".filename").textContent = f.name;
  select.onclick = () => {
    if (selected === f.id) return;
    selected = f.id;
    loaded = null;
    showTabs("view");
    sync();
    send("select", { id: f.id });
  };
  const remove = document.createElement("button");
  remove.className = "icon";
  remove.append(icon("close"));
  remove.onclick = () => send("remove", { id: f.id });
  row.append(select, remove);
  $("files").append(row);
  return row;
}
function batchState(all) {
  return queueActions(all, { language, folder: outputFolder, metadata: $("meta").checked, saving });
}

function updateBatch(all) {
  const view = batchState(all);
  const errors = view.errors.length;
  const count = t("Errors: ", "Ошибок: ") + errors;
  $("summary").textContent = view.counter;
  $("nextError").hidden = !errors;
  $("errorCount").textContent = count;
  const jump = view.errors.some((file) => file.id === selected) && errors > 1
    ? t("Show next error", "Показать следующую ошибку")
    : t("Show file with error", "Показать файл с ошибкой");
  $("nextError").title = jump + " (F8)";
  $("nextError").setAttribute("aria-label", count + ". " + jump);
  $("saveAll").disabled = !view.canSave;
  $("saveAll").classList.toggle("recommended", view.highlight);
  $("work").classList.toggle("batchReady", view.highlight);
  $("batchLabel").textContent = view.label;
  $("batchInfo").hidden = !view.location && !view.hint;
  $("batchHint").textContent = view.hint;
  $("batchHint").hidden = !view.hint;
  const location = $("batchFolder");
  $("batchDestination").hidden = !view.location;
  const destination = t("Change output folder", "Изменить папку сохранения") + "\n" + view.location;
  $("batchDestination").title = destination;
  $("batchDestination").setAttribute("aria-label", destination);
  location.title = view.location;
  if (outputFolder && view.location) {
    const name = outputFolder.split(/[\\/]/).filter(Boolean).pop() || outputFolder;
    location.textContent = t("Folder: ", "В папку «") + name + t("", "»");
  } else {
    location.textContent = view.location;
  }
  const info = [view.label, view.location, view.hint];
  if (view.location) {
    info.push(t(
      "Creates one .md per document. Adds a number if the name is taken.",
      "Для каждого документа будет создан свой .md. Если имя занято, к нему добавится номер.",
    ));
  }
  $("saveAll").title = info.filter(Boolean).join("\n");
}

function showNextError() {
  const { errors } = batchState(Array.from(files.values()));
  const next = nextFailed(errors, selected);
  if (!next) return;
  if ($("queue").hidden) {
    queueChoice = true;
    updateQueue();
  }
  next.row.querySelector(".fileEntry").click();
  next.row.scrollIntoView({ block: "nearest" });
  $("notes").scrollTop = 0;
  $("nextError").focus({ preventScroll: true });
}

// The action area grows as the queue finishes. Keep a visible selection in view,
// but leave the scroll position alone if the user browsed to a different row.
let listHeight = 0;
new ResizeObserver(([entry]) => {
  const list = entry.target.getBoundingClientRect();
  const active = files.get(selected)?.row;
  if (active && list.height && list.height < listHeight) {
    const row = active.getBoundingClientRect();
    if (row.top >= list.top - 1 && row.bottom <= list.top + listHeight + 1 && row.bottom > list.bottom) {
      active.scrollIntoView({ block: "nearest" });
    }
  }
  listHeight = list.height;
}).observe($("files"));

function sync() {
  const all = Array.from(files.values());
  const current = files.get(selected);
  document.body.classList.toggle("hasFiles", all.length > 0);
  $("welcome").hidden = all.length > 0;
  $("work").hidden = !all.length;
  $("count").textContent = all.length;
  let ready = 0,
    failed = 0;
  for (const f of all) {
    if (f.status === "ready") ready++;
    if (f.status === "error") failed++;
    f.row.classList.toggle("active", f.id === selected);
    f.row.querySelector(".fileEntry").setAttribute("aria-pressed", f.id === selected);
    f.row.querySelector(".format").textContent = f.ext.slice(0, 5) || t("File", "Файл");
    const remove = f.row.lastElementChild;
    remove.title = t("Remove from queue", "Убрать из списка");
    remove.setAttribute("aria-label", t("Remove ", "Убрать ") + f.name);
    const sub = f.row.querySelector("small");
    sub.className = f.status === "error" || f.saveError ? "error" : f.status === "ready" ? "ok" : "";
    sub.textContent = formatSize(f.size) + " · " + status(f);
  }
  $("bar").style.width = (all.length ? ((ready + failed) * 100) / all.length : 0) + "%";
  updateBatch(all);
  const canCombine = all.length >= 2 && ready === all.length;
  $("combine").disabled = !canCombine;
  const alert = $("combineError");
  const reason = combineError?.message[language] || "";
  // Keep the live region stable while switching documents or editing.
  if (alert.textContent !== reason) {
    if (reason) alert.dataset.kind = combineError.kind;
    else delete alert.dataset.kind;
    alert.textContent = reason;
  }
  $("combine").classList.toggle("hasError", !!reason);
  $("combine").title = $("combineHint").textContent = failed
    ? t("Retry or remove failed files first.", "Повторите обработку или уберите файлы с ошибками.")
    : all.length < 2
      ? t("Add at least two files to combine them.", "Добавьте хотя бы два файла для объединения.")
      : !canCombine
        ? t("Wait for all files to finish.", "Дождитесь обработки всех файлов.")
        : t(
            "Save every document in order, including edits.",
            "Сохранить документы по порядку со всеми правками.",
          );
  if (!current) return;
  const notices = (current.notices || []).map((item) => item[language]);
  const overLimit = $("meta").checked && current.tooLargeWithMetadata;
  $("tools").querySelectorAll("button").forEach((button) => (button.disabled = !!overLimit));
  if (overLimit) {
    notices.unshift(t(
      "Metadata would put this file over 6 MiB. Turn off Metadata to save or copy the full text.",
      "С метаданными файл превысит 6 МиБ. Отключите метаданные, чтобы сохранить или скопировать весь текст.",
    ));
  } else if (current.partial) {
    notices.unshift(
      t(
        "Only the beginning is shown. Editing is disabled. Save or copy to get the full text.",
        "Показано только начало. Сохранение и копирование доступны для всего текста. Правка отключена.",
      ),
    );
  }
  if (current.saveError) notices.unshift(current.saveError[language]);
  $("notes").textContent = notices.join(" ");
  $("notes").hidden = !notices.length;
  $("docName").textContent = current.name;
  $("docName").title = current.source || current.name;
  $("docInfo").title = current.saved || current.source || "";
  $("docInfo").textContent = current.saved
    ? t("Saved · ", "Сохранено · ") + current.saved.split(/[\\/]/).pop()
    : formatSize(current.size) +
      " · " +
      (current.chars !== undefined
        ? current.chars.toLocaleString(t("en-US", "ru-RU")) + t(" chars", " зн.")
        : status(current)) +
      (current.edited ? t(" · Edited", " · Есть правки") : "");
  $("reveal").hidden = !current.saved;
  $("reveal").title = current.saved || t("Open containing folder", "Открыть папку результата");
  const display = current.status === "ready" && loaded === current.id;
  $("views").hidden = $("tools").hidden = !display;
  $("placeholder").hidden = display;
  $("waiting").textContent =
    current.status === "error"
      ? t("Could not convert this file", "Не удалось обработать файл")
      : current.status === "queued"
        ? t("Queued", "В очереди")
        : t("Converting document…", "Обработка документа…");
  $("details").textContent =
    current.message?.[language] || t("You can keep adding files.", "Можно добавлять другие файлы.");
  $("recovery").hidden = current.status !== "error";
  $("failureTip").hidden = current.status !== "error" || all.length < 2;
  $("retry").hidden = !current.source;
  $("errorHelp").textContent = helpFor(current)
    ? t("How to fix it", "Как исправить")
    : t("Formats and limits", "Форматы и ограничения");
  $("placeholder").classList.toggle("failed", current.status === "error");
}
function updateQueue() {
  const visible = queueChoice ?? (mode !== "split" || window.innerWidth >= 1000);
  $("queue").hidden = !visible;
  $("work").classList.toggle("compact", !visible);
  const button = $("toggleQueue");
  button.title = visible
    ? t("Hide file list", "Скрыть список файлов")
    : t("Show file list", "Показать список файлов");
  button.setAttribute("aria-label", button.title);
  button.setAttribute("aria-expanded", visible);
}
window.addEventListener("resize", updateQueue);
function showTabs(next) {
  clearTimeout(renderTimer);
  if (mode !== next) queueChoice = null;
  mode = next;
  updateQueue();
  $("panes").classList.toggle("split", mode === "split");
  $("render").hidden = mode === "code";
  $("editor").hidden = mode === "view";
  for (const name of ["view", "code", "split"]) $(name).setAttribute("aria-pressed", mode === name);
}
function openGuide(page) {
  if (!$("help").open) $("help").showModal();
  for (const button of $("help").querySelectorAll("[data-section]")) {
    const active = button.dataset.section === page;
    if (active) button.setAttribute("aria-current", "page");
    else button.removeAttribute("aria-current");
    $("guide-" + button.dataset.section).hidden = !active;
  }
  $("help").querySelector(".helpPage").scrollTop = 0;
  if (page === "components" && !$("libraries").childElementCount) send("components");
}
function helpFor(file) {
  if (file?.status !== "error") return null;
  if (file.message?.topic === "limits") return $("limitsHelp");
  if (file.message?.topic === "table") return $("tableHelp");
  if (file.message?.topic === "json") return $("jsonHelp");
  return null;
}
function openErrorHelp() {
  const topic = helpFor(files.get(selected));
  openGuide("formats");
  for (const entry of document.querySelectorAll('[name="inputHelp"][open]')) entry.open = false;
  if (!topic) return;
  topic.open = true;
  topic.querySelector("summary").focus({ preventScroll: true });
  topic.scrollIntoView({ block: "start" });
}
function listLibraries({ packages, texts }) {
  const entries = document.createDocumentFragment();
  for (const item of packages) {
    const row = document.createElement("details");
    const title = document.createElement("summary");
    title.textContent = item.name + " · " + item.license;
    row.append(title);
    row.addEventListener("toggle", () => {
      if (!row.open || row.childElementCount > 1) return;
      const source = document.createElement("p");
      source.className = "address";
      source.textContent = item.source;
      row.append(source);
      for (const ref of item.refs) {
        const label = document.createElement("h4"),
          pre = document.createElement("pre");
        label.textContent = ref.file;
        pre.textContent = texts[ref.text];
        row.append(label, pre);
      }
    });
    entries.append(row);
  }
  $("libraries").replaceChildren(entries);
  filterLibraries();
}
function filterLibraries() {
  const query = $("findLib").value.toLowerCase().trim();
  let count = 0;
  for (const row of $("libraries").children) {
    row.hidden = !row.firstElementChild.textContent.toLowerCase().includes(query);
    if (!row.hidden) count++;
  }
  $("libCount").textContent = count
    ? t("Libraries: ", "В списке: ") + count
    : t("No matches. Try another search.", "Совпадений нет. Измените запрос.");
}
function showFormats(formats) {
  const groups = [
    [t("Documents", "Документы"), "pdf docx odt pptx"],
    [t("Spreadsheets", "Таблицы"), "xlsx xlsm xls xlsb ods csv tsv"],
    [t("Web and books", "Сайты и книги"), "html htm xhtml epub"],
    [t("Text and data", "Текст и данные"), "txt md markdown json ipynb xml rss atom"],
    [t("Email", "Почта"), "eml msg"],
    [t("Archives", "Архивы"), "zip tar 7z"],
    [t("Other", "Другие"), formats.join(" ")],
  ];
  const remaining = new Set(formats);
  $("support").replaceChildren();
  for (const [name, extensions] of groups) {
    const list = extensions.split(" ").filter((ext) => remaining.delete(ext));
    if (!list.length) continue;
    const label = document.createElement("dt"),
      value = document.createElement("dd");
    label.textContent = name;
    value.textContent = list.join(" · ").toUpperCase();
    $("support").append(label, value);
  }
}
function updatePaste() {
  const text = $("pasted").value;
  const hasText = !!text.trim();
  if (draft !== hasText) {
    draft = hasText;
    send("draft", { dirty: draft });
  }
  const tooLarge = bytes(text) + (text.endsWith("\n") ? 0 : 1) > maxPreview;
  const full = files.size >= maxFiles;
  $("insert").disabled = submitting || !hasText || tooLarge || full;
  $("pasteStatus").classList.toggle("error", tooLarge || full);
  $("pasteStatus").textContent = tooLarge
    ? t(
        "This note is too long. Nothing has been cut. Save the text as a TXT file and open it.",
        "Текст не обрезан. Он слишком большой для заметки. Сохраните его в TXT и откройте файл.",
      )
    : full
      ? t(
          "The queue is full. Go back, remove some files and reopen the note.",
          "Список заполнен. Нажмите «Назад», освободите место и снова откройте заметку.",
        )
      : hasText
        ? t("Characters: ", "Знаков: ") +
          Array.from(text).length.toLocaleString(t("en-US", "ru-RU")) +
          t(" · Ctrl+Enter to add", " · Ctrl+Enter, чтобы добавить")
        : t("You can use Markdown here.", "Можно сразу использовать разметку Markdown.");
}
function closeDialogs() {
  document.querySelectorAll("dialog[open]").forEach((d) => d.close());
}
function act(action) {
  const id = selected;
  switch (action) {
    case "help":
      openGuide("start");
      break;
    case "errorHelp":
      openErrorHelp();
      break;
    case "about":
    case "formats":
      openGuide(action);
      break;
    case "queue":
      queueChoice = $("queue").hidden;
      updateQueue();
      break;
    case "paste":
      $("paste").showModal();
      updatePaste();
      $("pasted").focus();
      break;
    case "close":
      closeDialogs();
      break;
    case "insert":
      if (!$("insert").disabled) {
        submitting = true;
        $("insert").disabled = true;
        send("text", { body: $("pasted").value });
      }
      break;
    case "theme":
      send("theme", { dark: !document.documentElement.classList.contains("dark") });
      break;
    case "view":
    case "code":
    case "split":
      if (loaded === null || loaded !== id) return;
      showTabs(action);
      if (mode !== "code") send("render", { id });
      if (mode !== "view") $("editor").focus();
      break;
    case "save":
    case "saveAs":
      if (id !== null && loaded === id && !$("save").disabled) send("save", { id, ask: action === "saveAs" });
      break;
    case "copy":
    case "reveal":
    case "retry":
      if (id !== null) send(action, { id });
      break;
    case "example":
      closeDialogs();
      send("example");
      break;
    case "batchDestination":
      send("pickOutput");
      break;
    case "nextError":
      showNextError();
      break;
    case "saveAll": {
      const view = batchState(Array.from(files.values()));
      if (!view.canSave) return;
      if (view.needsFolder) {
        send("pickOutput");
        return;
      }
      saving = true;
      updateBatch(Array.from(files.values()));
      send("saveAll");
      break;
    }
    case "combine":
    case "clear":
    case "pickFiles":
    case "pickFolder":
    case "pickOutput":
    case "resetOutput":
      send(action);
      break;
  }
}
document.addEventListener("click", (event) => {
  const choice = event.target.closest("button[data-language]");
  if (choice) {
    if (language !== choice.dataset.language) send("language", { language: choice.dataset.language });
    return;
  }
  const section = event.target.closest("button[data-section]");
  if (section) {
    openGuide(section.dataset.section);
    return;
  }
  const button = event.target.closest("button[data-action]");
  if (button && !button.disabled) act(button.dataset.action);
});
$("drop").addEventListener("click", (event) => {
  if (!event.target.closest("button")) act("pickFiles");
});
$("pasted").addEventListener("input", updatePaste);
$("editor").addEventListener("input", () => {
  if (loaded !== selected) return;
  const f = files.get(selected);
  if (!f) return;
  f.chars = Array.from($("editor").value).length;
  const id = selected;
  send("edit", { id, body: $("editor").value });
  if (mode === "split") {
    clearTimeout(renderTimer);
    renderTimer = setTimeout(() => send("render", { id }), 130);
  }
});
$("meta").addEventListener("change", () => {
  files.forEach((f) => (f.saveError = null));
  send("metadata", { enabled: $("meta").checked });
});
document.addEventListener("keydown", (event) => {
  if ($("paste").open && event.ctrlKey && event.key === "Enter") {
    event.preventDefault();
    act("insert");
    return;
  }
  if (document.querySelector("dialog[open]")) return;
  if (event.key === "F8" && !event.ctrlKey && !event.altKey && !event.shiftKey && !event.metaKey) {
    event.preventDefault();
    showNextError();
    return;
  }
  if (event.key === "F1") {
    event.preventDefault();
    act("help");
  }
  if (!event.ctrlKey || event.altKey) return;
  if (["Digit1", "Digit2", "Digit3"].includes(event.code) && !event.shiftKey && loaded !== null) {
    event.preventDefault();
    act(["view", "code", "split"][Number(event.code.slice(-1)) - 1]);
  }
  if (event.code === "KeyO") {
    event.preventDefault();
    act("pickFiles");
  }
  if (event.code === "KeyS") {
    event.preventDefault();
    act(event.shiftKey ? "saveAs" : "save");
  }
  if (event.code === "KeyV" && !event.target.closest("textarea,input")) {
    act("paste");
  }
});
window.mdConverters = (message) => {
  const { id } = message;
  const current = files.get(id);
  combineError = nextCombineError(combineError, message);
  switch (message.event) {
    case "settings": {
      setLanguage(message.language === "ru" ? "ru" : "en");
      document.documentElement.classList.toggle("dark", message.dark);
      const label = message.dark
        ? t("Switch to light mode", "Включить светлую тему")
        : t("Switch to dark mode", "Включить тёмную тему");
      $("theme").replaceChildren(icon(message.dark ? "sun" : "moon"));
      $("theme").title = label;
      $("theme").setAttribute("aria-label", label);
      if (outputFolder !== (message.folder || null)) files.forEach((f) => (f.saveError = null));
      outputFolder = message.folder || null;
      $("meta").checked = message.metadata;
      files.forEach((f, key) => (f.saved = message.saved[key] || null));
      $("folder").textContent =
        message.folder || t("Next to the original files", "Рядом с исходными файлами");
      $("folder").title = $("folder").textContent;
      $("reset").hidden = !message.folder;
      maxPreview = message.maxPreview;
      maxFiles = message.maxFiles;
      showFormats(message.formats);
      $("version").textContent = "v" + message.version;
      $("buildVersion").textContent = t("Version ", "Версия ") + message.version + " · Windows x64";
      $("runtime").textContent = message.runtime ? "Microsoft Edge WebView2 " + message.runtime : "";
      if (!readySent) {
        // A minimized window can pause requestAnimationFrame.
        const notify = () => {
          if (readySent) return;
          const area = document.querySelector(
            document.body.classList.contains("hasFiles") ? "#work" : "#drop",
          );
          if (
            (document.hidden || (area.clientWidth > 100 && area.clientHeight > 70)) &&
            $("version").textContent
          ) {
            readySent = true;
            send("painted");
          }
        };
        requestAnimationFrame(() => requestAnimationFrame(notify));
        setTimeout(notify, 700);
      }
      break;
    }
    case "hover":
      $("hover").hidden = !message.value;
      return;
    case "components":
      listLibraries(JSON.parse(message.content));
      return;
    case "toast":
      toast(message.text);
      return;
    case "accepted":
      submitting = false;
      draft = false;
      $("pasted").value = "";
      $("insert").disabled = true;
      $("paste").close();
      return;
    case "rejected":
      submitting = false;
      updatePaste();
      $("pasteStatus").classList.add("error");
      $("pasteStatus").textContent = message.text;
      return;
    case "add": {
      closeDialogs();
      const f = { ...message, status: "queued" };
      f.row = makeRow(f);
      files.set(id, f);
      loaded = null;
      selected = id;
      queueChoice = null;
      showTabs("view");
      sync();
      f.row.scrollIntoView({ block: "nearest" });
      return;
    }
    case "state":
      if (current) {
        current.status = message.status;
        current.tooLargeWithMetadata = !!message.tooLargeWithMetadata;
        current.message = message.message;
        if (message.size !== undefined) current.size = message.size;
      }
      break;
    case "render":
      if (selected === id && loaded === id && mode !== "code") $("render").innerHTML = message.html;
      return;
    case "preview": {
      if (selected !== id || !current) return;
      const changed = loaded !== id;
      current.chars = message.chars;
      loaded = id;
      // Rust emits only passive HTML from a limited set of Markdown elements.
      $("render").innerHTML = message.html;
      $("editor").value = message.body;
      $("editor").readOnly = message.partial;
      if (changed) {
        $("editor").setSelectionRange(0, 0);
        $("render").scrollTop = 0;
        $("editor").scrollTop = 0;
      }
      current.notices = message.notices;
      current.partial = message.partial;
      showTabs(mode);
      break;
    }
    case "edited":
      if (current) {
        current.saved = message.path || null;
        current.edited = message.dirty;
        if (message.tooLargeWithMetadata !== undefined) {
          current.tooLargeWithMetadata = message.tooLargeWithMetadata;
        }
      }
      break;
    case "batchFinished":
      saving = false;
      break;
    case "saveFailed":
      if (current) current.saveError = message.message;
      break;
    case "saved":
      if (current) {
        current.saveError = null;
        current.saved = message.path;
        current.edited = false;
      }
      break;
    case "removed":
      if (current) current.row.remove();
      files.delete(id);
      if (selected !== message.selected) {
        loaded = null;
        showTabs("view");
      }
      selected = message.selected;
      break;
    case "clear":
      files.clear();
      selected = null;
      loaded = null;
      showTabs("view");
      $("files").replaceChildren();
      $("render").replaceChildren();
      $("editor").value = "";
      break;
  }
  sync();
};
setLanguage("en");
send("ready");
