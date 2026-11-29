// Tests für scripts/lizenzen.mjs (v0.1.9), laufen mit `npm run test:skripte`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { LIZENZDATEI, maskieren, npmPakete, rustGruppen, seiteBauen, zusammenfassen } from "./lizenzen.mjs";

test("maskiert HTML", () => {
  assert.equal(maskieren('<a href="x">&</a>'), "&lt;a href=&quot;x&quot;&gt;&amp;&lt;/a&gt;");
});

test("npm: nur Pakete des Programms, ohne dev", () => {
  const lock = {
    packages: {
      "": { name: "registerwerk" },
      "node_modules/react": { version: "18.3.1", license: "MIT" },
      "node_modules/vite": { version: "6.0.0", license: "MIT", dev: true },
      "node_modules/@tauri-apps/api": { version: "2.1.0", license: "Apache-2.0 OR MIT" },
    },
  };
  assert.deepEqual(
    npmPakete(lock).map((p) => `${p.name} ${p.version}`),
    ["@tauri-apps/api 2.1.0", "react 18.3.1"],
  );
});

test("Rust: Gruppen ohne Pfade, Pakete sortiert und einmalig", () => {
  const about = {
    licenses: [
      {
        id: "MIT",
        name: "MIT License",
        text: "Copyright X",
        source_path: "/Users/geheim/x",
        used_by: [
          { crate: { name: "b", version: "1.0.0" }, path: "/Users/geheim/b" },
          { crate: { name: "a", version: "2.0.0" }, path: "/Users/geheim/a" },
          { crate: { name: "a", version: "2.0.0" }, path: "/Users/geheim/a" },
        ],
      },
    ],
  };
  const g = rustGruppen(about);
  assert.deepEqual(g[0].pakete, ["a 2.0.0", "b 1.0.0"]);
  assert.ok(!JSON.stringify(g).includes("/Users"));
});

test("fasst gleiche Texte zusammen", () => {
  const g = zusammenfassen([
    { lizenz: "MIT", name: "MIT", pakete: ["a"], text: "T\n" },
    { lizenz: "MIT", name: "MIT", pakete: ["b"], text: "T" },
    { lizenz: "MIT", name: "MIT", pakete: ["c"], text: "U" },
  ]);
  assert.deepEqual(g.map((x) => x.pakete), [["a", "b"], ["c"]]);
});

test("Seite enthält Version, Gruppen und maskierten Text", () => {
  const html = seiteBauen("0.1.9", [
    { titel: "Teil", einleitung: "E", gruppen: [{ lizenz: "MIT", name: "MIT License", pakete: ["a 1"], text: "<b>" }] },
  ]);
  assert.match(html, /Registerwerk 0\.1\.9/);
  assert.match(html, /<h2>Teil<\/h2>/);
  assert.match(html, /&lt;b&gt;/);
});

test("erkennt Lizenzdateien", () => {
  for (const n of ["LICENSE", "license.md", "LICENCE.txt", "LICENSE-MIT", "LICENSE-APACHE-2.0", "COPYING"]) {
    assert.ok(LIZENZDATEI.test(n), n);
  }
  for (const n of ["README.md", "licensed.js", "package.json"]) assert.ok(!LIZENZDATEI.test(n), n);
});
