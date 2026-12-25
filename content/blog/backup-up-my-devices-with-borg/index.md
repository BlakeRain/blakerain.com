---
title: Backing Up my Devices with Borg
date: 2026-12-22T18:33:00
tags:
  - borg
  - linux
---

{% from "macros/callout.html" import callout %}

Every now and then the topic of backups comes up in conversation. Typically this leads to
discussions around how best to run backups, where to store them, how frequently they should be
taken, and so on.

For a while now I've been meaning to write up a post about how I do my backups, where I keep them,
and how I ensure that they're kept current and can be used to restore data and services when I need
them.

<!--more-->

# What I'm Backup Up

I think the first thing to touch on is _what_ I'm backup up, where it all comes from, and the size
of it. Most of my data hoarding is in a handful of areas:

- DRM-free versions of audiobooks, ebooks, and comics/manga (these are all getting harder to buy).
- Rips of my Blu-Ray and DVD collection.
- YouTube videos that I want to keep for prosperity.
- Almost all the episodes of every podcast I listen to.
- A fair number of game development and Blender assets.

This data is mostly stored at home, on two devices:

1. A [Raspberry Pi] with around 2TiB of storage (called `pink`), and
2. A Dell server with around 10TiB of storage (called `blue`).

I also have a number of services that I host on various machines under [Greylight Systems], which
are used by various parties. These services include code forges, NextCloud instances, email, and so
on. The largest data use amongst these services goes to the [Forgejo] instances, the largest of
which is [my own].

Doing a quick scan of all the Docker volumes and storage across various machines and VPS instances
--- I highly recommend [dust] to help with this --- I get around 2.4 TiB of data actively being
available that needs backing up.

