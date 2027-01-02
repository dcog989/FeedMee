import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { marked } from "marked";

// The site root is website/, so README images have to be copied into public/
// to be served in dev and copied by the build.
const SITE_ROOT = dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = join(SITE_ROOT, "..");
const PUBLIC_DIR = join(SITE_ROOT, "public", "assets");
const REPO_URL = "https://github.com/dcog989/FeedMee/blob/main";
const REPO_ASSET = /!\[([^\]]*)\]\((?:assets|static)\/([^)]+)\)/g;
// A line made of nothing but local repository images: the README's screenshot run.
const SCREENSHOT_LINE = /^(?:\s*!\[[^\]]*\]\((?:assets|static)\/[^)]+\))+\s*$/m;
// Slides are at most 44rem (704 px) wide, so 1440 px covers 2x displays.
const SLIDE_WIDTHS = [480, 960, 1440];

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
    mkdirSync(dirname(destination), { recursive: true });
    execFileSync(cli, [source, "-resize", `${width}x`, "-quality", "80", destination]);
    return { name, width };
  });
}

/** README images live outside the site root; copy them and point at the copy. */
function localAssets(markdown) {
  const files = new Set([...markdown.matchAll(REPO_ASSET)].map((match) => match[2]));
  if (files.size > 0) mkdirSync(PUBLIC_DIR, { recursive: true });

  for (const file of files) {
    const source = [join(REPO_ROOT, "assets", file), join(REPO_ROOT, "static", file)].find(existsSync);
    if (!source) continue;
    const destination = join(PUBLIC_DIR, file);
    mkdirSync(dirname(destination), { recursive: true });
    copyFileSync(source, destination);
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

/** The opening heading and tagline take the scaffold's hero typography. */
function hero(html) {
  return html
    .replace(/<h1([^>]*)>/, '<h1$1 class="hero__title text-balance">')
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

/** The README's run of screenshots becomes the scaffold's carousel. */
/** src + srcset for a slide, falling back to the original file. */
function sources(shot) {
  if (!shot.variants?.length) return ` src="assets/${shot.file}"`;
  const largest = shot.variants[shot.variants.length - 1];
  const set = shot.variants.map((variant) => `assets/${variant.name} ${variant.width}w`).join(", ");
  // Matches the slide width in components.css: min(78% of the container, 44rem).
  return ` src="assets/${largest.name}" srcset="${set}" sizes="(min-width: 968px) 44rem, 78vw"`;
}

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
    ? [...run.matchAll(/!\[([^\]]*)\]\((?:assets|static)\/([^)]+)\)/g)].map((match) => ({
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
  if (screenshots.length > 0) mkdirSync(PUBLIC_DIR, { recursive: true });
  for (const shot of screenshots) {
    const source = [join(REPO_ROOT, "assets", shot.file), join(REPO_ROOT, "static", shot.file)].find(existsSync);
    if (!source) continue;
    // The full-size original backs the click-to-expand preview and is the only
    // file shipped when ImageMagick is unavailable.
    const destination = join(PUBLIC_DIR, shot.file);
    mkdirSync(dirname(destination), { recursive: true });
    copyFileSync(source, destination);
    if (!cli) continue;
    shot.variants = resizeVariants(cli, source, shot.file);
    const largest = shot.variants[shot.variants.length - 1];
    const identify = ["-format", "%w %h", join(PUBLIC_DIR, largest.name)];
    const output =
      cli === "magick" ? execFileSync("magick", ["identify", ...identify]) : execFileSync("identify", identify);
    const [width, height] = output.toString().trim().split(" ").map(Number);
    shot.width = width;
    shot.height = height;
  }

  const html = hero(codeBlocks(headingIds(repoLinks(marked.parse(markdown, { gfm: true, async: false })))));
  return html.replace("<!--SCREENSHOTS-->", carousel(screenshots));
}

/** Injects the rendered README into index.html in dev and in the build. */
export function readmePlugin() {
  let rendered = null;
  return {
    name: "feedmee-readme",
    // Write the images before Vite copies public/, otherwise the copies that
    // happen during transformIndexHtml are too late for the build output.
    buildStart() {
      rendered = renderReadme();
    },
    transformIndexHtml(html, ctx) {
      if (!ctx.filename.endsWith("/index.html")) return html;
      rendered ??= renderReadme();
      return html.replace("<!--README-->", rendered);
    },
  };
}
