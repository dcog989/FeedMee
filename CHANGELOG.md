# Changelog

Version history of notable project changes, using [conventional commits](https://www.conventionalcommits.org/):

- - -
## v1.30.0 - 2027-01-02
#### Features
- (**website**) add language labels and copy buttons to code blocks - (ef13b59) - dcog989
- (**website**) open full-size screenshot in lightbox - (453dbe6) - dcog989
- (**website**) add generated GitHub Pages site - (9b9df5d) - dcog989
#### Bug Fixes
- (**ci**) redeploy Pages when justfile or the workflow changes - (31a4780) - dcog989
- (**tooltips**) increase tooltip text size - (8b2023c) - dcog989
- (**website**) stop scroll anchoring from jittering the compact header - (e3ab2d9) - dcog989
- (**website**) size carousel screenshots to their rendered slot - (0036b5b) - dcog989
- (**website**) restore nav list marker reset - (9a1ab98) - dcog989
- (**website**) clean up template markup and carousel state - (150f9ea) - dcog989
- (**website**) share README asset helpers and watch sources - (d721bf2) - dcog989
- (**website**) load the logo through Vite so the dev server serves it - (0b01415) - dcog989
- (**website**) correct palette comments and drop duplicate accent token - (1f704db) - dcog989
- (**website**) match screenshot sizes to slide width and add 1440w variant - (a8a1856) - dcog989
- (**website**) support nested screenshot paths and escape alt text - (e97a783) - dcog989
- (**website**) only open lightbox on plain clicks and avoid empty image src - (912b9cc) - dcog989
#### Documentation
- readme refined, new screenshot - (67ff119) - dcog989
- align README and AGENTS with current recipes and website - (06933ef) - dcog989
#### Refactoring
- (**website**) rename neutral ramp to ui - (6fa2831) - dcog989
- (**website**) drive neutral tokens from the monochrome ramp - (c2cc420) - dcog989
- (**website**) fold site overrides into scaffold layers - (d7a4542) - dcog989
- (**website**) move site overrides into unlayered stylesheet - (b92c0aa) - dcog989
- use a single SVG source for logo assets - (b77f0ba) - dcog989
#### Miscellaneous Chores
- (**website**) remove dead CSS and redundant token fallbacks - (6875db1) - dcog989
- updates - (bbf8b75) - dcog989
#### Style
- (**website**) tokenize remaining values and drop redundant rules - (c9ddaf4) - dcog989
- (**website**) strengthen markdown table header border - (15fa374) - dcog989
- (**website**) shrink heading scale and tighten section spacing - (6eec8a8) - dcog989
- (**website**) colour horizontal rules with the accent and widen spacing - (a7b6e9c) - dcog989
- (**website**) add accent top border to section headings - (d2035c6) - dcog989

- - -

## v1.29.1 - 2027-01-01
#### Bug Fixes
- (**deps**) update zbus to 5.19.3 to fix RUSTSEC-2026-0752 - (3c419d7) - dcog989
#### Miscellaneous Chores
- (**deps**) bump taiki-e/install-action - (f83b1be) - dependabot[bot]
- updates - (bed85d9) - dcog989

- - -

## v1.29.0 - 2026-12-28
#### Features
- (**settings**) add article title and body font size controls - (7e94f96) - dcog989
#### Bug Fixes
- (**export**) show OPML export success without a warning alert - (31f2859) - dcog989
- (**types**) add Svelte content mapper for TypeScript 7 type checks - (5a07852) - dcog989
#### Refactoring
- (**build**) consolidate package scripts into the justfile - (e031f18) - dcog989
- (**css**) centralise UI typography on a shared font-size scale - (ead39ad) - dcog989
- (**svelte**) replace deprecated class and action directives - (0f3f47a) - dcog989
#### Miscellaneous Chores
- (**deps**) bump the actions group with 2 updates - (6a2f53c) - dependabot[bot]
- (**deps**) bump taiki-e/install-action - (8a3437b) - dependabot[bot]
- updates - (3daeca2) - dcog989
- updates, TS 7.1 - (5795328) - dcog989
#### Style
- (**ui**) unify control geometry, focus rings, and manage dialog layout - (c96ed2c) - dcog989

- - -

## v1.28.1 - 2026-12-17
#### Bug Fixes
- (**ci**) install unzip on Windows runner before install-action - (d74c40d) - dcog989
- (**startup**) select newest article as soon as the visible view refreshes - (3dd885e) - dcog989
#### Documentation
- update screenshot - (cf80f72) - dcog989

- - -

## v1.28.0 - 2026-12-17
#### Features
- (**articles**) add mark all unread action - (c53367d) - dcog989
- (**articles**) dim read article thumbnails via CSS - (681f458) - dcog989
#### Bug Fixes
- (**articles**) mark the open article read when switching views - (c6f2a09) - dcog989
- (**refresh**) prioritise the visible view's feeds during startup refresh - (a993992) - dcog989
- (**types**) expose selectedArticle on FeedStore - (45dfbf0) - dcog989
#### Miscellaneous Chores
- updates - (9e4ebef) - dcog989
- updates - (89d01e5) - dcog989

- - -

## v1.27.3 - 2026-12-11
#### Bug Fixes
- (**db**) take a feed's corrected title and date on refresh - (3618e45) - dcog989
- (**db**) fold case-variant folders onto one row - (d545748) - dcog989

- - -

## v1.27.2 - 2026-12-11
#### Bug Fixes
- (**article**) match title URL tooltip to app tooltips and hide on right click - (139cfa6) - dcog989
- (**css**) size icon buttons from their box and drop a dead colour fallback - (9dfa14f) - dcog989
- (**db**) stop the retention cutoff panicking on a bad clock - (f9a51a0) - dcog989
- (**db**) survive duplicate links during refresh - (9f4b3dc) - dcog989
- (**db**) detect pre-baseline libraries by their schema - (c4265a0) - dcog989
- (**theme**) add danger colour tokens and use the text accent for text - (6b471ea) - dcog989
- (**thumbnails**) match style-directory image variants by file name - (19a9fb6) - dcog989
- (**tooltip**) show hints after a 750 ms hover delay - (f7660fd) - dcog989
- (**ui**) use the app tooltip and one spinner, and honour reduced motion - (f3b1ea5) - dcog989
#### Performance Improvements
- (**db**) cut full scans from unread, image and mark-read paths - (ebc460f) - dcog989
- (**db**) index the latest view and tag cascade - (e432444) - dcog989
#### Refactoring
- (**css**) share dialog buttons, headers and icon buttons - (013cb2c) - dcog989
- (**css**) give text fields one shared base style - (6cb04fe) - dcog989
- (**db**) move the database tests into their own module - (0a4930a) - dcog989
#### Miscellaneous Chores
- (**deps**) bump taiki-e/install-action - (80009ba) - dependabot[bot]
- (**icons**) generate icons from the source SVG - (b23f218) - dcog989
- updates + format - (a6b3442) - dcog989

- - -

## v1.27.1 - 2026-12-10
#### Bug Fixes
- (**articles**) dedupe feeds by guid instead of the rotating link - (75ed16b) - dcog989
- (**rss**) parse Atom feeds with empty text elements - (631bb3a) - dcog989
- (**thumbnails**) fill website feed images and read bare srcset widths - (a9180a3) - dcog989
- (**ui**) make Edit Feed URL selectable - (098d1aa) - dcog989
#### Miscellaneous Chores
- (**deps**) bump the actions group with 2 updates - (cd0570f) - dependabot[bot]
- (**template**) exclude .copier-answers.yml from yamlfmt - (e351c8a) - dcog989
- updates - (8d3d060) - dcog989

- - -

## v1.27.0 - 2026-12-05
#### Features
- (**reader**) copy article text and links from the reading pane - (c928d4a) - dcog989
#### Bug Fixes
- (**feeds**) fall back to article body images when og:image is empty - (2576721) - dcog989
- (**feeds**) upgrade low-resolution feed images from the article page - (c84cfd6) - dcog989
- (**feeds**) use media:thumbnail and skip video media for article images - (7409c15) - dcog989
- (**startup**) select the refreshed newest article on startup - (967839a) - dcog989
- (**taplo**) match excludes in nested directories - (d4add85) - dcog989
#### Refactoring
- (**ui**) rename Read Later labels to Bookmarks - (76d674d) - dcog989
#### Miscellaneous Chores
- (**deps**) set dependabot commit prefix - (6eadb06) - dcog989
- updates - (02ee449) - dcog989
- updates - (14599d2) - dcog989

- - -

## v1.26.1 - 2026-12-04
#### Bug Fixes
- (**ci**) install zenity in the Arch package job - (df2805e) - dcog989
- (**feeds**) assume https for scheme-less URLs in add dialog - (4627131) - dcog989
- (**tooling**) exclude nested target dirs from taplo - (28fddcf) - dcog989
#### Continuous Integration
- (**release**) disable Go module cache - (53ff6f1) - dcog989
- (**release**) check the tag against the manifest - (c49d084) - dcog989
- (**release**) verify the tag matches the project version - (17d472a) - dcog989
- disable setup-go module cache - (dd3203b) - dcog989
#### Miscellaneous Chores
- (**cog**) add the cog.toml header - (59a1cce) - dcog989
- (**cog**) adopt the minimal cog.toml format - (c5f5ed5) - dcog989
- (**deps**) bump EmbarkStudios/cargo-deny-action - (b3bc9f7) - dependabot[bot]
- updates - (08699d9) - dcog989
- sync formatter setup from scaffold - (18c0a8d) - dcog989
- sync .gitignore from scaffold - (be4b910) - dcog989
- remove bun from dependabot - (17b5bde) - dcog989

- - -

## v1.26.0 - 2026-11-30
#### Features
- (**about**) add repository, releases and issue tracker links - (90648a0) - dcog989
- (**feeds**) resolve and store the site-declared favicon - (78ba5c2) - dcog989
#### Bug Fixes
- (**lint**) resolve descending specificity warnings and app.html formatting - (e04ebdc) - dcog989
- (**rss**) adapt entry timestamps to feed-rs 3.1's jiff dates - (ff4508c) - dcog989
- (**thumbnails**) cap thumbnail downloads and use page srcset variants - (86b0b7f) - dcog989
#### Continuous Integration
- align workflows, hooks and justfile with the scaffold convention - (484d5cd) - dcog989
#### Refactoring
- justfile dev -> run - (7036ac0) - dcog989
#### Miscellaneous Chores
- (**deps**) update to tauri 2.13 and switch dialogs to the xdg portal - (baf1720) - dcog989
- (**deps**) bump EmbarkStudios/cargo-deny-action from 2.1.2 to 2.1.3 - (94a5921) - dependabot[bot]
- updates - (232fefd) - dcog989
- remove cargo from dependabot - (d88e471) - dcog989
- updates - (471e827) - dcog989
- sync with scaffold - (bfe9c99) - dcog989

- - -

## v1.25.0 - 2026-11-22
#### Features
- (**about**) add log level controls and drop from settings - (4df6609) - dcog989
- (**about**) redesign, refine - (9807153) - dcog989
- (**backup**) keep the last 10 and only write when subscriptions change - (4b5c3ba) - dcog989
- (**manage**) add close button to manage content dialog - (f995737) - dcog989
- (**nav**) show a 0 badge for fully read feeds instead of the refresh icon - (861468e) - dcog989
- (**nav**) move settings and about buttons into top toolbar - (159d95b) - dcog989
- (**reading-pane**) show feed favicon in the article header - (845357e) - dcog989
- (**settings**) choose latest or last opened article on startup - (f26285f) - dcog989
- (**shortcuts**) open settings with ctrl+comma - (c715593) - dcog989
- (**ui**) add icons to modal titles, consistent styling - (0402b2c) - dcog989
#### Bug Fixes
- (**about**) label the folder as subscription backups - (926a8dc) - dcog989
- (**articles**) correct upserts, unread badges and latest view - (63e41f8) - dcog989
- (**articles**) hide orphaned saves from Latest and keep the blocked list scrollable - (318cec6) - dcog989
- (**articles**) keep a finished loadMore from clearing a newer reload - (a510580) - dcog989
- (**backup**) prune old backups even when subscriptions are unchanged - (34eb681) - dcog989
- (**commands**) keep blocking database work off the main thread - (7eb9e88) - dcog989
- (**config**) write files atomically and apply retention now - (2a614f5) - dcog989
- (**db**) actually drop sentinel orphans when unsaving - (de520ff) - dcog989
- (**db**) carry a save onto the hidden copy when a feed is deleted again - (7f09963) - dcog989
- (**db**) match all search terms instead of the exact phrase - (8581537) - dcog989
- (**db**) keep the daily purge off undated rows and out of the FTS rebuild - (bfdb8ff) - dcog989
- (**db**) keep tagged articles and their tags when a feed is deleted - (5769679) - dcog989
- (**db**) move pre-baseline libraries aside instead of re-stamping them - (8b8c2d7) - dcog989
- (**feeds**) preserve article state and surface cursor errors - (639dfb2) - dcog989
- (**feeds**) confirm a library-wide mark-all-read and prune deleted folders - (c2c8ea3) - dcog989
- (**modal**) keep the focus ring off mouse-opened triggers - (e0b2d13) - dcog989
- (**net**) reject CGNAT, this-network and benchmarking ranges - (3852922) - dcog989
- (**opml**) refresh only the imported feeds - (4849bc8) - dcog989
- (**opml**) harden import and export - (7c43037) - dcog989
- (**reading-pane**) build the byline from present parts - (a6562f6) - dcog989
- (**reading-pane**) reserve scrollbar gutter to stop content shift - (89adca6) - dcog989
- (**scraper**) cap the articles taken from one page - (9708d06) - dcog989
- (**settings**) flush the pending save when the settings dialog closes - (68b4904) - dcog989
- (**settings**) keep articles when the settings file cannot be parsed - (bef2d82) - dcog989
- (**settings**) render shorthand hex in colour swatches - (568ed80) - dcog989
- (**settings-ui**) name the mark-read option for what it does - (1594469) - dcog989
- (**startup**) read the last article first and forget deleted folders - (cb94759) - dcog989
- (**startup**) keep the library and settings when files are unreadable - (5db1c59) - dcog989
- (**tags**) keep articles when the last tag goes - (135b828) - dcog989
- (**tags**) drop articles left unreachable by the last tag - (5c95a8c) - dcog989
- (**theme**) neutral greys, refine bg colors - (4130c63) - dcog989
- (**thumbnails**) give every cache write its own temp file - (3c9d7b1) - dcog989
- (**ui**) refine colors - (3304966) - dcog989
- (**ui**) about modal labels wrapping - (384dcba) - dcog989
- (**vite**) warm the app shell to avoid the dev CSS load race - (500c069) - dcog989
#### Performance Improvements
- (**commands**) run bulk row changes off the main thread - (2422ab0) - dcog989
- (**rss**) probe conventional feed paths concurrently - (a8d3620) - dcog989
#### Documentation
- refine app description - (1c00e1a) - dcog989
- custom dark theme matching the app - (481e670) - dcog989
- custom dark theme matching the app - (53a394a) - dcog989
- custom dark theme matching the app - (d349539) - dcog989
- use dark theme for the Pages site - (575ba28) - dcog989
#### Tests
- (**db**) cover the feed URL lookup used by rename - (14b120a) - dcog989
- (**db**) cover bulk mark-read, search operators and upsert branches - (6746d82) - dcog989
#### Continuous Integration
- install just on the windows job - (660f476) - dcog989
#### Refactoring
- (**db**) share the unread predicate - (62eec3b) - dcog989
- (**db**) rely on the foreign key cascade when deleting a tag - (db3ab12) - dcog989
- (**settings**) merge visual options under Visuals - (74ec982) - dcog989
- (**settings**) fix refresh debounce at 4 minutes - (e0307c0) - dcog989
- (**shortcuts**) reuse the article read action - (2b198e2) - dcog989
#### Miscellaneous Chores
- (**ci**) drop the duplicate test run - (63c0a45) - dcog989
- (**deps**) bump EmbarkStudios/cargo-deny-action from 2.1.1 to 2.1.2 - (b128379) - dependabot[bot]
- (**release**) use the built-in changelog template - (08a6459) - dcog989
- updates - (057bdd6) - dcog989
- updates - (6aa0a9b) - dcog989
#### Style
- (**backup**) collapse nested if to satisfy clippy - (1ef982c) - dcog989
- (**nav**) pin manage content to the toolbar's right edge - (04528b0) - dcog989

- - -

## v1.24.0 - 2026-11-19

#### Features

- (64f5d28) show when a feed, folder or library is already fresh - dcog989

- (e873a30) mark an article read when leaving it instead of on open - dcog989

- (70d3f50) warn when two commands share a key - dcog989

#### Bug Fixes

- (0a1ad58) load the site's own favicon before falling back to an icon service - dcog989

- (0e23f2d) restore wheel scrolling and held arrow key repeat - dcog989

- (50245fc) run tests in check and keep system install out of package - dcog989

- (ace39c0) stop the reset effect from looping on loadGen - dcog989

- (a80371d) clear remaining svelte-check warnings - dcog989

- (1ea5d0c) only strip a heading that starts with the article title - dcog989

- (db97fa0) let the feed icon fallback survive markup changes - dcog989

- (19a3007) match body images whose file name carries a size suffix - dcog989

- (56ac671) keep the paste menu in text fields and the tooltip on screen - dcog989

- (a269358) let the panes keep keyboard activation and ignore shortcuts behind dialogs - dcog989

- (dc27a22) keep tag edits in place and surface feed and folder save errors - dcog989

- (9a0a975) stop misstating the licence and confirm copies - dcog989

- (642eafe) keep context menus on screen - dcog989

- (f2b1e1a) record keys exactly as they are matched - dcog989

- (b09e536) keep form values valid and clear thumbnails for real - dcog989

- (26712e8) focus dialogs and let only the top one handle Escape - dcog989

- (acff0b0) re-render less, scope search honestly and tag from one popover - dcog989

- (6fa8789) dedupe paged articles and own mark-read in one place - dcog989

- (8cac3f0) keep stale content and stray browser windows out of the reading pane - dcog989

- (6d68504) treat an empty folder as fresh - dcog989

- (23f97d7) correct drag-drop, selection and scroll behaviour - dcog989

- (757ee89) keep arrow keys and startup off the hidden uncategorized folder - dcog989

- (aea95a1) default the refresh debounce to three minutes - dcog989

- (36358f6) let a manual refresh bypass the freshness window - dcog989

- (b27c859) match the database read rule when marking all read - dcog989

- (086fdfa) keep a view after deleting the open feed or folder - dcog989

- (b8cf76a) report a failed Read Later toggle - dcog989

- (7110d5d) bound the blocked-phrase page scan - dcog989

- (2d11ad4) keep the open article when a refresh reloads the list - dcog989

- (b29eda0) apply a feed switch before marking the old feed read - dcog989

- (ec06e45) stop the global handler swallowing arrows in dropdowns - dcog989

- (bbd42b6) disarm the recorder when its dialog closes - dcog989

- (e20119d) match the backend thumbnail default and stop duplicating it - dcog989

- (c9dbbe9) keep keyboard focus in the nav after opening a feed - dcog989

- (3e404f2) recover from a missing saved view or bad stored state - dcog989

- (cf26fbb) set the program name so Wayland reports the app id KWin matches - dcog989

- (3636c15) raise the decode budget to match the dimension guard - dcog989

- (9636420) set the GTK app id so Wayland matches the desktop entry - dcog989

- (4ae4a85) keep the better copy's summary when a low-res duplicate arrives - dcog989

- (14d1b5d) enable reqwest query feature and borrow log spec - dcog989

- (9da8cc6) show the failure dialog from a worker thread - dcog989

- (118f7b7) surface the automatic subscription backups - dcog989

- (2ba616c) write exports from the export command - dcog989

- (7a8df48) keep feed types, nested folders and empty folders - dcog989

- (a1f1670) fall back to defaults for missing keys - dcog989

- (048e478) drop the daily vacuum and run a pass on every launch - dcog989

- (a59f431) keep the database on transient errors and report boot failures - dcog989

- (afff964) bound image decoding and cache memory - dcog989

- (285045a) accept short articles and decode declared charsets - dcog989

- (b86e956) cap page reads and reject navigation links - dcog989

- (22e05ed) validate renamed URLs and normalize OPML feeds - dcog989

- (b23a08c) write settings atomically and apply them live - dcog989

- (406fa6a) catch up pagination and map posts correctly - dcog989

- (586f67c) pick the right feed and decode pages correctly - dcog989

- (1273aa1) skip feeds that are already subscribed - dcog989

- (0953e51) harden feed discovery and make adds atomic - dcog989

- (ca9de4a) group feeds in one query and refuse duplicate feed URLs - dcog989

- (0328de2) reuse the stored tag when the name already exists - dcog989

- (1161c90) look up only fetched URLs and drop orphaned sentinel rows - dcog989

- (21501ec) keep paging when blocked phrases empty a page - dcog989

- (2e24463) resume migrations on upgraded databases and move maintenance off startup - dcog989

- (5855f50) show the window if the frontend never asks for it - dcog989

- (c48b251) refuse feed URLs that point at the local network - dcog989

- (fce890b) drop the phone layout and set a window minimum - dcog989

- (a2826c7) stop saving theme colours on unrelated edits - dcog989

- (e8d99de) reset pkgrel on version bump - dcog989

- (fd03ffa) ship the desktop entry under the app id - dcog989

- (0cbb320) raise the minimum rust version to 1.88 - dcog989

- (4c1ccae) decode gif images - dcog989

- (0bc52a9) declare linux package dependencies for deb and rpm - dcog989

- (2732fbb) add a content security policy that keeps inline styles working - dcog989

#### Performance Improvements

- (274c237) cap image downloads at 10MB - dcog989

#### Refactoring

- (6569545) drop unused base64 dep, use str::trim_prefix - dcog989

- (1d0d339) drop the unreachable input guard and unused clear - dcog989

- (a4e0e8d) share the dialog action-button styles - dcog989

- (a1c0354) let the store own the UI state - dcog989

- (8a94ffe) drop freshness tooltips that can go stale - dcog989

- (7c56056) name the fetch budget for what it bounds - dcog989

- (7a89bdb) send appearance changes as a patch - dcog989

- (38b8b73) move article appearance into its own component - dcog989

- (ff219ad) drop unused store imports - dcog989

- - -

## v1.23.3 - 2026-11-12

#### Bug Fixes

- (8f101b4) stop pane keydown handler swallowing spaces in search input - dcog989

- - -

## v1.23.2 - 2026-11-03

#### Refactoring

- (fcec889) replace rusqlite_migration with user_version loop - dcog989

- - -

## v0.23.1 - 2026-10-17

#### Bug Fixes

- (bef3509) use props type annotation instead of $props type argument - dcog989

- (7b7c1c1) dedupe hero image against CDN-resized body variants - dcog989

- (2beb02d) prevent refresh from re-inserting expired articles - dcog989

- (f62487f) add timestamps to log entries - dcog989

- - -

## v0.23.0 - 2026-09-29

#### Features

- (55ec9a8) use download icon for load full content action - dcog989

- (556312f) add storage management controls - dcog989

- (1d5d142) add Open Latest Log action - dcog989

- (749b591) resolve app directories via Tauri PathResolver - dcog989

#### Bug Fixes

- (580a537) use ui-serif and normal weight for list titles - dcog989

- (8e15bdb) collapse stale expanded folder on startup - dcog989

- (a6822e7) treat zero article retention as "Never" - dcog989

- (90c86a1) keep saved articles when deleting a feed or folder - dcog989

- (f8f3053) prebundle lucide-svelte to stop dev virtual CSS race collapsing layout - dcog989

- (23f1b5d) probe conventional feed paths when HTML discovery fails - dcog989

#### Refactoring

- (c161de0) remove custom-titlebar layout relics - dcog989

- (47b6462) drop no-op gtk titlebar call in setup_window - dcog989

- (e372cdc) replace readabilityrs with dom_smoothie - dcog989

- (a4a30e9) collapse schema migrations into a single baseline - dcog989

- (170c3b5) replace simplelog with flexi_logger for daily log rotation - dcog989

- (1eb7911) replace simplelog with flexi_logger for daily log rotation - dcog989

- - -

## v0.22.13 - 2026-09-24

#### Bug Fixes

- (d58b339) replace spoofed Chrome user agent with FeedMee reader UA - dcog989

- (5e42be3) remove focus outline from article body on keypress - dcog989

- (918bbce) prevent duplicate hero when body image URL is entity-encoded - dcog989

- (5d54e15) prevent stacked keydown listeners and auto-refresh timers - dcog989

- (649f897) clone settings before persisting to avoid aliasing - dcog989

- (fe4a943) restore valid {\@const} syntax mangled by biome --write - dcog989

- (a99baa4) make store the single owner of expandedFolders - dcog989

- (c13b521) guard drag-and-drop payload parsing - dcog989

- (87d9ade) handle reload failure instead of unhandled rejection - dcog989

- (f6b0a4c) catch async clipboard read rejection - dcog989

- (e538bb5) sync unread badge on context-menu read toggle - dcog989

- (768598d) restore unread count when marking read fails - dcog989

- (a91328b) remove recorder keydown listener with matching capture flag - dcog989

- (0ac9853) avoid nesting settings lock inside db lock - dcog989

- (0334c19) preserve config file and warn when settings cannot be parsed - dcog989

- (368fc00) expire date-less articles by insertion time - dcog989

- (6216962) cap image download size before buffering response - dcog989

- (e7d8391) retain MAX_BACKUPS files when rotating backups - dcog989

- (46d8af9) fall back to terminal logging when log file cannot be opened - dcog989

- (0a34322) use unwind panics so article parser guard is effective - dcog989

- (164aa86) prevent UTF-8 panic when truncating post titles - dcog989

- (41918e0) correct inverted sort order in article search - dcog989

- (2ea856e) enable gzip/brotli decompression on the HTTP client - dcog989

- (abc2abb) upgrade low-resolution feed thumbnails via og:image - dcog989

#### Performance Improvements

- (462b994) compare settings without JSON serialization - dcog989

- (cc67236) drop keyed remount for reactive tag icons - dcog989

- (d08d286) compute thumbnail cache key once per card - dcog989

- (942f11c) throttle pane resize to animation frames - dcog989

- (a18bb45) make folder/feed/tag/OPML deletion atomic with transactions - dcog989

- (f0c0df3) add partial index for saved-article queries - dcog989

- (a63d8a4) move blocking maintenance, import, and scrape work off async workers - dcog989

- (56f910f) borrow feed entries instead of cloning the whole feed - dcog989

- (de84e0a) share a single page fetch across feed discovery connectors - dcog989

#### Refactoring

- (e529f7c) use app confirm dialog for tag deletion - dcog989

- (60cfba7) extract pure article-content and feed-selection helpers with tests - dcog989

- (a1a6a20) move modal and layout state into createUI module - dcog989

- (8a255cc) expose narrow store slices via typed accessors - dcog989

- (aafd241) drive empty-state text from a lookup - dcog989

- (c1c95f7) drop redundant two-way binding on AboutModal - dcog989

- (d97a82c) drop unused createTagOps parameter - dcog989

- (c5a432a) simplify domain cache to plain map - dcog989

- (ec9acef) drop unused ShortcutDefinition.id field - dcog989

- (df18b69) compose shared store interfaces to remove duplication - dcog989

- (69cba68) centralize typed localStorage access in persistence module - dcog989

- (72ca64a) centralize Set copy-mutate-reassign in withAdded/withRemoved helpers - dcog989

- (66d4248) reuse runWithConcurrency in refreshAllFeeds - dcog989

- (8c9e0be) centralize folder expand/collapse operations - dcog989

- (5888b35) centralize feed lookups in shared helpers - dcog989

- (1e893be) return named FetchedFeed from discovery API - dcog989

- (3bd19b9) split monolithic db module into schema/feeds/articles/tags - dcog989

- (c14d1e3) move article content extraction out of refresh module - dcog989

- (3a5ce7d) inline registry construction - dcog989

- (02f23c8) drop unused return values and parameter - dcog989

- (60d6b56) remove unused deserialization fields - dcog989

- (facd9db) share page scraping between discovery and refresh - dcog989

- (525b541) centralize feed refresh outcome recording - dcog989

- (fb78489) delegate og:image fetching to shared HTML extractor - dcog989

- (ccd88ba) extract shared OPML rendering used by export and backup - dcog989

- (c63cfcf) deduplicate SQL projections and row mappers - dcog989

- - -

## v0.22.12 - 2026-09-16

- - -

## v0.22.11 - 2026-09-05
- - -

## v0.22.10 - 2026-09-02

#### Bug Fixes

- (c715f85) attach appimage to release and drop raw binary - dcog989
- - -

## v0.22.9 - 2026-09-02

#### Bug Fixes

- (869abe6) upload arch package from hidden .pkg dir - dcog989
- - -

## v0.22.8 - 2026-09-02

#### Bug Fixes

- (7c3d448) install runtime deps in arch container for makepkg check - dcog989
- - -

## v0.22.7 - 2026-09-02

#### Features

- (fa87a75) add folder selector to edit feed dialog - dcog989

#### Bug Fixes

- (52235d2) package prebuilt binary for arch instead of rebuilding in container - dcog989
- - -

## v0.22.6 - 2026-08-30

#### Bug Fixes

- (de785a7) isolate arch container build and install clang - dcog989

- (c1773ea) isolate arch container build and install clang - dcog989
- - -

## v0.22.5 - 2026-08-30

#### Bug Fixes

- (0db8355) mount package.json in arch container for pkgver resolution - dcog989
- - -

## v0.22.4 - 2026-08-29

#### Bug Fixes

- (2aac87e) mount only .pkg dir in arch container to avoid tsconfig conflict - dcog989
- - -

## v0.22.3 - 2026-08-29

#### Bug Fixes

- (eb5d0cb) build arch package on host runner and attach to release - dcog989

- (fa99a9a) install nodejs in arch build container for pkgver - dcog989
- - -

## v0.22.2 - 2026-08-29

#### Bug Fixes

- (f7c0eb9) build arch package on host runner and attach to release - dcog989
- - -

## v0.22.1 - 2026-08-29
- - -

Changelog generated by [cocogitto](https://github.com/cocogitto/cocogitto).
