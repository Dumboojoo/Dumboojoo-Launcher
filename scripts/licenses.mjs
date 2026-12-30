// Collects the licenses of everything that is part of the finished app:
//   node scripts/licenses.mjs         writes THIRD-PARTY-LICENSES.txt
//   node scripts/licenses.mjs check   fails if that file is out of date
import { execFileSync } from "node:child_process";
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const FILE = join(root, "THIRD-PARTY-LICENSES.txt");
const TARGETS = [
  "x86_64-pc-windows-msvc",
  "aarch64-apple-darwin",
  "x86_64-apple-darwin",
  "x86_64-unknown-linux-gnu",
];
/** What ends up in the interface. */
const MODULES = [
  "@fontsource-variable/instrument-sans",
  "@tauri-apps/api",
  "@tauri-apps/plugin-dialog",
  "esm-env",
  "svelte",
];

const MIT = `Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.`;

const WEBVIEW2 = `Copyright (C) Microsoft Corporation. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

   * Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.
   * Redistributions in binary form must reproduce the above
copyright notice, this list of conditions and the following disclaimer
in the documentation and/or other materials provided with the
distribution.
   * The name of Microsoft Corporation, or the names of its contributors
may not be used to endorse or promote products derived from this
software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.`;

const NAMES = /^(licen[cs]e|copying|copyright|notice|unlicense)([-_.].*)?$/i;
const CODE = /\.(rs|c|h|toml|json|js|ts)$/i;
const SKIPPED = /^(tests?|examples|benches|target|node_modules)$/;

/** License files of a package, also of what it has copied from others. */
function licenseFiles(folder, depth = 4) {
  return readdirSync(folder, { withFileTypes: true }).flatMap((entry) => {
    const path = join(folder, entry.name);
    if (entry.isDirectory()) {
      return depth > 0 && !SKIPPED.test(entry.name) ? licenseFiles(path, depth - 1) : [];
    }
    return NAMES.test(entry.name) && !CODE.test(entry.name) ? [path] : [];
  });
}

const read = (file) =>
  readFileSync(file, "utf8")
    .replace(/^\uFEFF/, "")
    .replace(/\r\n?/g, "\n")
    .replace(/[ \t\f]+$/gm, "")
    .replace(/^\n+|\n+$/g, "");

/** The texts that apply. If the user of a package may choose, MIT is the shortest. */
function texts(folder, license) {
  const files = licenseFiles(folder).sort((a, b) =>
    relative(folder, a) < relative(folder, b) ? -1 : 1,
  );
  const own = files.filter((file) => dirname(file) === folder);
  const mit = own.filter((file) => /mit/i.test(relative(folder, file)));
  const free = /\bMIT\b/.test(license) && !/\bAND\b/.test(license) && mit.length > 0;
  return {
    texts: (free ? mit : own).map(read),
    // What the package has copied from others.
    copied: files.filter((file) => !own.includes(file)).map(read),
  };
}

function cargo(target) {
  const wanted = ["metadata", "--format-version", "1", "--locked", "--filter-platform", target];
  const output = execFileSync("cargo", wanted, {
    cwd: join(root, "src-tauri"),
    maxBuffer: 1 << 28,
    stdio: ["ignore", "pipe", "inherit"],
  });
  const { packages, resolve } = JSON.parse(output);
  const nodes = new Map(resolve.nodes.map((node) => [node.id, node]));
  const used = new Set();
  const open = [resolve.root];
  while (open.length > 0) {
    const id = open.pop();
    if (used.has(id)) continue;
    used.add(id);
    // Parts for building and testing are not in the app.
    const deps = nodes.get(id).deps.filter((dep) => dep.dep_kinds.some(({ kind }) => !kind));
    open.push(...deps.map((dep) => dep.pkg));
  }
  used.delete(resolve.root);
  return packages.filter((one) => used.has(one.id));
}

