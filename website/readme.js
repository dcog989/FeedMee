import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readFileSync } from "node:fs";
import { dirname, join, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { marked } from "marked";

// The site root is website/, so README images have to be copied into public/
// to be served in dev and copied by the build.
const SITE_ROOT = dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = join(SITE_ROOT, "..");
const PUBLIC_DIR = join(SITE_ROOT, "public", "assets");
const REPO_URL = "https://github.com/dcog989/FeedMee/blob/main";
const README_PATH = join(REPO_ROOT, "README.md");
const ASSET_DIRS = ["assets", "static"].map((dir) => join(REPO_ROOT, dir));
const REPO_ASSET = /!\[([^\]]*)\]\((?:assets|static)\/([^)]+)\)/g;
// A line made of nothing but local repository images: the README's screenshot run.
const IMAGE_REF = String.raw`!\[[^\]]*\]\((?:assets|static)\/[^)]+\)`;
const SCREENSHOT_LINE = new RegExp(`^(?:\\s*${IMAGE_REF})+\\s*$`, "m");
// Slides are at most 44rem (704 px) wide, so 1440 px covers 2x displays.
// Larger steps are closer together so the next size up stays near the slot width.
const SLIDE_WIDTHS = [400, 480, 600, 720, 840, 960, 1040, 1120, 1200, 1320, 1440];
// Mirrors --carousel-slide-size (min(78%, 44rem)), --gutter
// (clamp(1rem, 4vw, 2rem)) and .container's width in tokens.css/utilities.css.
const SLIDE_MAX_REM = 44;
const SLIDE_RATIO = 78;
const GUTTER_MIN_REM = 1;
const GUTTER_MAX_REM = 2;
const GUTTER_VW = 4;
const ROOT_FONT_SIZE = 16;
const SLIDE_BREAKPOINT_PX =
  Math.ceil(((SLIDE_MAX_REM / (SLIDE_RATIO / 100) + GUTTER_MAX_REM * 2) * ROOT_FONT_SIZE) / 8) * 8;
const GUTTER_MIN_BREAKPOINT_PX = (GUTTER_MIN_REM / (GUTTER_VW / 100)) * ROOT_FONT_SIZE;
const GUTTER_MAX_BREAKPOINT_PX = (GUTTER_MAX_REM / (GUTTER_VW / 100)) * ROOT_FONT_SIZE;
const SLIDE_SIZES = [
  `(min-width: ${SLIDE_BREAKPOINT_PX}px) ${SLIDE_MAX_REM}rem`,
  `(min-width: ${GUTTER_MAX_BREAKPOINT_PX}px) calc(${SLIDE_RATIO}vw - ${(GUTTER_MAX_REM * 2 * SLIDE_RATIO) / 100}rem)`,
  `(min-width: ${GUTTER_MIN_BREAKPOINT_PX}px) ${(SLIDE_RATIO * (100 - GUTTER_VW * 2)) / 100}vw`,
  `calc(${SLIDE_RATIO}vw - ${(GUTTER_MIN_REM * 2 * SLIDE_RATIO) / 100}rem)`,
].join(", ");

/** ImageMagick is a build tool, not a package dependency; without it the
 *  original file is served and only the responsive variants are skipped. */
function imageCli() {
  for (const cli of ["magick", "convert"]) {
    try {
      execFileSync(cli, ["-version"], { stdio: "ignore" });
      return cli;
    } catch {}
  }
  return null;
}

/** Writes resized copies so phones do not download an oversized screenshot. */
function resizeVariants(cli, source, file) {
  const stem = file.replace(/\.[^.]+$/, "");
  return SLIDE_WIDTHS.map((width) => {
    const name = `${stem}-${width}w.webp`;
    const destination = join(PUBLIC_DIR, name);
    execFileSync(cli, [source, "-resize", `${width}x`, "-quality", "80", destination]);
    return { name, width };
  });
}

/** Finds a repository image under assets/ or static/. */
function resolveAsset(file) {
  return ASSET_DIRS.map((dir) => join(dir, file)).find(existsSync);
}

/** Copies a repository asset into public/assets/ and returns its path. */
function copyAsset(source, file) {
  const destination = join(PUBLIC_DIR, file);
  mkdirSync(dirname(destination), { recursive: true });
  copyFileSync(source, destination);
  return destination;
}

