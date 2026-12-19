#!/usr/bin/env node
"use strict";

const fs = require("node:fs");
const path = require("node:path");
const { spawn } = require("node:child_process");
const { version } = require("../package.json");

const help = [
  "MD Converters Desktop " + version,
  "md-converters-rust [--] [file or folder ...]",
  "Open the Windows app with optional documents. Use -- before names starting with a dash.",
  "Use --version to print the version. Press F1 in the app for help.",
  "",
  "Запуск приложения Windows. Можно указать файлы или папки.",
  "Перед именами с дефисом укажите --. Параметр --version выводит версию.",
  "Справка в приложении открывается клавишей F1.",
].join("\n");

function argumentsForApp(args, cwd = process.cwd()) {
  const literal = args[0] === "--";
  return (literal ? args.slice(1) : args).map((arg) => {
    if (!arg || arg.includes("\0") || (!literal && arg.startsWith("-"))) {
      throw new Error(
        "Invalid argument. Use md-converters-rust --help for usage.\n" +
        "Неверный аргумент. Справка по запуску доступна по команде md-converters-rust --help.",
      );
    }
    return path.resolve(cwd, arg);
  });
}

function requirePlatform(platform, arch, node) {
  if (platform !== "win32" || arch !== "x64") {
    throw new Error(
      "This edition requires Windows x64 and a 64-bit Node.js process.\n" +
      "Для этой версии нужны Windows x64 и 64-разрядный Node.js.",
    );
  }
  if (Number(node.split(".")[0]) < 22) {
    throw new Error(
      "The npm launcher requires Node.js 22 or later. You can also use the portable ZIP.\n" +
      "Для запуска через npm нужен Node.js 22 или новее. Можно также скачать ZIP и открыть EXE.",
    );
  }
}

function launch(
  args,
  executable = path.join(__dirname, "..", "native", "md-converters-rust.exe"),
  start = spawn,
) {
  if (args.length === 1 && ["-h", "--help"].includes(args[0])) {
    console.log(help);
    return;
  }
  if (args.length === 1 && ["-v", "--version"].includes(args[0])) {
    console.log(version);
    return;
  }
  requirePlatform(process.platform, process.arch, process.versions.node);
  const documents = argumentsForApp(args);
  if (!fs.statSync(executable, { throwIfNoEntry: false })?.isFile()) {
    throw new Error(
      "Missing md-converters-rust.exe. Reinstall the package or use the portable ZIP.\n" +
      "Файл md-converters-rust.exe не найден. Переустановите пакет или скачайте ZIP.",
    );
  }

  // Open the GUI directly. A file name is always one argument, never a shell command.
  const env = { ...process.env };
  delete env.MD_CONVERTERS_INTERNAL_DOCUMENT_PATH;
  delete env.MD_CONVERTERS_LANGUAGE;
  const child = start(executable, documents, {
    shell: false,
    stdio: "ignore",
    detached: true,
    env,
  });
  child.once("error", report);
  child.once("spawn", () => child.unref());
}

function report(error) {
  console.error("md-converters-rust: " + error.message);
  process.exitCode = 1;
}

if (require.main === module) {
  try {
    launch(process.argv.slice(2));
  } catch (error) {
    report(error);
  }
}

module.exports = { argumentsForApp, requirePlatform, launch };
