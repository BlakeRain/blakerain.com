---
title: Using CoreDNS over Nebula
date: 2026-12-14T16:25:00
tags:
  - linux
  - nebula
  - networking
  - vpn
coverImage:
  author: Blake Rain
---

I [self-host] quite a lot of different services, and some of them are only for my own use, and as
such are not publicly accessible. Instead these services can be accessed over a [Nebula] VPN, which
is a rather nice mesh network from [Defined Networking].

For a while now, I've been using public DNS for all my internal services. This means that the public
DNS includes entries like `paperless.blakerain.com`, which was an `A` record that pointed to a
private IP address.

I've been meaning to move away from using public DNS for internal records, and host my own DNS
server(s) that are accessible only over the VPN, allowing for [split-horizon] DNS.

<!--more-->

The services that I run are mostly distributed over two servers that run in my home:

1. A [Dell PowerEdge R430] with two Intel Xeon E5-2620s, 24GiB of RAM. This server has six disks in
   a [RAID5] configuration, giving about 9.10 TiB of storage.
2. A [Raspberry Pi 5 model B] with 8 GiB of RAM. This has two 2 [TiB NVMe SSDs] accessible over the
   Pi's PCI using an [NVMe Base Duo] in a [RAID0] configuration, giving 3.64 TiB of quite fast
   storage.

The Raspberry Pi, given the hostname `pink`, being a rather under-powered machine, doesn't really
run much. It mostly exists as a server for [Syncthing] and [NFS], serving files quite quickly from
its NVMe storage. It also has the fastest backup cadence of all devices, hence why I'm so relaxed
about using RAID0 on this device: a disk failure represents little risk.

The Dell server, given the hostname `blue`, is quite a bit more powerful than the Raspberry Pi, and
has quote a lot more storage. Whilst the storage is a lot slower, most of the data stored on it is
for archiving and infrequent access. Data that is accessed semi-frequently is typically streamed.
This server is used to run almost all my personal services.

I also run a whole load of "cloud" services that are provided for friends and family, and other
businesses. These are all now under the business [Greylight Systems], which maintains various VPSs
(distributed over [Akamai] and [Hetzner]), DNS and CDNs from [Bunny], and resources on [AWS]. It
also maintains all the backup infrastructure (mostly distributed over AWS [S3], Hetzner
[StorageBox], and [Rsync.net]). I only mention this for context, as there is some overlap between my
own infrastructure and that of Greylight, and the [CoreDNS] installations also intersect.

