"use strict";

// Only the release staging directory contains the verified executable and notices.
console.error("Run python tools/package.py after tools/release.ps1. Publish the .tgz in dist.");
process.exitCode = 1;