{#

| Server    | Data Repository                 |          Size |
| --------- | ------------------------------- | ------------: |
| `pink`    | Game development assets         |       361 GiB |
|           | Original eBook storage          |       359 GiB |
|           | Blender files and assets        |        87 GiB |
|           | Archived data and documents     |        12 GiB |
|           | Syncthing file share            |         6 GiB |
|           | Papers and annotations (Zotero) |         4 GiB |
|           |                                 |   **829 GiB** |
| `blue`    | Podcasts                        |       402 GiB |
|           | Manga and comics                |       396 GiB |
|           | Jellyfin                        |       222 GiB |
|           | YouTube archive                 |       192 GiB |
|           | eBooks                          |        81 GiB |
|           | Audiobooks                      |        62 GiB |
|           | Music                           |        56 GiB |
|           | Photos                          |        17 GiB |
|           | Misc.                           |        14 GiB |
|           |                                 | **1,442 GiB** |
| Greylight | Forgejo instances               |        60 GiB |
|           | Nextcloud                       |         4 GiB |
|           | Email                           |         2 GiB |
|           |                                 |    **68 GiB** |

As you can see, nearly 60% of the data is just that stored on `blue`, followed by `pink` at around
34%, with the remaining 5% being the data that Greylight hosts.
#}

I also keep backups of various machines and file shares, like my desktop PC, my self-hosted
[Parcel] instance, my [Obsidian] vault, our Minecraft server, and so on.

# Backup Granularity (Retention Plan)

I need to keep backups of all this data, and I need snapshots at various levels of granularity: with
more recent snapshots available with greater frequency than older ones.

**What do I mean by a retention plan?** This refers to the schedule that controls the amount of time
between each snapshot, how long I keep those snapshots, and when to discard older snapshots to save
on space. It is important to have snapshots happening frequently. If I accidentally delete a file
that I only created a couple of hours ago, I might not be able to recover it from a backup if that
backup was only performed daily: the last backup likely won't have captured the file yet.

My retention plan is the same over all repositories, which makes my life a bit easier to manage. The
table below shows the granularity of the snapshots and how many of them I keep.

| Granularity | Count | Description                                       |
| ----------- | ----: | ------------------------------------------------- |
| Hourly      | 48    | Taken on the hour, or as close to it as possible. |
| Daily       | 28    | The last snapshot taken that day.                 |
| Weekly      | 26    | The last snapshot taken that week.                |
| Monthly     | 12    | The last snapshot taken that month.               |
| Yearly      | 20    | The last snapshot taken in that year.             |

This means that a snapshot of the data is taken every hour, as close to on the hour
as possible. I then keep the latest 48 of these hourly backups. Once past 48 hours, I only keep the
last backup of each day, and I keep the last 28 of these. As we go further back in time, we
eventually fall into the weekly and monthly retention.

{% call callout("info", title="Weekly and Monthly Overlap") %}
The weekly and monthly granularities are likely to overlap: `weekly` preserves the last snapshot
taken that _week_ (e.g. midnight on Sunday), whilst `monthly` preserves the last snapshot of the
month (e.g. midnight on the 31st of December).
{% endcall %}

{#
If we look at these snapshots in a table, we can see how these nicely fit together, with the
granularity being very high close the current time, and growing coarser as we move further into the
past.

| Backup Date | Backup Time | Granularity | Index | Notes                                     |
| ----------- | ----------- | ----------- | ----- | ----------------------------------------- |
| 2026-12-21  | 11:00       | hourly      | 1     | Last hourly backup                        |
| 2026-12-21  | 10:00       | hourly      | 2     | Previous hourly backup                    |
| ...         | ...         | ...         |       | (more hourly backups)                     |
| 2026-12-19  | 12:00       | hourly      | 48    | Last hourly backup (48 hours in the past) |
| 2026-12-18  | 23:00       | daily       | 1     | The last hourly backup of 2026-12-18      |
| 2026-12-17  | 23:00       | daily       | 2     | The last hourly backup of 2026-12-17      |
| ...         | ...         | ...         |       | (more daily backups)                      |
| 2026-11-21  | 23:00       | daily       | 28    | Last daily backup (28 days in the past)   |
| 2026-11-15  | 23:00       | weekly      | 1     | The last daily backup of this week        |
| ...         | ...         | ...         |       | (more weekly backups)                     |
| 2026-10-31  | 23:00       | monthly     | 1     | The last backup of October                |
| ...         | ...         | ...         |       | (more weekly backups)                     |
| 2026-09-30  | 23:00       | monthly     | 2     | The last backup of September              |
#}

To maintain this granularity, every device performs two actions at two specific times:

- **Every Hour** --- Take a snapshot of the current state of the subject data.
- **End of Day** --- Prune the snapshots according to the retention plan.

The daily task of pruning unnecessary snapshots essentially applies the retention plan to the set of
snapshots and, if a snapshot is found to be unnecessary, it is removed.

# Backups with Borg

I do all my backups using [Borg] --- a backup tool that performs de-duplication, compression, and
encryption. It has a lot of rather useful features:

- Borg supports remote repositories, which it connects to over SSH.
- It de-duplicates file contents in small chunks, so incremental backups can be _very_ small.
- It runs very fast: using a local cache of the chunk index makes small incremental backups very
  quick indeed.
- You can search within backups, and even mount backups over a remote connection. This is _very_
  useful when you want to restore, for example, the mailbox of a particular user that keeps using
  Outlook to delete his inbox (you know who you are).
- Repo-key encryption with a passphrase provides a fairly good amount of security, with encryption
  happening on the client.

Borg breaks all files up into [chunks], and stores a dictionary of these chunks. When taking a new
snapshot, only the chunks in the files that have changed are stored. This approach to incremental
backup is remarkably efficient, even for binary files. Changing a small part of a very large binary
file only stores the chunk containing that part, not the entire file.

I won't belabour with how to set up and use Borg: that's what the excellent [quick start] guide is
for, but I will go over some of how I use Borg to maintain backups across various systems.

[chunks]: https://borgbackup.readthedocs.io/en/stable/internals/data-structures.html#chunker-details

## Backup Locations

My backup repositories are typically distributed over three locations:

1. A directory in the RAID array on `blue`. This used to also be backed up to tape, but it got too
   big for my tape drive.
2. A [StorageBox] from [Hetzner], with SSH access enabled. Each device that targets the StorageBox
   has its own SSH key. StorageBox has its own daily [snapshots](https://docs.hetzner.com/storage/storage-box/snapshots/).
3. [Rsync.net], which are one of the old guard from twenty-odd years ago. This also has its own
   daily [ZFS snapshots](https://www.rsync.net/resources/howto/snapshots.html).

Note the snapshots provided by Hetzner and rsync.net are really just point-in-time deltas stored on
the same media and in the same account as the data being snapshot, taking up storage space. Both
Hetzner and Rsync effectively expose a `.zfs/` directory that contains these snapshots. These are
not off-site backups of the data stored by these providers, but rather a useful hedge against
repository corruption or ransomeware by providing immutable point-in-time snapshots.

The storage used at each locations differs somewhat, but not by much --- they're all using about 3.5
TiB. Most of this difference seems to be due to missing snapshots.

The Internet is by no means perfect, relying on best effort routing. So, inevitably, there are times
when one or more of the machines I manage cannot reach one or more of the backup locations. Whilst
quite rare, when this happens the snapshot being taken will be missing from the unreachable
locations. This is, of course, one of the reasons to have more than one independent backup location.
Whilst this is fine for the most part --- at least snapshots are still being captured somewhere ---
it does need to be taken into account whilst auditing and restoring data.

## Backup Script

I use a simple Bash script to handle the backups. The script takes a number of options received via
environment variables and uses those options to control the backup to all three locations. Each
location is written to in turn, rather than being done in parallel.

The backup script names each snapshot with the current date and time, in something like [ISO-8601],
which looks like this: `2026-12-22_18:00`. This snapshot name is used across all three backup
locations, even if it takes several minutes to take a snapshot. It can be interpreted as the
_intended snapshot time_, rather than the actual wall-clock time of the snapshot. This makes
auditing and restoration quite a bit easier. As it's also not a perfect on-the-hour identifier it
makes it easier to quickly spot where the backup process is drifting away from my preferred hourly
cadence. A snapshot name with the time `15:23` tells me that the backup script ran 23 minutes late,
and I might want to look into that.

Here's the script that performs the backups. I've removed some of the usual error handling and so on
for the sake of clarity.

```bash
#!/bin/bash

# Check that the `REPO_NAME` variable is set.
if [ -z "$REPO_NAME" ]; then
    echo "REPO_NAME is not set"
    exit 1
fi

# ... similar tests for other variables elided for brevity ...

# Export the BORG_PASSPHRASE so it's picked up by the `borg` program.
export BORG_PASSPHASE="${BORG_PASSPHRASE}"

# Form the date globally, to be consistent over all destinations.
DATE=$(date +"%Y-%m-%d_%H:%M")

function backup() {
    HOST="$1"
    USER="$2"
    OPTS="$3"

    # Build the repository URL
    URL="ssh://${USER}@${HOST}/./backups/${REPO_NAME}"

    # Collect up all the sources and pass them to stdin of the `create`
    # command so borg backs up the files of interest to the archive.
    # The archive name is the current date and time in `$DATE`.
    echo "Backing up to $URL ..."
    (while IFS= read -r line; do
        eval "$line"
    done) < "${REPO_SOURCES}" \
        | borg create $OPTS --stats --paths-from-stdin "$URL::${DATE}"
}

# Run backups to the same repository on all three locations.
backup "${HETZNER_USER}.your-storagebox.de:23" "${HETZNER_USER}"
backup "${RSYNC_USER}.rsync.net" "${RSYNC_USER}" "--remote-path=borg14"
backup "192.168.100.4" "${BLUE_USER}"

# If we're at midnight, run the retention script
if [[ "$(date +%H)" == "01" ]]; then
    SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
    "$SCRIPT_DIR/borg-retention.sh"
fi
```

This script expects a number of environment variables to be set:

- `REPO_NAME` --- The name of the repository. This is just a simple alphanumeric identifier like
  `banmc` (Minecraft server), `amber` (one of the Hetzner servers), or `obsidian`
  (my Obsidian vault).
- `REPO_SOURCES` --- Path to a file that contains a list of commands that yield the files to include
  in the snapshot. More on this later.
- `HETZNER_USER` --- The name of the user on the Hetzner StorageBox.
- `RSYNC_USER` --- The name of the user on Rsync.net.
- `BLUE_USER` --- The name of the user on `blue`.
- `BORG_PASSPHRASE` --- The passphrase used for the encryption of this repository.

The `REPO_SOURCES` environment variable gives the path to a file that is used to gather the files
to include in the snapshot. This file should be a list of commands that can be executed with `eval`
in a Bash script, and which should yield a list of file paths to standard output. Each line of the
file is evaluated in turn, and all the standard outputs are concatenated and fed into `borg`.

Most commonly, I use a command like [`fd`](https://github.com/sharkdp/fd) to find files in various
directories. An example file passed in `REPO_SOURCES` might look like this:

```bash
fd . /var/lib/docker/volumes
fd . /var/log
```

Another script is invoked around one in the morning of every day after the backup script has
finished. This scripts job is to prune the old snapshots in accordance with the retention plan given
above. This also calls the `compact` command, which is effectively a GC scan for borg to remove
unreferenced chunks.

```bash
#!/bin/bash
export BORG_PASSPHASE="${BORG_PASSPHRASE}"

function retention() {
    HOST="$1"
    USER="$2"
    OPTS="$3"
    URL="ssh://${USER}@${HOST}/./backups/${REPO_NAME}"
    echo "Pruning and compacting $URL ..."
    borg prune $OPTS -s --list \
        --keep-hourly 48 \
        --keep-daily 28 \
        --keep-weekly 26 \
        --keep-monthly 12 \
        --keep-yearly 20 \
        "$URL"
    borg compact $OPTS "$URL"
}

retention "${HETZNER_USER}.your-storagebox.de:23" "${HETZNER_USER}"
retention "${RSYNC_USER}.rsync.net" "${RSYNC_USER}" "--remote-path=borg14"
retention "192.168.100.4" "${BLUE_USER}"
```

When running on a server, I typically place these scripts in `/opt/borg-backup/bin/`. For desktop
machines I usually place them in `~/.local/bin/`. I then use `systemd-timers` to run the scripts.

There are some cases where these scripts (or something quite like them) is actually part of a
deployment of more complex architecture, such as with Terraform or Kubernetes. In which case there
is usually quite a bit more involved, such as backup up specific Docker containers. These instances
are typically specific to their architecture, but follow the same general outline of the process
described in this post.

## Scheduling with Systemd Timers

When I'm configuring the backup schedule on servers, I place the required systemd unit, timer, and
environment files into `/etc/systemd/system/`. On personal computers, because the backups are of
select directories in my home directory, I want the timers to run when I'm logged in, so I place the
unit files in the `~/.config/systemd/user` directory.

There are usually three unit files: the timer, the service, and the environment. First I create a
timer unit called `borg-backup.timer` which describes the timer that will invoke the service every
hour. I set `Persistent` to `true` so that if an hourly backup is missed (such as when a server is
off or I'm logged out of a desktop PC), a new backup is taken, rather than waiting for the next
hour.

```systemd
[Unit]
Description=Hourly borg backup

[Timer]
OnCalendar=hourly
Persistent=true

[Install]
WantedBy=timers.target
```

I then create the `borg-backup.service` file in the same directory. This describes a service that
will invoke the `borg-backup.sh` script with the required environment.

For servers I use the following unit file, which refers to the server locations of the backup script
and the environment file:

```systemd
[Unit]
Description=Borg backup

[Service]
Type=oneshot
EnvironmentFile=/etc/systemd/system/borg-backup.env
ExecStart=/opt/borg-backup/bin/borg-backup.sh
```

For personal computers, where the unit files are in `~/.config/systemd/user/`, I use the following
unit file for the service, which expects the environment file to be in the same directory, and the
`borg-backup.sh` script to be in `~/.local/bin/`.

```systemd
[Unit]
Description=Borg backup

[Service]
Type=oneshot
EnvironmentFile=%h/.config/systemd/user/borg-backup.env
ExecStart=%h/.local/bin/borg-backup.sh
```

The environment file lists the environment variables used by our script:

```
REPO_NAME=...
REPO_SOURCES=path/to/sources.list
HETZNER_USER=uNNNN
RSYNC_USER=zhNNNN
BLUE_USER=borg-AAAA
BORG_PASSPHRASE=very-secret-passphrase
```

Once these files are in place I can enable the timers. For example, on a desktop PC I would enable
the timer for the current user:

```bash
systemctl --user enable --now borg-backup.timer
```

# Auditing the Backups

An important part of maintaining backups is ensuring that, at minimum, the following hold:

1. The backups are actually happening, and
2. The backups are useful and can be restored to their target system.

My solution to the first part is fairly simple, but has been quite effective: I have a process that
runs periodically and checks to ensure that the snapshots in all repositories are being taken. As
there are sometimes maintenance issues, or connectivity problems, the process occasionally might
report a false positive, but that in itself is useful: it shows the reporting is working.

The program that does this check is a simple Python script running in a container that checks the
status of every Borg repository. If the repository has not seen a new snapshot at the hourly
interval, then an alert is triggered. The script also emits metrics and logs that can be fed into
[Grafana].

## Verifying Restoration

[Raspberry Pi]: https://www.raspberrypi.com/products/raspberry-pi-5/
[Greylight Systems]: https://greylight.systems/
[Forgejo]: https://forgejo.org/
[my own]: https://git.blakerain.com/
[dust]: https://github.com/bootandy/dust
[Parcel]: https://share.blakerain.com/
[Obsidian]: https://obsidian.md/
[Borg]: https://www.borgbackup.org/
[quick start]: https://borgbackup.readthedocs.io/en/stable/quickstart.html
[Hetzner]: https://www.hetzner.com/
[StorageBox]: https://www.hetzner.com/storage/storage-box/
[Rsync.net]: https://rsync.net/
[ISO-8601]: https://en.wikipedia.org/wiki/ISO_8601
[Grafana]: https://grafana.com/
