const fs = require("node:fs");
const path = require("node:path");
const v8ToIstanbul = require("v8-to-istanbul");
const { createCoverageMap } = require("istanbul-lib-coverage");
const { createContext } = require("istanbul-lib-report");
const reports = require("istanbul-reports");

// Trunk serves the IndexedDB module under a generated snippets directory.
// Merge V8's separate script instances from before and after each reload.
module.exports = async function writeCoverage(entries) {
  const file = path.resolve("web/src/history.js");
  const source = fs.readFileSync(file, "utf8");
  const coverageMap = createCoverageMap({});
  for (const entry of entries) {
    if (!entry.url.endsWith("/src/history.js")) continue;
    if (entry.source !== source)
      throw new Error("History source differs from the built module");
    const converter = v8ToIstanbul(file, 0, { source });
    await converter.load();
    converter.applyCoverage(entry.functions);
    coverageMap.merge(converter.toIstanbul());
    converter.destroy();
  }
  if (!coverageMap.files().length)
    throw new Error("Missing browser coverage for history.js");
  const context = createContext({ dir: "coverage", coverageMap });
  reports.create("lcovonly").execute(context);
  reports.create("text-summary").execute(context);
};
