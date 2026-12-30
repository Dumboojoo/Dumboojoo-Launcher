// Prepares a release. Used by .github/workflows/release.yml, but also works by hand:
//   node scripts/release.mjs check v1.2.3
//   node scripts/release.mjs pack <folder with the builds> <empty folder for the result>
import { createHash, createPublicKey, verify } from "node:crypto";
import { copyFileSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";

const REPOSITORY = "https://github.com/Dumboojoo/Dumboojoo-Launcher";

/** What every release must contain. `update` is the name of the system in latest.json. */
const FILES = [
  {
    build: "windows",
    ending: "-setup.exe",
    name: "windows-x64-setup.exe",
    update: "windows-x86_64",
  },
  { build: "macos-apple-silicon", ending: ".dmg", name: "macos-apple-silicon.dmg" },
  {
    build: "macos-apple-silicon",
    ending: ".app.tar.gz",
    name: "macos-apple-silicon.app.tar.gz",
    update: "darwin-aarch64",
  },
  { build: "macos-intel", ending: ".dmg", name: "macos-intel.dmg" },
  {
    build: "macos-intel",
    ending: ".app.tar.gz",
    name: "macos-intel.app.tar.gz",
    update: "darwin-x86_64",
  },
  { build: "linux", ending: ".AppImage", name: "linux-x64.AppImage", update: "linux-x86_64" },
  { build: "linux", ending: ".deb", name: "linux-x64.deb" },
];

const read = (file) => readFileSync(new URL(`../${file}`, import.meta.url), "utf8");
const config = JSON.parse(read("src-tauri/tauri.conf.json"));

function fail(message) {
  console.error(message);
  process.exit(1);
}

/** The part of CHANGELOG.md about this version. */
function notes(version) {
  const parts = read("CHANGELOG.md").split(/^## /m);
  const part = parts.find((one) => one.split(/\s/, 1)[0] === version);
  if (!part) fail(`CHANGELOG.md says nothing about ${version}`);
  const text = part.slice(part.indexOf("\n")).trim();
  for (const language of ["### English", "### Deutsch"]) {
    if (!text.includes(language)) fail(`CHANGELOG.md has no "${language}" for ${version}`);
  }
  return text;
}

function currentVersion() {
  const { version } = JSON.parse(read("package.json"));
  const cargo = /^version = "(.+)"$/m.exec(read("src-tauri/Cargo.toml"))?.[1];
  if (cargo !== version) fail(`package.json has ${version}, but Cargo.toml has ${cargo}`);
  if (/^\d/.test(config.version) && config.version !== version) {
    fail(`package.json has ${version}, but tauri.conf.json has ${config.version}`);
  }
  return version;
}

function check(tag) {
  const version = currentVersion();
  if (tag !== `v${version}`) fail(`The tag is ${tag}, but the version is ${version}`);
  if (!config.plugins.updater.pubkey) fail("tauri.conf.json has no public key for updates");
  notes(version);
  console.log(`${tag} is ready to be built`);
}

/** The second line of a minisign file, which is stored in base64 once more. */
function minisign(text) {
  return Buffer.from(Buffer.from(text, "base64").toString("utf8").split("\n")[1], "base64");
}

/**
 * Installed apps only accept files signed with the key they know. With a wrong key
 * nobody could update, so this has to show up before the release and not after it.
 */
function checkSignature(file, signature) {
  const key = minisign(config.plugins.updater.pubkey);
  const signed = minisign(signature);
  if (!key.subarray(2, 10).equals(signed.subarray(2, 10))) {
    fail(`${basename(file)} was signed with another key than the one in tauri.conf.json`);
  }
  const publicKey = createPublicKey({
    key: Buffer.concat([Buffer.from("302a300506032b6570032100", "hex"), key.subarray(10, 42)]),
    format: "der",
    type: "spki",
  });
  const hash = createHash("blake2b512").update(readFileSync(file)).digest();
  if (!verify(null, hash, publicKey, signed.subarray(10, 74))) {
    fail(`The signature of ${basename(file)} is wrong`);
  }
}

function pack(from, to) {
  const version = currentVersion();
  const all = readdirSync(from, { recursive: true }).map((file) =>
    String(file).replaceAll("\\", "/"),
  );
  mkdirSync(to, { recursive: true });
  const platforms = {};
  for (const { build, ending, name, update } of FILES) {
    const found = all.filter((file) => file.startsWith(`${build}/`) && file.endsWith(ending));
    if (found.length !== 1) fail(`Expected one ${ending} from ${build}, found ${found.length}`);
    const source = join(from, found[0]);
    // Without spaces, because GitHub would replace them and the links would be wrong.
    const target = `Dumboojoo-Launcher_${version}_${name}`;
    copyFileSync(source, join(to, target));
    if (!update) continue;
    const signature = readFileSync(`${source}.sig`, "utf8").trim();
    checkSignature(source, signature);
    platforms[update] = { signature, url: `${REPOSITORY}/releases/download/v${version}/${target}` };
  }
  const text = notes(version);
  const latest = { version, notes: text, pub_date: new Date().toISOString(), platforms };
  writeFileSync(join(to, "latest.json"), `${JSON.stringify(latest, null, 2)}\n`);
  writeFileSync(join(to, "notes.md"), `${text}\n`);
  console.log(readdirSync(to).join("\n"));
}

const [command, ...rest] = process.argv.slice(2);
if (command === "check" && rest.length === 1) check(rest[0]);
else if (command === "pack" && rest.length === 2) pack(rest[0], rest[1]);
else fail("Use: release.mjs check <tag> | pack <from> <to>");
