"use strict";

const assert = require("node:assert/strict");
const { EventEmitter } = require("node:events");
const { spawnSync } = require("node:child_process");
const path = require("node:path");
const test = require("node:test");
const cli = require.resolve("../bin/md-converters-rust.cjs");
const { launch, argumentsForApp, requirePlatform } = require(cli);
const metadata = require("../package.json");

test("package targets Windows x64 only and leaves md-converters alone", () => {
  assert.deepEqual(metadata.os, ["win32"]);
  assert.deepEqual(metadata.cpu, ["x64"]);
  assert.deepEqual(Object.keys(metadata.bin), ["md-converters-rust"]);
  assert.equal(metadata.private, true);
  assert.equal(metadata.dependencies, undefined);
  assert.equal(metadata.scripts.postinstall, undefined);
  assert.equal(metadata.scripts.install, undefined);
});

test("paths are resolved without shell expansion or loss of Unicode", () => {
  const files = ["lecture notes.docx", "данные & отчёты", "file (2).md", "%USERPROFILE%.csv"];
  const before = [...files];
  assert.deepEqual(
    argumentsForApp(files),
    files.map((file) => path.resolve(file)),
  );
  assert.deepEqual(files, before);
  assert.deepEqual(argumentsForApp([]), []);
});

test("invalid arguments and a literal option separator", () => {
  for (const arg of ["--unknown", "-i", "", "\0", "x\0y"]) {
    assert.throws(() => argumentsForApp([arg]), /Invalid argument[^\n]*\nНеверный аргумент/);
  }
  assert.deepEqual(argumentsForApp(["--", "--version"]), [path.resolve("--version")]);
});

test("help and version never open a GUI", () => {
  for (const flag of ["-v", "--version", "-h", "--help"]) {
    const run = spawnSync(process.execPath, [cli, flag], { encoding: "utf8", timeout: 5000 });
    assert.equal(run.status, 0);
    assert.ok(run.stdout.includes(metadata.version));
    if (flag.includes("h")) {
      assert.match(run.stdout, /Windows/);
      assert.match(run.stdout, /Справка/);
    } else assert.equal(run.stdout.trim(), metadata.version);
  }
});

test("rejects other platforms, CPUs and unsupported Node versions", () => {
  assert.throws(() => requirePlatform("darwin", "x64", "22.0"), /Windows x64[^\n]*\nДля этой версии нужны Windows x64/);
  assert.throws(() => requirePlatform("win32", "ia32", "22.0"), /64-bit[^\n]*\n.*64-разрядный/);
  assert.throws(() => requirePlatform("win32", "x64", "20.0"), /22 or later[^\n]*\n.*22 или новее/);
  requirePlatform("win32", "x64", "22.0.0");
});

const windowsOnly = { skip: process.platform !== "win32" || process.arch !== "x64" };
test("fails before starting when the program is missing or is a directory", windowsOnly, () => {
  assert.throws(() => launch([], __dirname), /Missing/);
  const run = spawnSync(process.execPath, [cli, "--bogus"], { encoding: "utf8" });
  assert.equal(run.status, 1);
  assert.match(run.stderr, /Invalid argument/);
  assert.match(run.stderr, /Неверный аргумент/);
  assert.throws(() => launch([], path.join(__dirname, "missing.exe")), /Missing[^\n]*\nФайл .*не найден/);
});

test("uses a detached, shell-free process and strips internal worker state", windowsOnly, () => {
  const child = new EventEmitter();
  let detached = false;
  child.unref = () => {
    detached = true;
  };
  const source = "Идеи & articles.txt";
  const original = process.env.MD_CONVERTERS_INTERNAL_DOCUMENT_PATH;
  const language = process.env.MD_CONVERTERS_LANGUAGE;
  try {
    process.env.MD_CONVERTERS_INTERNAL_DOCUMENT_PATH = source;
    process.env.MD_CONVERTERS_LANGUAGE = "ru";
    launch([source], process.execPath, (program, args, options) => {
      assert.equal(program, process.execPath);
      assert.deepEqual(args, [path.resolve(source)]);
      assert.equal(options.detached, true);
      assert.equal(options.shell, false);
      assert.equal(options.stdio, "ignore");
      assert.equal(options.env.MD_CONVERTERS_INTERNAL_DOCUMENT_PATH, undefined);
      assert.equal(options.env.MD_CONVERTERS_LANGUAGE, undefined);
      return child;
    });
    assert.equal(detached, false);
    child.emit("spawn");
    assert.equal(detached, true);
  } finally {
    if (original === undefined) delete process.env.MD_CONVERTERS_INTERNAL_DOCUMENT_PATH;
    else process.env.MD_CONVERTERS_INTERNAL_DOCUMENT_PATH = original;
    if (language === undefined) delete process.env.MD_CONVERTERS_LANGUAGE;
    else process.env.MD_CONVERTERS_LANGUAGE = language;
  }
});