const crates = new Map(TARGETS.flatMap(cargo).map((one) => [one.id, one]));
const parts = [...crates.values()].map((one) => ({
  name: one.name,
  version: one.version,
  license: one.license ?? "see below",
  source: `https://crates.io/crates/${one.name}/${one.version}`,
  repository: one.repository?.replace(/(\.git)?\/?$/, "").replace(/\/tree\/.*$/, ""),
  authors: one.authors.map((author) => author.replace(/\s*<.*>/, "")).filter(Boolean),
  ...texts(dirname(one.manifest_path), one.license ?? ""),
}));
for (const name of MODULES) {
  const folder = join(root, "node_modules", name);
  const about = JSON.parse(read(join(folder, "package.json")));
  const author = typeof about.author === "string" ? about.author : about.author?.name;
  parts.push({
    name,
    version: about.version,
    license: about.license,
    source: `https://www.npmjs.com/package/${name}/v/${about.version}`,
    repository: undefined,
    authors: author ? [author.replace(/\s*[<(].*/, "")] : [],
    copied: [],
    // The files of Tauri for machines are no text for people.
    texts: texts(folder, about.license).texts.filter((text) => !text.startsWith("SPDXVersion")),
  });
}
parts.push({
  name: "Microsoft Edge WebView2 SDK (loader, only on Windows)",
  version: "",
  license: "BSD-3-Clause",
  source: "https://www.nuget.org/packages/Microsoft.Web.WebView2",
  authors: [],
  texts: [WEBVIEW2],
  copied: [],
});

/** The text of a license that names nobody, taken from any package that has it. */
function standard(start, end) {
  const found = parts
    .flatMap((part) => part.texts)
    .find((text) => start.test(text) && text.includes(end));
  if (!found) throw new Error(`No package contains ${start}`);
  return found;
}
const STANDARD = {
  "Apache-2.0": standard(/^\s*Apache License\n\s*Version 2\.0/, "APPENDIX"),
  "MPL-2.0": standard(/^\s*Mozilla Public License,? Version 2\.0/i, "Exhibit B"),
};

// Some packages only name their license. Often a sister package contains the text.
for (const part of parts.filter((one) => one.texts.length === 0)) {
  const sister = parts.find(
    (one) =>
      one.texts.length > 0 &&
      one.repository &&
      one.repository === part.repository &&
      one.license === part.license,
  );
  const holder = part.authors.join(", ") || `the authors of ${part.name}`;
  if (sister) part.texts = sister.texts;
  else if (/\bMIT\b/.test(part.license)) part.texts = [`Copyright (c) ${holder}\n\n${MIT}`];
  else {
    const name = Object.keys(STANDARD).find((one) => part.license.includes(one));
    if (!name) throw new Error(`No license text for ${part.name} (${part.license})`);
    part.texts = [STANDARD[name]];
  }
}

// The same text is only there once, below everything it belongs to.
const compare = (a, b) => (a < b ? -1 : a > b ? 1 : 0);
const groups = new Map();
for (const part of parts) {
  const text = [...new Set([...part.texts, ...part.copied])].join(`\n\n${"-".repeat(40)}\n\n`);
  const title = `${part.name} ${part.version}`.trim();
  const lines = `${title} (${part.license})\n  ${part.source}`;
  groups.set(text, [...(groups.get(text) ?? []), lines]);
}
const sections = [...groups]
  .map(([text, names]) => `${names.sort(compare).join("\n")}\n\n${text}`)
  .sort(compare);
const line = "=".repeat(80);
const result = `Dumboojoo Launcher contains parts made by others. Thank you!

This file names them with their licenses. All of them are used unchanged. Their source
code, also that of the parts under the Mozilla Public License 2.0, is at the addresses
given here. The Rust standard library is used under the MIT License, © the Rust Project
contributors, https://github.com/rust-lang/rust.

Made by scripts/licenses.mjs.

${line}
${sections.join(`\n\n${line}\n`)}
`;

if (process.argv[2] !== "check") {
  writeFileSync(FILE, result);
  console.log(`${parts.length} parts, ${groups.size} texts, ${result.length >> 10} KB`);
} else if (readFileSync(FILE, "utf8").replace(/\r\n/g, "\n") !== result) {
  console.error("THIRD-PARTY-LICENSES.txt is out of date. Run: node scripts/licenses.mjs");
  process.exit(1);
}
