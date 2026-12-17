---
title: Changelog
summary: A log of changes made to this website.
subtitle: true
menus:
  - footer_right
icon: { vendor: "bootstrap", name: "journal-text" }
sitemap:
  disable: true
---

# 2026-12-16

Replaced the old `Makefile` build process with the new [Rust-based generator](https://git.blakerain.com/BlakeRain/blakerain.com/src/commit/e3220819433099456d539a50992696498ef59a7f/src/bin/generate.rs), along with a few small fixes.

- Fixed a few issues in the new generator around canonical URLs, tag lookups, `noindex` metadata,
  and syntax CSS output.
- Don't generate the Catppuccin syntax highlighting CSS files if they already exists.
- Corrected the order of operations in the `dev` server so we check watch exclusions before
  inclusions.

# 2026-12-15

- Added the blog post [Using CoreDNS over Nebula](/blog/using-coredns-over-nebula).
- Allowed overriding the development server hostname with the `HOST` environment variable, as well
  as the existing `PORT` override.

# 2026-12-14

- Fixed the wrong query response pasted in the [2026-W50 weeknote](/weeknotes/2026-W50).

# 2026-12-13

Small changes to the [hosting](/hosting) and [uses](/uses) pages to add more software. I also
modified how Markdown images are generated so they're wrapped in `<figure>` elements.

# 2026-12-09

Add the [Pxl Area](https://pxlarea.com/x7y50) badge to the footer.

# 2026-10-19

Fixed the URL for the status page after migration of resources to `greylight.systems` from
`blacktreenetworks.com`.

# 2026-08-04

Tidying up the site CSS a bit more after yesterday's refactoring.

- Slimmed down the site-wide `main.css` by moving page-specific styles out of it: the homepage,
  [tools](/tools), and [weeknotes](/weeknotes) styles now live in per-page stylesheets, loaded via
  the same mechanism as the about/hire pages. The gzipped global stylesheet is about 40% smaller
  as a result.
- Split the `@custom-media` breakpoint definitions out of `tokens.css` into a separate `media.css`,
  so per-page stylesheets only inline the bits they actually need at build time, rather than a
  full copy of the design tokens.
- Renamed the per-page stylesheets from `style.css` to `index.css`, to match the `index.md` they
  sit next to. The filename can be overridden per page with the `css` front matter parameter (the
  homepage uses this to load `_index.css` next to its `_index.md`).
- Blog posts and individual weeknotes now also support an adjacent stylesheet, via a shared
  `page-css` partial used by all the single-page templates.
- Added "infinite scrolling" to the blog list, so that you can keep scrolling down to see more
  articles rather than having to use the pager. The pager is still there, wrapped in a `<noscript>`,
  and is shown if the article loading fails.

# 2026-08-03

A rather large batch of changes this time, mostly around hiring and merging the notes into the
blog.

- Added a [hire me](/hire) page, with a proper HTML timeline of recent experience.
- Added an "Available for hire" button to the homepage.
- Per-page `style.css` resources are now compiled with PostCSS and fingerprinted in development as
  well as production, fixing an intermittent issue where the raw file would sometimes be served
  instead of the processed one. Not sure why this was happening, but it seems to be fixed now.
- Moved the site-wide CSS into a cascade `@layer`, so page-level stylesheets (ported from tools)
  always win over the base styles without any specificity wars.
- Updated the [about](/about) page: refreshed the summary to cover additional work, added a couple
  more experience bullets, and pointed readers at the hire page for the full timeline.
- Merged the notes into the [blog](/blog) posts. I never wrote as many notes as I thought I would,
  and the distinction between the two was starting to get vague. The notes now live alongside the
  blog posts as titled page bundles, the note about the
  [AI agent reliability paper](/blog/ai-agent-reliability) has been promoted to a full post, and
  the homepage shows a single stream. No redirects, I'm afraid: I'm fairly certain nobody was
  reading them anyway.

# 2026-05-28

- Changed the [tools](/tools) pages to use Hugo [page
  resources](https://gohugo.io/content-management/page-resources/) for their scripts and
  stylesheets, rather than using inline `<script>` and `<style>` tags. This is mostly in support of
  a cleaner `Content-Security-Policy` header.
- Updated the [human.json](https://codeberg.org/robida/human.json) file to include some new vouches.
  I generated these vouches using a variant of a script by [Seth
  Larson](https://sethmlarson.dev/ive-added-human-dot-json-to-my-website), which I tweaked a bit to
  accept the nested outlines in the OPML exports from [FreshRSS](https://freshrss.org/), and to avoid
  overwriting the vouches file and output the new file to stdout. You can find the modified script
  [here](https://paste.blakerain.com/thounickud).
- I added a new release of
  [cement](https://git.blakerain.com/BlakeRain/-/packages/container/cement/v2.3.0) which includes a
  feature to embed a paste. I've used this to replace GitHub Gists.

# 2026-02-24

- Remove use of Tailwind CSS. This meant quite a [bit of
  work](https://git.blakerain.com/BlakeRain/blakerain.com/compare/before-tool-removal...v2.13.0),
  just to get the site to look the same as before 🫠

# 2026-02-23

- Replaced literal uses of my name with the site param `author.name`.
- Moved the navigation menu code to a separate file.
- Unified the social links into a single partial.
- Increased the size of the social links in the navigation bar.

# 2026-02-22

- Fixed some markdown styling issues; mostly spacing.
- Fixed some cover image quality issues.
- Fixed an issue with background images on iOS (no `background-position`).
- Fixed layout of the `book` shortcode on mobile devices.
- Fixed handling of notes that don't have a link.
- Added the [weeknote](/weeknotes/2026-W08) for 2026-W08.
- Add note to figures when you can click image to enlarge.
- Add the summary of a weeknote to the title block.
- Add support for external links in headings.
- Add subtitle to the book shortcode.
- Cleaned up the width of the site content to be more consistent.
- Removed all the `/tools` pages, as I haven't visited them in a while.

# 2026-02-15

- Added the first [weeknote](/weeknotes/2026-W07) to the site.
- Various CSS and layout improvements.
- Added optional archive links to [notes](/blog).

# 2026-02-07

- Updated some of the [tag](/tags) descriptions.
- Fixed the [tags](/tags) page to be more responsive.
- Tidied up the index page to use less elements.

# 2026-02-05

- Added various [IndieWeb](https://indieweb.org/) markdown to the site.
- Fixed the overflow of tables pushing content out of viewport on mobile.
- Removed the `bookmark` shortcode in favour of simpler links.
- Refactored some of the partials to simplify the template code.

# 2026-02-03

- Removed references to Bluesky.
- Restored the time at which a post was published (no longer just the date).
- Tidied up and published the post about [summarisation](/blog/i-dont-like-automatic-summarisation).
- Fixed the missing margin at the bottom of tables.

# 2026-02-02

- Added the latest notes to the homepage.
- Fixed the leading of headings in blog and notes.

# 2026-01-23

- Fixed the color of `<strong>` in markdown in dark mode.
- Fixed various spelling mistakes.
- Changed the RSS feed link in the footer to the new combined feed.
- Added a combined feed for both blog posts and notes.
- Fixed heading width in blog and notes.

# 2026-01-08

- Migrated to [Hugo v0.154.0](https://github.com/gohugoio/hugo/releases/tag/v0.154.0). This mostly
  involved changing the `layouts` directory structure to the
  [new one](https://gohugo.io/templates/new-templatesystem-overview/).
- Added [tags](/tags) to the [notes](/blog). I also changed the rendering of an individual note
  page to include some metadata: date, tags, and reading time. This brings the notes somewhat more
  in line with blog posts.
- I updated the [OPML feed](/downloads/feeds.opml.xml) to include new feeds that I follow.
- Added a post for the [Album of the Year 2025](/blog/album-of-the-year-2025).
- Include full post content in the RSS feed.

# 2025-12-28

- Added some more blogs to the [blogroll](/blogroll), and a link to the OPML file for the full list
  of feeds I follow.
- Added some more software and services to the [uses](/uses) and [hosting](/hosting) pages.

# 2025-10-14

- Added the [BibTeX to Markdown](/tools/standalone/bibtex-to-markdown) converter created by [Claude
  Code](https://github.com/anthropics/claude-code) to the [tools](/tools) page.

# 2025-10-08

- Added back the [tools](/tools) page with a new style.
- Added the [.mobileconfig generator](/tools/generate-mobileconfig) tool.
- Added the [generate TOTP](/tools/standalone/generate-totp) tool.
- Added the [fetchmail configuration generator](/tools/standalone/generate-fetchmail) tool.
- Added the [RR demonstrator](/tools/rr-and-risk) tool.
- Fixed incorrect link to the [status page](https://status.blacktreenetworks.com) in the footer, now
  that the site has moved domain.

# 2025-08-29

- Added [An Almost Anonymous Blog](https://lwgrs.bearblog.dev/) to the [blogroll](/blogroll).
- Added [Steph Ango](https://stephango.com/)'s site to the [blogroll](/blogroll).
- [Notes](/blog) now render as individual pages, and the notes list now includes "self links" with
  each note.
- Added [Bitnami are shutting down their Docker images](/blog/bitnami-shutting-down-docker-images/) note.

# 2025-08-26

This evening was spent adding some [slash pages](https://slashpages.net/) to the site.

- Added [/blank](/blank) page. Intentionally left blank.
- Added the [/blogroll](/blogroll) page, listing other sites that I read and recommend.
- I removed the `/tools` page, as it was just a single tool that I no longer maintain or use.
- Added [/hosting](/hosting) page, listing things I self-host.
- Added the last four blog posts to the bottom of the homepage.

[git log]: https://git.blakerain.com/BlakeRain/blakerain.com/commits/branch/main

# 2025-08-23

- Added the [uses](/uses) page listing the hardware and software I use.
- Reworked the menus and the footer links. Links are now on both sides.
- Headings now have anchor links (indicated by a `#` symbol that appears on hover).

# 2025-08-22

- Workflows now run [Forgejo](https://forgejo.org/) self-hosted runner. This means the `.github`
  directory has been replaced with a `.forgejo` directory.
- Added the self-hosted [Forgejo](https://git.blakerain.com/BlakeRain) link to the header.
- Started the changelog.
