#!/usr/bin/env bash
# Installs Ubuntu packages on a CI runner: `apt-get update`, then `apt-get install -y` of the
# arguments. Some `ubuntu-latest` images (26.04 "resolute", 2026-12) come up with no source for
# Ubuntu's own archive, only packages.microsoft.com's, and every install then fails with "Unable
# to locate package". When no source names the archive, this adds the standard ones for the
# runner's release (the release, -updates and -security, with every component as Ubuntu's own
# image has them, so a package installs from the same components on every runner) first. An install
# that still fails ends the job with apt-get's status.
#
# packages.microsoft.com's source on those images answers 403 (2026-12-11), apt calls it "no longer
# signed", and `apt-get update` exits 100 for it. Nothing here installs from it, so each source file
# naming it is moved aside (renamed with a .disabled suffix, which apt does not read) before the
# update, with a warning naming the file.
#
# An Ubuntu mirror part-way through a sync serves index files whose size does not match its
# Release file ("File has unexpected size ... Mirror sync in progress?"), and `apt-get update`
# exits 100 for it: every PR's run failed that way while security.ubuntu.com synced (2026-12-16,
# PR #1460). apt's own Acquire::Retries refetches a file at once, from the same half-synced
# mirror, so it covers only a dropped connection. The update as a whole is tried again too, up to
# APT_UPDATE_ATTEMPTS times, waiting APT_UPDATE_PAUSE seconds longer before each try, and the job
# ends with apt-get's status only after the last.
#
# Usage: ci-apt-install.sh <package>...
# Overridable, for the tests (scripts/ci_apt_install_test.py): APT_ROOT (/etc/apt), OS_RELEASE
# (/etc/os-release), APT_ARCH (dpkg's architecture), SUDO (sudo; empty runs without it), APT_GET
# (apt-get), APT_UPDATE_ATTEMPTS (5) and APT_UPDATE_PAUSE (30: waits of 30, 60, 90 and 120 s, five
# minutes in all, longer than the sync that broke PR #1460's two runs four minutes apart).
set -euo pipefail

if [ "$#" -eq 0 ]; then
  echo "usage: ci-apt-install.sh <package>..." >&2
  exit 2
fi

apt_root=${APT_ROOT:-/etc/apt}
os_release=${OS_RELEASE:-/etc/os-release}
sudo_cmd=${SUDO-sudo}
apt_get=${APT_GET:-apt-get}
update_attempts=${APT_UPDATE_ATTEMPTS:-5}
update_pause=${APT_UPDATE_PAUSE:-30}
# Each file is fetched again this many times before apt gives up on it.
apt_options=(-o Acquire::Retries=3)

