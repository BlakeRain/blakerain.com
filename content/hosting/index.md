---
title: Self-hosting
summary: A list of things that I self host.
subtitle: true
---

Inspired by [Matze's page](https://kittsteiner.blog/self-hosting/), below is a list of the services
an software that I self-host. This is not an exhaustive list, and some of it is conflated with
[greylight.systems](https://greylight.systems/) stuff, but it covers the main things I use.

- [ArchiveBox](https://archivebox.io/) - A self-hosted website archiver.
- [Atuin](https://atuin.sh/) – A shell history manager. I self-host the server component.
- [Audiobookshelf](https://audiobookshelf.org/) - A self-hosted audiobook and podcast server. This
  keeps track of all my podcasts and audiobooks, fetching the recent episodes of podcasts. I mostly
  use [Absorb](https://github.com/pounat/absorb) to listen on mobile.
- [Caddy](https://caddyserver.com/) – Web server and reverse proxy. I use it to manage TLS
  certificates with [Let's Encrypt](https://letsencrypt.org/), and to route traffic to the various
  services I run. Pretty much everything is behind Caddy.
- [Calibre](https://github.com/crocodilestick/Calibre-Web-Automated) – A self-hosted ebook manager.
  I keep all my eBooks in Calibre, and read them either on my [Kobo Libre
Color](https://ereader.kobo.com/en-gb/products/kobo-libra-colour) or in [Readest](https://readest.com/).
- [Cement](https://git.blakerain.com/BlakeRain/cement) – A self-hosted pastebin service. You can
  find it at [paste.blakerain.com](https://paste.blakerain.com/). This is one of my own projects.
- [changedetection.io](https://changedetection.io/) – A self-hosted change detection service. I
  mostly use this to detect things like new comments on [Hacker News](https://news.ycombinator.com/).
- [Forgejo](https://forgejo.org/) – A recent edition to my self-hosted services. I used to run
  [Gitea](https://about.gitea.com/) but migrated to Forgejo. This can be found at
  [git.blakerain.com](https://git.blakerain.com/). This is basically a hedge against GitHub going
  completely evil, and I also use it for private repositories.
- [FreshRSS](https://freshrss.org/) - A self-hosted RSS and Atom feed aggregator.
- [Nogon](https://nogon.eu/) – A self-hosted full content search index for sites I've visited.
  Previously called _Hister_. I use this as my default search engine, falling back to
  [SearXNG](https://github.com/searxng/searxng) and [DuckDuckGo](https://duckduckgo.com/).
- [Homebox](https://homebox.software/en/) – Self-hosted inventory management software. I host this
  at home, just to keep track of components and other bits and pieces. Where are all the cables and
  Raspberry Pis? Homebox (probably) knows!
- [Immich](https://immich.app/) - Backup and organise photos from mobile devices.
- [Jellyfin](https://jellyfin.org/) - Self-hosted media streaming. I use this to stream all the
  films and TV shows that I rip from my DVD and Blu-ray collection.
- [Linkding](https://linkding.link/) – A self-hosted bookmark manager, that I can use to share links
  with others. You can find my public bookmarks at [links.blakerain.com](https://links.blakerain.com/).
- [Minecraft](https://www.minecraft.net/en-us) – I run a small Minecraft server with some friends.
  The server is running 1.20.1 modded with [NeoForge](https://neoforged.net/) and our own
  [modpack](https://github.com/bans-minecraft/modpack). We also have a
  [mod](https://github.com/bans-minecraft/utamacraft) for some custom functionality.
- [Navidrome](https://www.navidrome.org/) - A self-hosted music server. Supports a wide range of
  formats and metadata. Also supports (Open)Subsonic APIs, which work with lots of clients.
- [Nextcloud](https://nextcloud.com/) - alternative to Office365 or Google Docs.
- [Open WebUI](https://github.com/open-webui/open-webui) – Self-hosted interface to LLMs. Useful for
  shouting at LLMs via API with a reasonable UI.
- [Paperless NGX](https://docs.paperless-ngx.com/) - A self-hosted document management system.
- [Parcel](https://git.blakerain.com/BlakeRain/parcel) – A self-hosted file sharing service.
  Actually another project of mine. I use it to share files with friends and family, with some teams
  configured for different groups.
- [Penpot](https://penpot.app/) – UI design tool.
- [Postfix](https://www.postfix.org/) + [Dovecot](https://www.dovecot.org/) – I run my own email
  server. The build is quite custom, not an off-the-shelf deployment. There's software to manage all
  the domains and mailboxes. I'll probably open source it all at some point.
- [Plausible Analytics](https://plausible.io/) – A privacy-focused web analytics tool. I mostly use
  this to track visits to my personal website and blog. It's very lightweight, so I find it useful
  to fire events into it to track app usage and so on.
- [Readeck](https://readeck.org/en/) – A read-it-later service. I am using this as a replacement
  for [Readwise](https://readwise.io/).
- [Roundcube](https://roundcube.net/) – Webmail client. Everybody knows Roundcube.
- [SearXNG](https://github.com/searxng/searxng) – A self-hosted metasearch engine. I use this as my
  default search engine. It aggregates results from multiple search engines, and is privacy-focused.
  I run this in Docker on a Raspberry Pi at home, and access it via Tailscale (see their [Tailscale
  in Docker](https://tailscale.com/kb/1282/docker) KB article).
- [Tube Archivist](https://tubearchivist.com/) – Self-hosted YouTube archiving service.
- [Uptime Kuma](https://github.com/louislam/uptime-kuma) – My favourite uptime monitor. It has lots
  of functionality. I've found it to be the most reliable. You can find my public status page at
  [status.blakerain.com](https://status.blakerain.com/).
- [Vaultwarden](https://github.com/dani-garcia/vaultwarden) - The unofficial Bitwarden compatible
  server.
- [Web Minidisc Pro](https://github.com/cmsj/docker-webminidiscpro) – A browser-based tool to
  transfer music from my computer to Minidisc.
- [Zot Registry](https://zotregistry.dev/) - An OCI-native container image registry.

# IaC

I mostly use [Terraform](https://www.terraform.io/) to manage the above, along with services I host
for others that I've not mentioned. I have a few repositories that contain the code for different
parts of the infrastructure. Unfortunately, these are all private repositories, but they are not
very complex. Mostly I'm using the [AWS](https://aws.amazon.com/) and [Docker](https://www.docker.com/)
providers. I might open source some of the code, like the mail server setup.

# Backups

All my backups are done using [Borg](https://borgbackup.readthedocs.io/en/stable/), with some
scripts to automate the process. Typically Borg runs in a Docker container and backs up volumes from
other containers, pushing to external storage. I use two main services for external storage:

- [rsync.net](https://rsync.net/) – they give you an empty UNIX filesystem to access with any SSH
  tool. Been around for ages.
- [Hetzner Storage Box](https://www.hetzner.com/storage/storage-box/) – Similar offering from our
  friends in Germany. I use Hetzner for dedicated servers too.