/** Reads intrinsic dimensions from common web image headers. */
function imageDimensions(path) {
  const data = readFileSync(path);
  if (data.length >= 24 && data.toString("ascii", 1, 4) === "PNG" && data.toString("ascii", 12, 16) === "IHDR") {
    return { width: data.readUInt32BE(16), height: data.readUInt32BE(20) };
  }
  if (data.length >= 10 && data.toString("ascii", 0, 4) === "GIF8") {
    return { width: data.readUInt16LE(6), height: data.readUInt16LE(8) };
  }
  if (data.length >= 12 && data.toString("ascii", 0, 4) === "RIFF" && data.toString("ascii", 8, 12) === "WEBP") {
    const chunk = data.toString("ascii", 12, 16);
    if (chunk === "VP8 " && data.length >= 30) {
      return { width: data.readUInt16LE(26) & 0x3fff, height: data.readUInt16LE(28) & 0x3fff };
    }
    if (chunk === "VP8L" && data.length >= 25) {
      const bits = data.readUInt32LE(21);
      return { width: (bits & 0x3fff) + 1, height: ((bits >> 14) & 0x3fff) + 1 };
    }
    if (chunk === "VP8X" && data.length >= 30) {
      return { width: data.readUIntLE(24, 3) + 1, height: data.readUIntLE(27, 3) + 1 };
    }
  }
  if (data.length >= 4 && data[0] === 0xff && data[1] === 0xd8) {
    let offset = 2;
    while (offset + 1 < data.length) {
      if (data[offset] !== 0xff) {
        offset += 1;
        continue;
      }
      const marker = data[offset + 1];
      offset += 2;
      if (marker === 0xd8 || marker === 0x01 || (marker >= 0xd0 && marker <= 0xd7)) continue;
      if (marker === 0xd9 || offset + 2 > data.length) break;
      const length = data.readUInt16BE(offset);
      const isSof = marker >= 0xc0 && marker <= 0xcf && marker !== 0xc4 && marker !== 0xc8 && marker !== 0xcc;
      if (isSof && offset + 7 <= data.length) {
        return { width: data.readUInt16BE(offset + 5), height: data.readUInt16BE(offset + 3) };
      }
      if (length < 2) break;
      offset += length;
    }
  }
  return null;
}

/** Fallback for formats the header reader does not handle. */
function cliImageDimensions(cli, path) {
  const args = ["-format", "%w %h", path];
  const output = cli === "magick" ? execFileSync("magick", ["identify", ...args]) : execFileSync("identify", args);
  const [width, height] = output.toString().trim().split(" ").map(Number);
  return Number.isFinite(width) && Number.isFinite(height) ? { width, height } : null;
}

/** README images live outside the site root; copy them and point at the copy. */
function localAssets(markdown) {
  const files = new Set([...markdown.matchAll(REPO_ASSET)].map((match) => match[2]));
  if (files.size > 0) mkdirSync(PUBLIC_DIR, { recursive: true });

  for (const file of files) {
    const source = resolveAsset(file);
    if (!source) continue;
    copyAsset(source, file);
  }

  return markdown.replace(REPO_ASSET, (_match, alt, file) => `![${alt}](assets/${file})`);
}