case "$update_attempts" in
  '' | *[!0-9]*) update_attempts=0 ;;
  # Read as decimal: bash's arithmetic takes a leading zero ("08") as octal and fails on it.
  *) update_attempts=$((10#$update_attempts)) ;;
esac
if [ "$update_attempts" -lt 1 ]; then
  echo "::error::APT_UPDATE_ATTEMPTS (${APT_UPDATE_ATTEMPTS:-}) must be a whole number of at least 1" >&2
  exit 2
fi
case "$update_pause" in
  '' | *[!0-9]*)
    echo "::error::APT_UPDATE_PAUSE ($update_pause) must be a whole number of seconds" >&2
    exit 2
    ;;
  *) update_pause=$((10#$update_pause)) ;;
esac

as_root() {
  if [ -n "$sudo_cmd" ]; then
    "$sudo_cmd" "$@"
  else
    "$@"
  fi
}

# Any of the formats apt reads (one-line sources.list, deb822 .sources) naming the archive or
# its ports mirror; a runner's azure.archive.ubuntu.com mirror counts too. Read by content, not
# name: an image can ship an empty or foreign ubuntu.sources.
#
# GitHub's images name their mirror through a list (`mirror+file:/etc/apt/apt-mirrors.txt`), not
# by host, so a source's mirror lists are read as well. Missed, the archive was added beside the
# runner's mirror, and a sync in progress there failed `apt-get update` (2026-12-16). A list under
# /etc/apt is read under APT_ROOT, as the sources are.
has_archive_source() {
  local files=()
  [ -f "$apt_root/sources.list" ] && files+=("$apt_root/sources.list")
  local f
  for f in "$apt_root"/sources.list.d/*.list "$apt_root"/sources.list.d/*.sources; do
    [ -f "$f" ] && files+=("$f")
  done
  [ "${#files[@]}" -gt 0 ] || return 1
  local archive='^[^#]*(archive|ports)\.ubuntu\.com'
  grep -Eqs "$archive" "${files[@]}" && return 0
  local list
  # A line's comment is dropped first, then every list it names is read: deb822's URIs
  # takes several.
  while IFS= read -r list; do
    [ -n "$list" ] || continue
    case $list in
      /etc/apt/*) list=$apt_root/${list#/etc/apt/} ;;
    esac
    grep -Eqs "$archive" "$list" && return 0
  done < <(sed 's/#.*//' "${files[@]}" | grep -Eo 'mirror\+file:[^[:space:]]+' | sed 's/^mirror+file://' | sort -u)
  return 1
}

# Third-party sources nothing here installs from, whose outages would otherwise fail
# `apt-get update` and with it the job.
disable_foreign_sources() {
  local f
  for f in "$apt_root"/sources.list.d/*.list "$apt_root"/sources.list.d/*.sources; do
    [ -f "$f" ] || continue
    if grep -Eqs '^[^#]*packages\.microsoft\.com' "$f"; then
      echo "::warning::moving aside $f: it names packages.microsoft.com, which nothing here installs from and whose failures break apt-get update" >&2
      as_root mv "$f" "$f.disabled"
    fi
  done
}

disable_foreign_sources

if ! has_archive_source; then
  # shellcheck source=/dev/null
  codename=$(. "$os_release" && echo "${VERSION_CODENAME:-${UBUNTU_CODENAME:-}}")
  if [ -z "$codename" ]; then
    echo "::error::no Ubuntu archive source under $apt_root, and no VERSION_CODENAME in $os_release to add one for" >&2
    exit 1
  fi
  arch=${APT_ARCH:-$(dpkg --print-architecture)}
  case "$arch" in
    amd64 | i386)
      archive=http://archive.ubuntu.com/ubuntu
      security=http://security.ubuntu.com/ubuntu
      ;;
    *)
      archive=http://ports.ubuntu.com/ubuntu-ports
      security=$archive
      ;;
  esac
  echo "::warning::no Ubuntu archive source under $apt_root; adding $codename's from $archive" >&2
  as_root mkdir -p "$apt_root/sources.list.d"
  # A file of its own, so whatever the image left in ubuntu.sources stays as it was.
  as_root tee "$apt_root/sources.list.d/ci-ubuntu-archive.sources" > /dev/null << EOF
Types: deb
URIs: $archive
Suites: $codename $codename-updates
Components: main restricted universe multiverse
Signed-By: /usr/share/keyrings/ubuntu-archive-keyring.gpg

Types: deb
URIs: $security
Suites: $codename-security
Components: main restricted universe multiverse
Signed-By: /usr/share/keyrings/ubuntu-archive-keyring.gpg
EOF
fi

attempt=1
while :; do
  status=0
  as_root "$apt_get" "${apt_options[@]}" update || status=$?
  [ "$status" -eq 0 ] && break
  if [ "$attempt" -ge "$update_attempts" ]; then
    echo "::error::apt-get update failed $attempt times, the last with status $status; giving up" >&2
    exit "$status"
  fi
  pause=$((update_pause * attempt))
  echo "::warning::apt-get update failed with status $status (attempt $attempt of $update_attempts); a mirror may be mid-sync, trying again in ${pause}s" >&2
  sleep "$pause"
  attempt=$((attempt + 1))
done
as_root "$apt_get" "${apt_options[@]}" install -y "$@"
