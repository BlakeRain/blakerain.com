---
date: 2026-12-21T19:22:00
summary: More music-related self-hosting and a new podcast
coverImage:
  author: Blake Rain
---

I don't actually believe it... I've managed a contiguous week note 😮

The cover image for this weeknote was taken back in October this year at the amazing [Urban Jungle]
in Norwich. This place is such a lovely gem hidden in the midst of Costessey.

{% from "macros/gallery.html" import gallery %}
{{ gallery("urban-jungle") }}

[Urban Jungle]: https://www.urbanjungle.uk.com/

# 🎧 New Podcast: The Register Kettle

Somehow I've missed that [El Reg] have a podcast called [Register Kettle]. I've no idea how I missed
this. The RSS feed I use is below, as I can't find the RSS feed on their site 🫠

```
https://api.riverside.fm/hosting/VX0yAwLL.rss
```

This gives me another 18 hours of podcast for me to catch up on, which is awesome. I've been having
great fun tracking all my listening in [audiobookshelf] since I moved all my podcasts there and into
their own library:

{% from "macros/figure.html" import figure %}
{{ figure(
    "audiobookshelf-podcasts-progress.png",
    enlarge=true,
    width=490,
    caption="Listening Progress for Podcasts in Audiobookshelf"
) }}

[El Reg]: https://www.theregister.com/
[Register Kettle]: https://www.theregister.com/tag/kettle
[audiobookshelf]: https://audiobookshelf.org/

# 🎶 Changes to Last.fm

I [learned from Cory] Dransfeldt back in November that [Last.fm API keys will need a pro]
subscription to keep working from the 1st of December. Later on I found out that Last.fm have
[changed their mind], and will let API keys keep sending scrobbles _without_ a pro subscription. I
find it hard to be angry at them, given that they're struggling under a load of scraping, which
quickly becomes a sustained DDoS these days.

I don't know. I think it's probably time to move away from Last.fm towards something self-hosted: I
only really care about tracking my music for myself, rather than letting other people see what I
listen to. I'll keep sending to Last.fm while they still support it, but I need something that I can
self host.

{% from "macros/callout.html" import callout %}
{% call callout("note") %}
I'm [BlakeRain](https://www.last.fm/user/BlakeRain) on Last.fm,
if anybody cares at all to see what I listen to.
{% endcall %}

I decided to go with [Koito], which provides the kind of functionality that I need. I also
considered [music-tracker] from James, but I figured I've give Koito a go first.

To configure Navidrome to start sending ListenBrainz reports to Koito, I set the
`ND_LISTENBRAINZ_BASEURL` environment variable to the address of the Koito container. I then fetched
the API key from the Koito interface and added it to Navidrome in the modal that presented itself
when I activated _Scrobble to ListenBrainz_, in the interface.

![Scrobble Destinations in Navidrome](navidrome-scrobble-destinations.png)

Once I'd got Koito and Navidrome wired up, listening to a bit of [Danheim] on my phone started to
populate in Koito:

{{ figure(
    "koito-scrobble.png",
    enlarge=true,
    width=500,
    caption="Koito Capturing my Listening"
) }}

# ⛓️‍💥 Links

Here's some links to articles that I found quite interesting this week:

- [Fixing the World Without Being a Buzzkill] by Cory Doctorow
- [Why We Chose Godot] from Dead Drop Games
- [UK Prime Ministers Plan for Britain] will treat AI as foundational to the economy. Which is just
  embarrassing to read. "_The Plan will set out how Britain will pioneer Trusted AI at home_", ugh.
- [Condemn Alpöge and Anthropic’s Anti-Scientific Behavior] by Álvaro Lozano-Robledo, a professor at
  the University of Connecticut, highlights to me why the tactics being employed by Anthropic and
  their peers are really quite regrettable.
- [Your Family Should Have a Shared Two-Factor Authentication Code] by Terence Eden came up again on
  Mastodon, reminding me that I really should get around to doing this. Mother is visiting for
  Christmas, so maybe I can see if she'll be up for it.
- [The Boring Internet] by Terry Godier was fun to read: "_The internet you grew up on isn't dying.
  A commercial veneer glued on top of it is._" Well said.

[learned from Cory]: https://www.coryd.dev/posts/2026/what-to-do-now-that-lastfm-is-going-to-charge-for-api-access
[last.fm API keys will need a pro]: https://support.last.fm/t/api-keys-will-require-pro-from-1st-december/121030
[changed their mind]: https://support.last.fm/t/api-update-pro-will-not-be-required-to-use-scrobbling-methods/121188
[koito]: https://koito.io/
[music-tracker]: https://source.tube/semaj/music-tracker.git
[Danheim]: https://danheim.bandcamp.com/album/skapanir

[Fixing the World Without Being a Buzzkill]: https://pluralistic.net/2026/12/15/hoa/
[Why we Chose Godot]: https://deaddropgame.com/devlog/why-we-chose-godot
[UK Prime Ministers Plan for Britain]: https://www.gov.uk/government/news/prime-minister-plan-for-britain-will-treat-ai-as-foundational-to-the-economy
[Condemn Alpöge and Anthropic’s anti-scientific behavior]: https://proofsandprompts.com/2026/12/16/condemn-alpoge-and-anthropics-anti-scientific-behavior/
[Your Family Should Have a Shared Two-Factor Authentication Code]: https://shkspr.mobi/blog/2026/11/your-family-should-have-a-shared-two-factor-authentication-code/
[The Boring Internet]: https://www.terrygodier.com/the-boring-internet