/** Escapes text for use in HTML attributes. */
function escapeHtml(text) {
  return text.replace(/[&<>"]/g, (char) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[char]);
}

/** Text of a rendered fragment with its inline markup dropped. */
function plainText(fragment) {
  let text = "";
  let inTag = false;
  for (const char of fragment) {
    if (char === "<") inTag = true;
    else if (char === ">") inTag = false;
    else if (!inTag) text += char;
  }
  return text;
}

/** marked emits headings without ids; the README's in-page links need them. */
function headingIds(html) {
  const seen = new Map();
  return html.replace(/<h([1-6])>([\s\S]*?)<\/h\1>/g, (_match, level, inner) => {
    const base =
      plainText(inner)
        .trim()
        .toLowerCase()
        .replace(/[^\p{L}\p{N}\s-]/gu, "")
        .replace(/\s+/g, "-") || "section";
    const count = seen.get(base) ?? 0;
    seen.set(base, count + 1);
    return `<h${level} id="${count === 0 ? base : `${base}-${count}`}">${inner}</h${level}>`;
  });
}

/** Fenced code blocks get a header with the language label and a copy button. */
function codeBlocks(html) {
  return html.replace(
    /<pre><code(?: class="language-([^"]+)")?>([\s\S]*?)<\/code><\/pre>/g,
    (_match, language, code) => {
      const rawLanguage = language || "text";
      const label = rawLanguage.charAt(0).toUpperCase() + rawLanguage.slice(1);
      const labelAttr = escapeHtml(label);
      const languageClass = language ? ` class="language-${escapeHtml(rawLanguage)}"` : "";
      return `<div class="code-block">
      <div class="code-block__tools">
        <span class="code-block__language">${labelAttr}</span>
        <button class="code-block__copy" type="button" data-copy-code title="Copy ${labelAttr} to clipboard" aria-label="Copy ${labelAttr} to clipboard">
          <svg class="code-block__icon code-block__icon--copy" viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">
            <rect width="14" height="14" x="8" y="8" rx="2" ry="2"></rect>
            <path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"></path>
          </svg>
          <svg class="code-block__icon code-block__icon--check" viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">
            <path d="M20 6 9 17l-5-5"></path>
          </svg>
        </button>
      </div>
      <pre><code${languageClass}>${code}</code></pre>
    </div>`;
    },
  );
}

/** Appends a class to an HTML tag's attribute string without duplicating it. */
function addClass(attributes, className) {
  if (/\bclass="([^"]*)"/.test(attributes)) {
    return attributes.replace(/\bclass="([^"]*)"/, (_match, classes) => `class="${classes} ${className}"`);
  }
  return `${attributes} class="${className}"`;
}

/** The opening heading and tagline take the scaffold's hero typography. */
function hero(html) {
  return html
    .replace(/<h1([^>]*)>/, (_match, attributes) => `<h1${addClass(attributes, "hero__title")}>`)
    .replace(/<p>/, '<p class="hero__lead">')
    .replace(
      /(<h1[^>]*>[\s\S]*?<\/h1>)\s*(<p class="hero__lead">[\s\S]*?<\/p>)/,
      '<section class="hero flow">$1$2</section>',
    );
}

/** README links are repo-relative; on the site they point at the repo. */
function repoLinks(html) {
  return html.replace(/href="(?!https?:|#|mailto:|\/)([^"]+)"/g, `href="${REPO_URL}/$1"`);
}

/** src + srcset for a slide, falling back to the original file. */
function sources(shot) {
  if (!shot.variants?.length) return ` src="assets/${shot.file}"`;
  const largest = shot.variants[shot.variants.length - 1];
  const set = shot.variants.map((variant) => `assets/${variant.name} ${variant.width}w`).join(", ");
  return ` src="assets/${largest.name}" srcset="${set}" sizes="${SLIDE_SIZES}"`;
}