Most of the services that I run on `blue` are accessible via the Nebula VPN. My home VPN uses the
subnet `192.168.100.0/24`, and every node on the Nebula network is assigned an IP in that range
(there's no DHCP). The `blue` server is assigned the IP `192.168.100.4`, and `pink` is
`192.168.100.3`.

# Caddy and TLS over the VPN

In order to access a service, like [Nextcloud], I visit `https://nextcloud.blakerain.com` in my
browser, which does a DNS lookup and gets back the private address `192.168.100.4`. It opens a TLS
connection to that address, which is answered by Caddy, which acts as the gateway, forwarding the
request to the [Nextcloud AIO] container.

This might beg the question: now does TLS work with services hidden behind a VPN in this way.

To issue a TLS certificate for `nextcloud.blakerain.com`, Caddy uses the [Bunny.net module] which
contains a DNS provider that lets Caddy manage DNS records on [Bunny DNS]. Because Caddy doesn't
come with this module by default, I need to use a `Dockerfile` to build a Caddy image just for use
on `blue`:

```dockerfile
FROM caddy:builder AS builder
RUN xcaddy build \
	--with github.com/caddy-dns/bunny@v1.2.0

FROM caddy:latest
COPY --from=builder /usr/bin/caddy /usr/bin/caddy
```

This `Dockerfile` [extends Caddy] by using [xcaddy] to build a new Caddy binary including the Bunny
module. I then use this `Dockerfile` to build the Docker image that is deployed to `blue`:

```hcl
resource "docker_image" "caddy" {
  # Build this container on the target (blue) rather than locally.
  provider = docker.target
  name     = "caddy"

  build {
    context  = abspath(path.module)
    platform = "linux/amd64"
  }
}
```

This image is then used when creating the Caddy container.

{% from "macros/callout.html" import callout %}
{% call callout("note", title="Why build on the target?") %}
Most images are built locally (or via CI) and then the target pulls the image from a container
registry (for me this is [Zod]). However Zod requires a front-end HTTPS server, which is Caddy. So
Caddy can't be served from a registry via itself... if that makes sense.
{% endcall %}

The Caddy configuration for `nextcloud.blakerain.com` specifies the `buddy` provider in the [TLS
settings] for the domain. Here's the portion of the `Caddyfile` for Nextcloud:

```caddyfile
nextcloud.blakerain.com {
  tls {
    dns bunny {env.BUNNY_API_KEY}
  }

  reverse_proxy localhost:{$NEXTCLOUD_EXTERNAL_PORT}
}
```

The `BUNNY_API_KEY` is provided as an environment variable to the container, which Terraform
extracts from a [SOPS] file. Using the `dns` directive enables the ACME [DNS challenge], where a
specific `TXT` record is looked up. Caddy uses the Bunny DNS API to create that `TXT` record and,
once the challenge has completed, remove it. The advantage of this challenge is that it does not
require any open ports, or even for the Caddy server to be publicly accessible. This is the approach
that I use for most of my Caddy deployments.

# CoreDNS over Nebula

The next challenge is ensuring that when a machine that is connected to the Nebula VPN performs a
DNS query for `nextcloud.blakerain.com` it gets the VPN address `192.168.100.4`. Without using
public DNS, I need a different service to answer these DNS queries.

To do this I use [CoreDNS], which I deploy on the Dell server. CoreDNS is configured to answer for
the `blakerain.com` domain with a series of private addresses and, if non of those addresses match,
it forwards the query to an upstream DNS server:

```
blakerain.com:53 {
  // Bind to the Nebula address only.
  bind ${bind_address}
  errors
  log

  // Try and answer with the private hosts
  hosts /private.hosts {
    fallthrough
  }

  // Forward to upstream DNS servers
  forward . ${upstream} {
    max_concurrent 1000
  }

  // Keep replies in a cache for 30 seconds
  cache 30
}
```

Just in case there are machines sending all their DNS to CoreDNS, rather than only specific domains,
I added another clause to the CoreDNS configuration that just forwards the requests to the upstream
DNS servers:

```
.:53 {
  bind ${bind_address}
  errors

  forward . ${upstream} {
    max_concurrent 1000
  }

  cache 30
}
```

These configuration fragments are templates, which I render from Terraform:

```hcl
variable "nebula_ip" {
  description = "Nebula IP address for the server; CoreDNS binds only to this address"
  type        = string
  default     = "192.168.100.4"
}

variable "upstream_resolvers" {
  description = "Resolvers used for names that CoreDNS does not serve"
  type        = list(string)
  default     = ["1.1.1.1", "9.9.9.9"]
}

variable "private_names" {
  description = "Names under blakerain.com that resolve to the Nebula IP"
  type        = list(string)
  default = [
    "nextcloud.blakerain.com",
    # ...
  ]
}

locals {
  # Render the template configuration for CoreDNS
  corefile = templatefile("${path.module}/Corefile.tftpl", {
    bind_address = var.nebula_ip
    upstreams    = join(" ", var.upstream_resolvers)
  })

  # Create the lines in the list of private addresses
  private_hosts = join("\n", [
    for name in var.private_names : "${var.nebula_ip} ${name}"
  ])
}
```

These two locals: `corefile` and `private_hosts` are then uploaded to the CoreDNS container. The
container also runs with host networking:

```hcl
resource "docker_image" "coredns" {
  provider     = docker.target
  name         = "coredns/coredns:1.15.0"
  keep_locally = false
}

resource "docker_container" "coredns" {
  provider     = docker.target
  name         = "coredns"
  image        = docker_image.coredns.image_id
  network_mode = "host"
  restart      = "unless-stopped"

  user         = "0"
  memory       = 128
  memory_swap  = 256

  command      = ["-conf", "/Corefile"]

  upload {
    file    = "/Corefile"
    content = local.corefile
  }

  upload {
    file    = "/private.hosts"
    content = local.private_hosts
  }
}
```

Once CoreDNS is deployed and running on `blue`, I can begin configuring machines that are on the
Nebula VPN to use the DNS server on `blue` as their DNS for the `blakerain.com` domain. With a
recent release of Nebula, there are two ways to achieve this, but I'll start with configuring Linux.

## Configuring DNS on Linux

All my Linux machines use [systemd-resolved], which is a [systemd] service which provides name
resolution over DBus.

{% call callout("note") %}
Software that still relies on reading `/etc/resolv.conf` can be supported by ensuring that
`/etc/resolv.conf` is a link to the `systemd-resolved` stub file at
`/var/run/systemd/resolve/stub-resolv.conf`. You can create a symlink for this file:

```bash
ln -sf /run/systemd/resolve/stub-resolv.conf /etc/resolv.conf
```
{% endcall %}

To tell `resolved` to use the CoreDNS server over the Nebula VPN connection I needed to first set
the DNS server for the Nebula interface (called `nebula1`):

```
resolvectl dns nebula1 192.168.100.4
```

I then need to set the search domain `blakerain.com` on that interface:

```
resolvectl domain nebula1 '~blakerain.com'
```

I can then check that queries of the domain `blakerain.com` are going via the `nebula1` interface,
and the responses are reasonable:

```
% resolvectl query nextcloud.blakerain.com
nextcloud.blakerain.com: 192.168.100.4         -- link: nebula1

-- Information acquired via protocol DNS in 5.2ms.
-- Data is authenticated: no; Data was acquired via local or encrypted transport: no
-- Data from: network

% resolvectl query git.blakerain.com
git.blakerain.com: 85.10.205.2                 -- link: nebula1

-- Information acquired via protocol DNS in 42.4ms.
-- Data is authenticated: no; Data was acquired via local or encrypted transport: no
-- Data from: network
```

I can then check the logs for the CoreDNS container on the `blue` server to make sure that it was
actually responsible for these replies:

```
blake@grey main blakerain.com % docker --context blue logs --since 5m coredns
[INFO] 192.168.100.13:56587 - 50782 "AAAA IN nextcloud.blakerain.com. udp 52 false 1272" NOERROR qr,aa,rd 41 0.000193171s
[INFO] 192.168.100.13:47030 - 65360 "A IN nextcloud.blakerain.com. udp 52 false 1272" NOERROR qr,aa,rd 80 0.00010727s
[INFO] 192.168.100.13:48308 - 61418 "AAAA IN git.blakerain.com. udp 46 false 1272" NOERROR qr,rd,ra 118 0.020831999s
[INFO] 192.168.100.13:35798 - 1539 "A IN git.blakerain.com. udp 46 false 1272" NOERROR qr,rd,ra 68 0.037138462s
```

I can see here the two requests from `192.168.100.13` (the IP address of this Linux machine on the
Nebula network) for the two domains I queried, which suggests that CoreDNS is working properly.

### Network Manager Dispatcher

Because my machines use [NetworkManager], and the Nebula VPN is not always connected, I want to
issues those `resolvectl` commands every time the Nebula interface comes up. The interface is not
managed by Network Manager itself, but it does adopt it, so we can still add a dispatcher script.

I add this script as `/etc/NetworkManager/dispatcher.d/90-nebula-dns`:

```bash
#!/bin/sh

# Make sure  this is the `nebula1` interface
[ "$1" = "nebula1" ] || exit 0
# Make sure that the interface is up
[ "$2" = "up" ] || exit 0

# Set the DNS server and search domain for this interface.
resolvectl dns "$1" 192.168.100.4
resolvectl domain "$1" '~blakerain.com'
```

I also configure Network Manager to use `systemd-resolved` by creating a configuration file
`/etc/NetworkManager//conf.d/90-dns.conf` with the following contents:

```
[main]
dns=systemd-resolved
```

I can test that this all works by restarting the Nebula interface:

```
systemctl restart nebula.service
```

I can then check the [systemd journal] to see if NetworkManager noticed that the Nebula interface
has come back up (I cut some parts from these log lines, as they're getting very long):

```
% journalctl -eu NetworkManager.service
Dec 15 16:28:54 device (nebula1): state change: activated -> unmanaged (reason 'unmanaged', managed-type: 'removed')
Dec 15 16:28:54 manager: (nebula1): new Tun device (/org/freedesktop/NetworkManager/Devices/19)
Dec 15 16:28:54 device (nebula1): state change: unmanaged -> unavailable (reason 'connection-assumed', managed-type: 'external')
Dec 15 16:28:54 device (nebula1): state change: unavailable -> disconnected (reason 'connection-assumed', managed-type: 'external')
Dec 15 16:28:54 device (nebula1): Activation: starting connection 'nebula1' (447187d9-6a2d-441a-8f3e-2c4b434d7ef2)
Dec 15 16:28:54 device (nebula1): state change: disconnected -> prepare (reason 'none', managed-type: 'external')
Dec 15 16:28:54 device (nebula1): state change: prepare -> config (reason 'none', managed-type: 'external')
Dec 15 16:28:54 device (nebula1): state change: config -> ip-config (reason 'none', managed-type: 'external')
Dec 15 16:28:54 device (nebula1): state change: ip-config -> ip-check (reason 'none', managed-type: 'external')
Dec 15 16:28:54 device (nebula1): state change: ip-check -> secondaries (reason 'none', managed-type: 'external')
Dec 15 16:28:54 device (nebula1): state change: secondaries -> activated (reason 'none', managed-type: 'external')
Dec 15 16:28:54 device (nebula1): Activation: successful, device activated.

```

Doing the same for `systemd-resolved.service` I can see that the DNS server and search domain were
set too:

```
Dec 15 12:44:06 grey systemd-resolved[302]: wlo1: Bus client set default route setting: no
Dec 15 12:44:06 grey systemd-resolved[302]: wlo1: Bus client reset DNS server list.
Dec 15 16:06:20 grey systemd-resolved[302]: Clock change detected. Flushing caches.
Dec 15 16:06:21 grey systemd-resolved[302]: Closing all remaining TCP connections.
Dec 15 16:06:21 grey systemd-resolved[302]: Resetting learnt feature levels on all servers.
Dec 15 16:06:24 grey systemd-resolved[302]: wlo1: Bus client set default route setting: yes
Dec 15 16:06:24 grey systemd-resolved[302]: wlo1: Bus client set DNS server list to: 8.8.8.8, 8.8.4.4
Dec 15 16:06:30 grey systemd-resolved[302]: Using degraded feature set UDP instead of UDP+EDNS0 for DNS server 192.168.100.4.
Dec 15 16:28:54 grey systemd-resolved[302]: nebula1: Bus client set DNS server list to: 192.168.100.4
Dec 15 16:28:54 grey systemd-resolved[302]: nebula1: Bus client set search domain list to: ~blakerain.com
```

## Configuring DNS on Non-Linux Machines

On macOS and Windows, Nebula has a [dns configuration] section that handles configuring the hosts
resolver to send DNS lookups to nameservers over the Nebula network. I used this when configuring
the macOS devices, with the following addition to their configuration:

```yaml
dns:
  enabled: true
  nameservers:
    - 192.168.100.4
  match_domains:
    - blakerain.com
```

On iOS and iPadOS the Nebula apps let me make the same changes, albeit through the UI instead of a
configuration file.

If you use this setting on Linux, it'll have no effect and Nebula will report the following warning:

```
nebula[149806]: level=WARN msg="host DNS configuration is not supported on this host; leaving host DNS unmanaged" subsystem=host_dns identity=nebula reason="dnsconfig Set (noop): backend applies no DNS configuration"
```

# Extending to Greylight

I also run a CoreDNS instance on a server that's part of Greylight Systems, and it is also a member
of my home Nebula network. This instance handles the `greylight.systems` domain, very similarly to
how the CoreDNS instance defined above handles the `blakerain.com` domain.

I wanted to link the two together: a query for `something.greylight.systems` from my PC will be sent
to the CoreDNS running on the Dell server at home, jut like it does for anything on `blakerain.com`.
The CoreDNS server will then forward the qyert to the CoreDNS server in the Greylight
infrastructure, which will either respond with a corresponding private address or forward it to an
upstream DNS server.

To do this, I first changed the CoreDNS configuration template for `blue` to include a stanza for
`greylight.systems`:

```
greylight.systems:53 {
  # Bind to the same Nebula address as before
  bind ${bind_address}
  errors
  log

  # Forward requests to the Greylight upstreams
  forward . ${greylight_upstreams} {
    policy sequential
    failover SERVFAIL REFUSED
    max_concurrent 1000
  }

  cache 30 {
    serve_stale 1h
    servfail 5s
  }
}
```

The `greylight_upstreams` variable is defined as the address of the Greylight systems resolver
(CoredNS running on `192.168.100.1`) along with the normal upstream resolvers. This is defined with
a new variable `greylight_resolvers` that lists the CoreDNS instances serving `greylight.systems`.


```hcl
variable "greylight_resolvers" {
  description = "CoreDNS instances serving greylight.systems, reached over Nebula"
  type        = list(string)
  default     = ["192.168.100.1:53"]
}
```

These are then combined in the rendering of the corefile:

```
locals {
  # Render the template configuration for CoreDNS
  corefile = templatefile("${path.module}/Corefile.tftpl", {
    bind_address        = var.nebula_ip
    upstreams           = join(" ", var.upstream_resolvers)
    greylight_upstreams = join(" ", concat(var.greylight_resolvers, var.upstream_resolvers))
  })

  # Create the lines in the list of private addresses
  private_hosts = join("\n", [
    for name in var.private_names : "${var.nebula_ip} ${name}"
  ])
}
```

The `greylight_upstreams` also includes the normal `upstream_resolvers` following the CoreDNS
instance(s) specifically serving `greylight.systems`. This allows the query to _failover_ to
subsequent upstreams, trying each one sequentially.

For example, if I stop the CoreDNS instance on `192.168.100.1`, making a query for
`something.greylight.systems` will visit the local CoreDNS server running on `blue`, which will try
and connect to `192.168.100.1` and, failing that, move on to the `upstream_resolvers`: `1.1.1.1` and
then `9.9.9.9`.

This is quite handy, as there are records in the public DNS under `greylight.systems` that I need,
even if there are problems with the CoreDNS server in the Greylight infrastructure.

# Conclusion

This probably took a couple of hours to get up and going, both at home and in the Greylight
infrastructure. The main difficulty was understanding the [CoreDNS configuration], most of which was
focussed on the configuration for the [forward plugin].


[self-host]: /hosting
[Nebula]: https://nebula.defined.net/docs/
[Defined Networking]: https://www.defined.net/
[split-horizon]: https://en.wikipedia.org/wiki/Split-horizon_DNS
[Dell PowerEdge R430]: https://www.dell.com/support/product-details/en-gb/product/poweredge-r430/overview
[RAID5]: https://en.wikipedia.org/wiki/Standard_RAID_levels#RAID_5
[Raspberry Pi 5 model B]: https://shop.pimoroni.com/products/raspberry-pi-5
[TiB NVMe SSDs]: https://www.samsung.com/uk/memory-storage/nvme-ssd/970-evo-plus-nvme-m-2-ssd-1tb-mz-v7s1t0bw/
[NVMe Base Duo]: https://shop.pimoroni.com/products/nvme-base-duo-for-raspberry-pi-5
[RAID0]: https://en.wikipedia.org/wiki/Standard_RAID_levels#RAID_0
[Syncthing]: https://syncthing.net/
[NFS]: https://en.wikipedia.org/wiki/Network_File_System
[Greylight Systems]: https://greylight.systems
[Akamai]: https://www.linode.com/
[Hetzner]: https://www.hetzner.com/dedicated-rootserver/
[Bunny]: https://bunny.net/
[AWS]: https://aws.amazon.com/
[S3]: https://aws.amazon.com/s3/?nc2=h_prod_st_s3
[StorageBox]: https://www.hetzner.com/storage/storage-box/
[Rsync.net]: https://rsync.net/
[Nextcloud]: https://nextcloud.com/
[Nextcloud AIO]: https://github.com/nextcloud/all-in-one
[Bunny.net module]: https://github.com/caddy-dns/bunny/tree/main
[Bunny DNS]: https://bunny.net/dns/
[extends Caddy]: https://caddyserver.com/docs/extending-caddy
[xcaddy]: https://github.com/caddyserver/xcaddy
[Zod]: https://zod.dev/
[TLS settings]: https://caddyserver.com/docs/caddyfile/directives/tls
[SOPS]: https://getsops.io/
[DNS challenge]: https://caddyserver.com/docs/automatic-https#dns-challenge
[CoreDNS]: https://coredns.io/
[systemd-resolved]: https://wiki.archlinux.org/title/Systemd-resolved
[systemd]: https://wiki.archlinux.org/title/Systemd
[NetworkManager]: https://wiki.archlinux.org/title/NetworkManager
[systemd journal]: https://wiki.archlinux.org/title/Systemd/Journal
[dns configuration]: https://nebula.defined.net/docs/config/dns/
[CoreDNS configuration]: https://coredns.io/manual/toc/#configuration
[forward plugin]: https://coredns.io/plugins/forward/
