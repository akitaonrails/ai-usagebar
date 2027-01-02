import fs from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const PLACEHOLDER = "/*__WORKBENCH_DATA__*/null";

export function escapeInlineJson(value) {
  return JSON.stringify(value)
    .replace(/<\/script/gi, "<\\/script")
    .replace(/<!--/g, "<\\!--");
}

export function buildWorkbenchHtml({ css, js, fixture, template }) {
  if (!template.includes(PLACEHOLDER)) {
    throw new Error(`Workbench template is missing placeholder: ${PLACEHOLDER}`);
  }
  const encoded = escapeInlineJson({ css, js, fixture });
  return template.replace(PLACEHOLDER, () => encoded);
}

export function generateWorkbench({
  devDir = __dirname,
  distDir = path.resolve(__dirname, "../dist"),
  outFile = path.resolve(__dirname, "../../../target/popover-workbench.html"),
} = {}) {
  const cssPath = path.join(distDir, "popover.css");
  const jsPath = path.join(distDir, "popover.js");
  if (!fs.existsSync(cssPath) || !fs.existsSync(jsPath)) {
    throw new Error(
      `Missing built popover bundle in ${distDir}. Run "npm run build" in windows/popover first.`,
    );
  }
  const templatePath = path.join(devDir, "workbench.html");
  const fixturePath = path.join(devDir, "fixture.json");

  const css = fs.readFileSync(cssPath, "utf8");
  const js = fs.readFileSync(jsPath, "utf8");
  const template = fs.readFileSync(templatePath, "utf8");
  const fixture = JSON.parse(fs.readFileSync(fixturePath, "utf8"));

  const html = buildWorkbenchHtml({ css, js, fixture, template });
  fs.mkdirSync(path.dirname(outFile), { recursive: true });
  fs.writeFileSync(outFile, html, "utf8");
  return outFile;
}

function parseOutArg(argv) {
  const idx = argv.indexOf("--out");
  if (idx === -1) return undefined;
  const value = argv[idx + 1];
  if (!value) throw new Error("--out requires a file path");
  return path.resolve(value);
}

const isMain = process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  try {
    const outFile = generateWorkbench({ outFile: parseOutArg(process.argv.slice(2)) });
    console.log(`Generated offline popover workbench: ${outFile}`);
    console.log(`Open in browser: ${pathToFileURL(outFile).href}`);
  } catch (err) {
    console.error(err instanceof Error ? err.message : String(err));
    process.exit(1);
  }
}