/** The README's run of screenshots becomes the scaffold's carousel. */
function carousel(screenshots) {
  if (screenshots.length === 0) return "";

  const slides = screenshots
    .map(
      (
        shot,
        i,
      ) => `<div class="carousel__slide${i === 0 ? " is-active" : ""}" role="group" aria-roledescription="slide" aria-label="${
        i + 1
      } of ${screenshots.length}"${i === 0 ? "" : ' aria-hidden="true"'}>
                <a class="screenshot__link" href="assets/${shot.file}" data-lightbox aria-label="View full-size ${escapeHtml(shot.alt)}">
                  <img${sources(shot)} alt="${escapeHtml(shot.alt)}"${shot.width ? ` width="${shot.width}" height="${shot.height}"` : ""}${
                    i === 0 ? ' fetchpriority="high" decoding="async"' : ' loading="lazy" decoding="async"'
                  }>
                </a>
              </div>`,
    )
    .join("\n              ");

  const single = screenshots.length === 1;
  const controls = single
    ? ""
    : `\n              <div class="carousel__controls">
                <button class="carousel__control carousel__control--prev" type="button" data-carousel-prev aria-label="Previous slide">
                  <svg class="carousel__icon" viewBox="0 0 24 24" width="20" height="20" aria-hidden="true" focusable="false">
                    <path fill="currentColor" d="M15.4 7.4 14 6l-6 6 6 6 1.4-1.4L10.8 12z"></path>
                  </svg>
                </button>
                <button class="carousel__control carousel__control--next" type="button" data-carousel-next aria-label="Next slide">
                  <svg class="carousel__icon" viewBox="0 0 24 24" width="20" height="20" aria-hidden="true" focusable="false">
                    <path fill="currentColor" d="m8.6 16.6 1.4 1.4 6-6-6-6-1.4 1.4L13.2 12z"></path>
                  </svg>
                </button>
                <button class="carousel__control carousel__toggle" type="button" data-carousel-toggle aria-label="Pause slideshow">
                  <svg class="carousel__icon carousel__icon--pause" viewBox="0 0 24 24" width="20" height="20" aria-hidden="true" focusable="false">
                    <path fill="currentColor" d="M7 5h4v14H7zM13 5h4v14h-4z"></path>
                  </svg>
                  <svg class="carousel__icon carousel__icon--play" viewBox="0 0 24 24" width="20" height="20" aria-hidden="true" focusable="false">
                    <path fill="currentColor" d="M8 5v14l11-7z"></path>
                  </svg>
                </button>
              </div>`;

  return `<div class="carousel${single ? " carousel--single" : ""}"${single ? "" : " data-carousel"} role="group" aria-roledescription="carousel" aria-label="FeedMee screenshots">
            <div class="carousel__viewport">
              <div class="carousel__track">
              ${slides}
              </div>${controls}
            </div>
          </div>`;
}

export function renderReadme() {
  const source = readFileSync(join(REPO_ROOT, "README.md"), "utf8");

  // The screenshot run is the only line made of nothing but images.
  const run = source.split("\n").find((line) => SCREENSHOT_LINE.test(line));
  const screenshots = run
    ? [...run.matchAll(REPO_ASSET)].map((match) => ({
        alt: match[1],
        file: match[2],
      }))
    : [];

  // Strip before copying: the brand mark is in the header and the screenshots
  // become the carousel.
  const markdown = localAssets(
    source.replace(/^!\[[^\]]*\]\([^)]*logo[^)]*\)\s*/im, "").replace(SCREENSHOT_LINE, "<!--SCREENSHOTS-->"),
  );

  const cli = screenshots.length > 0 ? imageCli() : null;
  for (const shot of screenshots) {
    const sourceFile = resolveAsset(shot.file);
    if (!sourceFile) continue;
    // The full-size original backs the click-to-expand preview and is the only
    // file shipped when ImageMagick is unavailable.
    const destination = copyAsset(sourceFile, shot.file);
    const dimensions = imageDimensions(destination) ?? (cli ? cliImageDimensions(cli, destination) : null);
    if (dimensions) {
      shot.width = dimensions.width;
      shot.height = dimensions.height;
    }
    if (!cli) continue;
    shot.variants = resizeVariants(cli, sourceFile, shot.file);
  }

  const html = hero(codeBlocks(headingIds(repoLinks(marked.parse(markdown, { gfm: true, async: false })))));
  return html.replace("<!--SCREENSHOTS-->", carousel(screenshots));
}

/** Injects the rendered README into index.html in dev and in the build. */
export function readmePlugin() {
  let rendered = null;
  let isBuild = false;
  const watchedDirs = ASSET_DIRS.filter(existsSync);
  const isWatched = (file) => file === README_PATH || watchedDirs.some((dir) => file.startsWith(`${dir}${sep}`));

  return {
    name: "feedmee-readme",
    configResolved(config) {
      isBuild = config.command === "build";
    },
    // Write the images before Vite copies public/, otherwise the copies that
    // happen during transformIndexHtml are too late for the build output.
    buildStart() {
      if (isBuild) rendered = renderReadme();
    },
    configureServer(server) {
      server.watcher.add([README_PATH, ...watchedDirs]);
      server.watcher.on("all", (event, file) => {
        if ((event === "add" || event === "change" || event === "unlink") && isWatched(file)) {
          server.ws.send({ type: "full-reload" });
        }
      });
    },
    transformIndexHtml(html, ctx) {
      if (!ctx.filename.endsWith("/index.html")) return html;
      if (!isBuild) return html.replace("<!--README-->", renderReadme());
      rendered ??= renderReadme();
      return html.replace("<!--README-->", rendered);
    },
  };
}
