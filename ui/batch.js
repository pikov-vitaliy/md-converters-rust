"use strict";

// WebView2 loads this file before app.js. Node runs the same logic in tests.
function singularFile(n) {
  return n % 10 === 1 && n % 100 !== 11;
}

function russianFiles(n) {
  const digit = n % 10;
  if (n % 100 >= 11 && n % 100 <= 14) return n + " файлов";
  if (singularFile(n)) return n + " файл";
  return n + (digit >= 2 && digit <= 4 ? " файла" : " файлов");
}

function queueActions(items, options) {
  const { language, folder, metadata, saving } = options;
  const text = (en, ru) => (language === "ru" ? ru : en);
  const markdownFiles = (n) => text(n + (n === 1 ? " .md file" : " .md files"), russianFiles(n) + " .md");

  const ready = items.filter((item) => item.status === "ready");
  const failed = items.filter((item) => item.status === "error").length;
  // A file that failed to write can be saved again. A failed conversion cannot.
  const errors = items.filter((item) => item.status === "error" || item.saveError);
  const done = ready.length + failed === items.length;
  const saved = ready.filter((item) => item.saved).length;
  const pending = ready.filter((item) => !item.saved && !(metadata && item.tooLargeWithMetadata));
  const tooLarge = ready.length - saved - pending.length;
  const needsFolder = !folder && pending.some((item) => !item.source);
  const canSave = done && !saving && pending.length > 0;
  const highlight = canSave && items.length > 1;
  const progress = saved && done
    ? text("Saved ", "Сохранено ") + saved
    : text("Ready ", "Готово ") + ready.length;
  const counter = progress + text(" of ", " из ") + items.length;

  let label = text("Save separately", "Сохранить отдельно");
  let location = "";
  const hints = [];
  if (saving) {
    label = text("Saving…", "Сохраняем…");
  } else if (canSave) {
    if (needsFolder) {
      label = text("Choose folder…", "Выбрать папку…");
      if (saved) {
        hints.push(text("You can save previous results here too.", "В новую папку можно сохранить и предыдущие результаты."));
      } else {
        hints.push(text("Review the file count before saving.", "Затем проверьте число файлов."));
      }
    } else {
      label = text("Save ", "Сохранить ") + markdownFiles(pending.length);
      location = folder || text("Next to the original files", "Рядом с исходными файлами");
    }
  } else if (done && saved && !tooLarge) {
    label = text("Saved ", "Сохранено ") + markdownFiles(saved);
  }

  if (done && !saving && failed) {
    if (!ready.length || (!pending.length && !saved)) {
      hints.push(text("Select an error to see what happened.", "Нажмите на число ошибок, чтобы узнать причину."));
    } else {
      const fileCount = text(
        failed + (failed === 1 ? " file with errors" : " files with errors"),
        russianFiles(failed) + (singularFile(failed) ? " с ошибкой" : " с ошибками"),
      );
      const action = canSave ? text("The app will skip ", "Пропустим ") : text("Skipped ", "Пропущено ");
      hints.push(action + fileCount + ".");
    }
  }
  if (done && !saving && tooLarge) {
    hints.push(text("Over 6 MiB: ", "Больше 6 МиБ: ") + tooLarge +
      text(". Turn off Metadata.", ". Отключите метаданные."));
  }
  if (location && !hints.length) {
    hints.push(text("Existing files stay intact.", "Без перезаписи."));
  }
  return { errors, done, saved, canSave, highlight, needsFolder, counter, label, location, hint: hints.join(" ") };
}

function nextFailed(items, selectedId) {
  if (!items.length) return undefined;
  const current = items.findIndex((f) => f.id === selectedId);
  return items[(current + 1) % items.length];
}

// The combined file has no row of its own. Only the native exporter knows
// whether an edit actually brought the serialized Markdown under the limit.
function nextCombineError(previous, message) {
  switch (message.event) {
    case "combineFailed":
      return { kind: message.kind, message: message.message };
    case "combined":
    case "combineCleared":
    case "clear":
      return null;
    default:
      return previous;
  }
}

if (typeof module !== "undefined") module.exports = { queueActions, nextFailed, nextCombineError };
