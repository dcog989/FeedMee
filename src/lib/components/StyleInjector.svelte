<script lang="ts">
import { settingsStore } from "#lib/store.svelte.js";

$effect(() => {
  const s = settingsStore.settings;
  const root = document.documentElement;

  for (const [prop, value] of [
    ["--font-title", s.article_title_font],
    ["--font-body-override", s.article_body_font],
    ["--font-size-article-title", s.article_title_font_size ? `${s.article_title_font_size}px` : ""],
    ["--font-size-article-body", s.article_body_font_size ? `${s.article_body_font_size}px` : ""],
    ["--color-title", s.article_title_color],
    ["--color-body", s.article_body_color],
    ["--bg-article", s.article_bg_color],
  ] as const) {
    if (value) {
      root.style.setProperty(prop, value);
    } else {
      root.style.removeProperty(prop);
    }
  }
});
</script>
