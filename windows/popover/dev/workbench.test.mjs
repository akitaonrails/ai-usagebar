import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { parseHostPayload, projectCards } from "../src/model.js";
import { escapeInlineJson, generateWorkbench } from "./build-workbench.mjs";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const fixturePath = path.join(__dirname, "fixture.json");
const templatePath = path.join(__dirname, "workbench.html");

function resolveFixture(rawFixture, nowMs) {
  return {
    ...rawFixture,
    generated_at: new Date(nowMs).toISOString(),
    entries: rawFixture.entries.map((entry) => {
      const out = { ...entry };
      if (typeof out.fetched_at_offset_secs === "number") {
        out.fetched_at = new Date(nowMs + out.fetched_at_offset_secs * 1000).toISOString();
        delete out.fetched_at_offset_secs;
      }
      if (out.reset_credits && Array.isArray(out.reset_credits.credits)) {
        out.reset_credits = {
          ...out.reset_credits,
          credits: out.reset_credits.credits.map((credit) => {
            const c = { ...credit };
            if (typeof c.expires_offset_secs === "number") {
              c.expires_at = new Date(nowMs + c.expires_offset_secs * 1000).toISOString();
              delete c.expires_offset_secs;
            }
            return c;
          }),
        };
      }
      out.sections = (out.sections || []).map((sec) => {
        const s = { ...sec };
        if (typeof s.reset_offset_secs === "number") {
          s.reset_at = new Date(nowMs + s.reset_offset_secs * 1000).toISOString();
          delete s.reset_offset_secs;
        }
        return s;
      });
      return out;
    }),
  };
}

test("fixture parses through model.js and covers key popover states", () => {
  const raw = JSON.parse(fs.readFileSync(fixturePath, "utf8"));
  const serialized = JSON.stringify(raw);
  assert.doesNotMatch(serialized, /@gmail\.|@outlook\.|@hotmail\.|sk-[a-zA-Z0-9]{10,}/);

  const nowMs = Date.UTC(2027, 0, 1, 12, 0, 0);
  const payload = parseHostPayload(resolveFixture(raw, nowMs));
  assert.equal(payload.hostError, "");
  assert.equal(payload.entries.length, 7);

  const cards = projectCards(payload, nowMs, "en");
  assert.equal(cards.length, 7);
  assert.ok(cards.some((card) => card.id === "openai@backup" && card.stale && card.errorTitle));
  assert.ok(cards.some((card) => card.id === "openai@primary" && card.rows.some((r) => r.kind === "resetCredits")));
  assert.ok(cards.some((card) => card.id === "copilot" && card.incident?.severity === "degraded_performance"));
  assert.ok(cards.some((card) => card.id === "deepseek" && card.rows.some((r) => r.kind === "text" && r.label === "Balance")));
});

test("escapeInlineJson prevents breaking out of script tags", () => {
  const escaped = escapeInlineJson({ js: "</script><script>alert(1)</script><!--x" });
  assert.doesNotMatch(escaped, /<\/script/i);
  assert.doesNotMatch(escaped, /<!--/);
});

test("generateWorkbench emits a self-contained HTML file without touching dist", () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "aiub-wb-"));
  try {
    const distDir = path.join(tmp, "dist");
    fs.mkdirSync(distDir, { recursive: true });
    const css = ":root { --panel-pad: 8px; } /* </style><script>bad</script> */";
    const js = 'console.log("</script><script>alert(1)</script>");';
    fs.writeFileSync(path.join(distDir, "popover.css"), css, "utf8");
    fs.writeFileSync(path.join(distDir, "popover.js"), js, "utf8");
    const outFile = path.join(tmp, "out", "popover-workbench.html");

    const written = generateWorkbench({ devDir: __dirname, distDir, outFile });
    assert.equal(written, outFile);
    assert.equal(fs.readFileSync(path.join(distDir, "popover.css"), "utf8"), css);
    assert.equal(fs.readFileSync(path.join(distDir, "popover.js"), "utf8"), js);

    const html = fs.readFileSync(outFile, "utf8");
    assert.doesNotMatch(html, /<script[^>]+src=/i);
    assert.doesNotMatch(html, /<link[^>]+rel=["']stylesheet["']/i);
    assert.doesNotMatch(html, /alert\(1\)<\/script>/i);

    const template = fs.readFileSync(templatePath, "utf8");
    const scriptMatch = template.match(/<script>([\s\S]*?)<\/script>/);
    assert.ok(scriptMatch, "workbench template has inline script");
    new Function(scriptMatch[1]);

    const idsMatch = scriptMatch[1].match(/const CTRL_IDS = \[([\s\S]*?)\];/);
    assert.ok(idsMatch, "workbench template defines CTRL_IDS");
    const ids = [...idsMatch[1].matchAll(/"([^"]+)"/g)].map((m) => m[1]);
    assert.equal(new Set(ids).size, ids.length, "CTRL_IDS must not contain duplicates");
    for (const id of ids) {
      assert.ok(template.includes(`id="${id}"`), `Missing DOM element for control #${id}`);
    }
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});

test("generateWorkbench fails with an actionable error when dist is missing", () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "aiub-wb-missing-"));
  try {
    assert.throws(
      () => generateWorkbench({ devDir: __dirname, distDir: path.join(tmp, "nope"), outFile: path.join(tmp, "out.html") }),
      /npm run build/,
    );
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});
