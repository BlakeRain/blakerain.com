---
date: 2026-12-13T18:21:00
summary: Recent changes to self-hosting and some links
coverImage:
  author: Blake Rain
---

True to form, I've left it a long time between notes. It's now been 15 weeks since the [last
weeknote](/weeknotes/2026-W35) (week 35), which is the longest gap so far. I'm certain that I can
beat this though, and get up to half a year between weeknotes. Maybe I should just aim for
"quarterly notes" instead 😞

# Recent Happenings

In the past week or two there have been a fair number of things happening. Mostly focussed around
changes to my self-hosting setup.

## Pxl Area

I found out about [Pxl Area] from Adam's [Little Bits issue 41]. It's a 100x100 grid, where each of
the 10,000 coordinates represent a real person, linking to their online presence. I thought this was
a lovely idea, so I "claimed" a spot at 7, 50 in the region called _Vector Fields_.

![My entry on pxl area](pxl_area.png)

Pixel area also has a [pulse](https://pxlarea.com/pulse/), which shows the latest posts from
available RSS feeds of claimed spots. I'd like it if we could get this as an RSS feed.

{% from "macros/quote.html" import quote %}
{% call quote("Oleh Providnyk", url="https://pxlarea.com/#about") %}
Behind every pixel there is a person who wanted to have their own place on the web. Someone keeping
a blog, a photo journal, or notes about their garden that maybe three people read – and they keep
doing it anyway. That’s the part I care about: there is a person behind every square, with their own
interests, ideas and way of doing things.
{% endcall %}

I've also added my first badge to the footer of this site, which gives the coordinates of my claimed
spot on the Pixel Area grid.

<figure>
{% include "layout/badges/pixel-area.html" %}
</figure>

It might take a while for me to get up to the number of badges I see on other peoples sites. Like
[Joel's](https://joelchrono.xyz/) awesome site, which has an array of _cool buttons_:

![Joel's grid of cool buttons](joels-cool-buttons.png)

[pxl area]: https://pxlarea.com/
[Little Bits issue 41]: https://www.adamsdesk.com/posts/little-bits-issue-41/
[7x50]: https://pxlarea.com/x7y50

## Reading Manga

I've been reading quite a bit more manga recently. I recently changed my hosting of manga to
[Stump]. I still read manga with the [Panels] app, mostly on an old iPad Mini. I used to copy manga
from my PC or laptop using [LocalSend], but with the changeover to Stump, which provides [OPDS]
support, I can stream manga from the server over my VPN.

I've noticed, however, that whilst Panels does a great job of keeping track of my progress, that
information is not really making its way back to Stump. The documentation for Stump suggests that
this [will work](https://www.stumpapp.dev/docs/guides/fundamentals/progress#supported-clients)
with clients that support OPDS-PSE, but this doesn't seem to match up with the [Panels documentation]:

![Panels progress sync](panels-progress.png)

I think that I might have to change my hosting for manga from Stump over to [Komga] or [Kavita].

This is one of the benefits of self-hosting: as all my manga are DRM-free files that aren't
contained by some proprietary silo, I can try different solutions until I find the one that works
best _for me_, rather than for somebody else. This is something that Kepano expresses really well in
his blog post [File over app], and more recently on [interoperable.md].

I also recently learned that Panels has a new [store], also available in-app, which sells DRM free
comics.

[Stump]: https://github.com/stumpapp/stump
[Panels]: https://www.panels.app/
[LocalSend]: https://localsend.org/
[OPDS]: https://www.stumpapp.dev/docs/guides/features/opds
[Panels documentation]: https://www.panels.app/opds-client
[Komga]: https://komga.org/
[Kavita]: https://www.kavitareader.com/
[File over app]: https://stephango.com/file-over-app
[interoperable.md]: https://interoperable.md/
[store]: https://www.panels.store/

## Scour Premium

I've been using a service called [Scour] for a while now. Scour lets you pick or even describe your
interests, and it does a fairly good job of finding relevant posts and articles. I get an RSS feed
of my top daily suggestions which collects in [FreshRSS], my preferred RSS aggregator that I
[self-host].

This week I was notified that Scour have finally introduced a paid tier: [Scour Premium]. Whilst
it's probably not for me, I've enjoyed following the developers progress building Scour.

[Scour]: https://scour.ing/
[Scour Premium]: https://scour.ing/premium?from=about
[FreshRSS]: https://freshrss.org/

## Hister Renamed to Nogon

I found out that [Hister] ended up having to [rename to Nogon] due to a trademark complaint!

I don't really know that there's anything that can be done beyond what the ~~Hister~~ Nogon
developers already attempted, but it is a pretty shitty situation. The developers have my sympathy.

I've been using Hister now for a couple of months. I've had to and change all occurrences of Hister
in my self-hosted set up in anticipation of them eventually no longer accepting the old name,
either in redirects for container images or in environment variables. Although the developers assert
that they [will accept the old] `NOGON_*` environment variables for a while yet, but this will be
removed [in a future release].

[Hister]: https://nogon.eu/
[rename to Nogon]: https://nogon.eu/posts/hister-is-now-nogon
[will accept the old]: https://nogon.eu/docs/configuration#environment-variables
[in a future release]: https://nogon.eu/posts/hister-is-now-nogon#existing-configuration-variables-still-work-for-now

## New Humble Bundle Website

[Humble Bundle] have deployed a [new website]. The past couple of weeks have been the first time
I've interacted with this new site, and it has some rather annoying problems, such as:

1. Logging in is [often frustrating], leaving me either waiting for a code that doesn't arrive, or
   several arrive and I have to try them all in turn, hoping I don't get an account lock-out for
   repeated failed log-in attempts.
2. As others have discovered [large libraries] are both missing components and unnavigable.
   Thankfully I download everything from Humble Bundle and archive it as soon as I buy it, so I've
   not been too troubled by this issue. Yet, anyway.

Even more bizarre are the bugs that seem to plague the purchasing of bundles: something that for
many years worked quite well. A [recent bundle] I saw back on Tuesday (8th December) had listed all
tiers as $0:

![HumbleBundle tiers listed for zero dollars](bundle-zero-prices.png)

I can't add any of the options to my shopping cart either:

![Can't add any bundle tiers to the shopping cart](bundle-cant-add-to-cart.png)

Moreover, any "custom amount" I enter appears to only give me six items, rather than the full 23
items:

![Only ever getting six items, no matter the custom amount](bundle-only-six-items.png)

Even with a custom amount, I can't add the bundle to my basket:

![Humble won't even accept a $500k custom bundle](bundle-cant-add-custom-amount.png)

So I guess this bundle is unavailable for now. It's now Sunday, so it's been five days since I saw
these issues. Surely fixing them might be somewhat of a priority? I mean, blocking my ability to
purchase more unnecessary books on AI is probably bad for business. Or are these comics?

![Copy-paste can be problematic for all of us](bundle-might-be-comics.png)

I've had a support ticket open about a previous book bundle for a couple of weeks now. I did get an
"automated message" from them, telling me that the had not forgotten about me.

> This is another automated message to let you know we haven't forgotten you and we're incredibly
> sorry for the delay. We're experiencing a much higher volume of tickets than normal and all of our
> agents are working as quickly as possible to get to your request. Please hang tight and you should
> receive a reply soon.

This was back on the 30th November, which was two weeks ago now. So that's certainly an interesting
SLA that they're offering. Turns out [other people] have had these automated messages rather than
actual replies too.

The support website now says that it's going to take 21 business days on average until the first
response:

![Average expected wait time is 21 days](bundle-21-days.png)

[Humble Bundle]: https://www.humblebundle.com/
[new website]: https://kotaku.com/humble-bundle-vibe-coded-ai-redesign-account-security-password-email-2000756085
[often frustrating]: https://www.reddit.com/r/humblebundles/comments/1xtj3nj/2fa_removed_from_humble_bundle/
[large libraries]: https://www.reddit.com/r/humblebundles/comments/1xtrf9o/redesigned_library_is_unusable_for_ppl_with_many/
[recent bundle]: https://www.humblebundle.com/books/ai-for-builders-by-wiley-bookbundle
[other people]: https://www.reddit.com/r/humblebundles/comments/1xxmp2f/has_anyone_had_replies_to_recent_support_tickets/

# More Self-Hosting

I've been continuing with my gradual shift towards [self-hosting] as much as possible: shifting
things away from as many third-party providers as I can, and moving everything into my own
infrastructure.

## Adding CoreDNS to my Infrastructure

For a while now, I've been using public DNS for all my [self-hosted] services. This basically means
that there are private IP addresses like `192.168.100.2` recorded on public DNS:

```
% resolvectl query -i wlo1 calibre.blakerain.com
git.blakerain.com: 192.168.100.4               -- link: wlo1

-- Information acquired via protocol DNS in 22.3ms.
-- Data is authenticated: no; Data was acquired via local or encrypted transport: no
-- Data from: network
```

I've been meaning to drop all these entries from the public DNS and move over to using [split
horizon] DNS: giving different answers to a DNS query depending on where the request originated.

I've now deployed [CoreDNS] onto one of the servers at home. I've configured [Nebula] on the Apple
devices, and [systemd-resolved](https://wiki.archlinux.org/title/Systemd-resolved) on the Linux
devices to look up anything on the `blakerain.com` domain via the CoreDNS server.

On Linux this mostly means ensuring that `resolved` is told about the DNS server and domain on the
Nebula interface:

```
resolvectl dns nebula1 192.168.100.4
resolvectl domain nebula1 '~blakerain.com'
```

Now when I make a DNS query for something on `blakerain.com`, I get an answer from CoreDNS, which
replies with the address in the VPN address space.

```
% resolvectl query calibre.blakerain.com
calibre.blakerain.com: 192.168.100.4           -- link: nebula1

-- Information acquired via protocol DNS in 53.3ms.
-- Data is authenticated: no; Data was acquired via local or encrypted transport: no
-- Data from: network
```

I've also deployed CoreDNS in the infrastructure for Greylight, and got them all working together
quite nicely. I'll probably write a blog post about this so I don't end up forgetting what I did.

[CoreDNS]: https://coredns.io/
[split horizon]: http://en.wikipedia.org/wiki/Split-horizon_DNS

## Personal Registries with Zot

I've been using DockerHub as my main registry for personal and internal projects for pretty much as
long as I can remember. However I've recently been bitten by forgetting to remember to set a
repository to private when I created it. I have since changed the [default repository privacy] in
DockerHub to ensure all new repositories are private by default --- something I should probably have
done a long time ago.

But this got me thinking: I'm really only paying a Docker subscription (about £98 a year) in order
to have private repositories, and I'm very much in favour these days of changing over to
[self-hosted] solutions.

So after messing around a bit with [Harbour], which required deploying several containers, I settled
on [Zot], which runs as a single binary. Zot can provide authentication through `htaccess`, which
will be useful for [Greylight], but for personal stuff I can just limit access to my [Nebula] VPN.

After deploying Zot, I can now access repositories over the VPN via `registries.blakerain.com` (an
address that is now nicely answered by CoreDNS). I also deployed Zot into the infrastructure for
Greylight, which lets me offer packages publicly via [registry.greylight.systems] and use `htaccess`
to control access.

[default repository privacy]: https://docs.docker.com/docker-hub/settings/#configure-default-repository-privacy
[Harbour]: https://goharbor.io/
[Zot]: https://zotregistry.dev/
[registry.greylight.systems]: https://registry.greylight.systems/

## Removing Old GitHub Repositories

I've not used GitHub for anything other than work for quite a while now. I prefer my self-hosted
[Forgejo] instance, which is available on [git.blakerain.com]. This Forgejo instance also hosts some
Cargo and container [packages], which saves me having to use DockerHub and `ghcr.io`.

To complete the transition away from GitHub (as much as possible, anyway) I've gone through and
deleted all my private repositories and downgraded my plan from GitHub Pro to GitHub Free.

![GitHub downgrade on Boxing Day](github-downgrade.png)

[Forgejo]: https://forgejo.org/
[git.blakerain.com]: https://git.blakerain.com/BlakeRain
[packages]: https://git.blakerain.com/BlakeRain/-/packages
[GitHub]: https://github.com/BlakeRain?tab=repositories

## Deploying Anubis for More Sites

I've [blogged] previously about deploying [Anubis] as a proxy for my personal Forgejo instance to
try and reduce the amount of bot traffic I was receiving. This week I've had to deploy Anubis in
front of several other services:

1. Two more Forgejo instances: one for [Greylight](https://git.greylight.systems) and another for
   [Conduct Insights](https://git.conductinsights.com/), as they're getting quite a bit of
   pummelling now, even though they don't have much that is publicly accessible.
2. My [Linkding] instance, where I share links at [links.blakerain.com](https://links.blakerain.com),
   which was getting indexed far too aggressively.

I've also adjusted the configuration I typically deploy for Anubis to allow requests from VPN
addresses:

```yaml
bots:
  - name: gs-internal-allow
    action: ALLOW
    remote_addresses:
      - 192.168.100.0/24
      - 192.168.120.0/24
  - import: (data)/meta/default-config.yaml
```

[blogged]: /blog/deploying-anubis-for-self-hosted-forgejo
[Anubis]: https://anubis.techaro.lol/
[linkding]: https://linkding.link/

# Links

- [RSS to LinkedIn](https://shkspr.mobi/blog/2026/12/rss-to-linkedin/) --- Terence shares how he
  follows the [POSSE] principals whilst syndicating to LinkedIn of all places.
- [interoperable.md](https://interoperable.md/) --- [Kepano] is calling for other app developers
  to embrace open file formats and protocols to promote real interoperability. I also recommend
  reading his blog post on [file over app].
- [Wax](https://tarides.com/blog/2026-11-26-wax/) --- A Rust-like syntax for writing WebAssembly.
  Interestingly, Wax converts between WAT, WASM, and Wax in both directions, preserving comments
  between WAT and Wax. I've worked extensively with WebAssembly, so I look forward to experimenting
  with Wax as an alternative to hand-rolling WAT in the more low-level parts of a project.
- [Lakes are syncing up globally](https://www.404media.co/lakes-are-bizarrely-syncing-up-globally-and-scientists-are-worried/)
  --- This is some news that I have a hard time understanding, but it sounds worrying.
- [No Signs of AI Payoff Outside the Tech Sector](https://www.apollo.com/wealth/insights-news/insights/daily-spark/no-signs-of-ai-payoff-outside-the-tech-sector)
  --- Apollo research have found that there's no real sign of any pay-off for all the investment
  into AI in corporate America.
- [Abolish Lock Poisoning](https://lucumr.pocoo.org/2026/11/25/poisoning/) --- Armin lays out his
  argument against the [poisoning](https://doc.rust-lang.org/nightly/std/sync/struct.Mutex.html#poisoning)
  of mutexes in Rust.
- [Rumors Will Metastasize](https://soatok.blog/2026/12/02/rumors-will-metastasize/) --- Soatok
  weighs in on the recent crypto rumours that have been causing all manner of upset and concern.
- [Migrating OpenSSH to Post-Quantum Cryptography](https://thedorkweb.bearblog.dev/migrating-openssh-to-post-quantum-cryptography/)
  --- Provides clear instructions on how to migrate OpenSSH if you're worried about ECC/RSA.
- [Why I can't sell you a €1 email inbox](https://www.jannis.io/why-i-cant-sell-you-a-eur1-email-inbox/)
  --- Jannis discusses some of the annoying legislation in the EU that makes it difficult to provide
  communication services without excessive compliance.
- [The need for at least a third option](https://blog.ovalerio.net/archives/3359) --- Gonçalo
  discusses the need for a third option alongside iOS and Android. I'd _love_ a good Linux phone,
  but I'm not sure my bank would.
- [I tried out Minecraft modding](https://purplesyringa.moe/blog/i-tried-out-minecraft-modding/)
  --- Alisa writes about her recent experiences modding Minecraft. As someone that has been modding
  Minecraft for quite a while now, it's always interesting to read about other peoples experiences
  getting into Minecraft modding.

[POSSE]: https://indieweb.org/POSSE
[Kepano]: https://stephango.com/

---

[self-host]: /hosting
[self-hosted]: /hosting
[self-hosting]: /hosting
[Nebula]: https://nebula.defined.net/docs/
[Greylight]: https://greylight.systems/
