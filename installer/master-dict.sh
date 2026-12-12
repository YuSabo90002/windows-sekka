#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
#
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Build the master dictionary (master-dict.db) that the Windows installer ships.
#
# Usage:
#   bash windows-sekka/installer/master-dict.sh <path of sekka-dict-tool> <output folder>
#
# Fetches SKK-JISYO.L at the pinned commit, checks its pinned SHA256, and converts it
# with libsekka's sekka-dict-tool into <output folder>/master-dict.db. The dictionary
# format is little-endian, so a dictionary built on Linux opens on Windows.
#
# Environment:
#   SEKKA_SKKJISYO  path of SKK-JISYO.L (for example a CI cache). Used when the file
#                   exists and its SHA256 matches; otherwise SKK-JISYO.L is downloaded
#                   to that path. Unset: downloaded to a temporary folder.
#
# The pins are the same as SEKKA_SKKJISYO_COMMIT and SEKKA_SKKJISYO_SHA256 in
# fcitx5-sekka/cmake/FetchSkkJisyo.cmake; the monorepo's tools/tests check that they
# match. The resulting dictionary is a derived work of SKK-JISYO.L under
# GPL-2.0-or-later; see windows-sekka/DICTIONARY.
set -euo pipefail

SKKJISYO_COMMIT="14a1df7ec8f84410f5fb006978cf00878768150a"
SKKJISYO_SHA256="c791f578d1b4040fce282db29bc22b2cc7ea46f83e269fab2e0fa779e2967e40"

if [ "$#" -ne 2 ]; then
  echo "usage: $0 <path of sekka-dict-tool> <output folder>" >&2
  exit 2
fi
dict_tool=$1
out_dir=$2
if [ ! -x "$dict_tool" ]; then
  echo "master-dict.sh: $dict_tool is not an executable sekka-dict-tool" >&2
  exit 2
fi

sha256_matches() {
  [ -f "$1" ] && echo "$SKKJISYO_SHA256  $1" | sha256sum -c --quiet - >/dev/null 2>&1
}

tmp_dir=""
cleanup() {
  if [ -n "$tmp_dir" ]; then
    rm -rf "$tmp_dir"
  fi
}
trap cleanup EXIT

if [ -n "${SEKKA_SKKJISYO:-}" ]; then
  source_file=$SEKKA_SKKJISYO
else
  tmp_dir=$(mktemp -d)
  source_file="$tmp_dir/SKK-JISYO.L"
fi

if sha256_matches "$source_file"; then
  echo "master-dict.sh: using the existing $source_file"
else
  mkdir -p "$(dirname "$source_file")"
  curl -fsSL --retry 3 -o "$source_file" \
    "https://raw.githubusercontent.com/skk-dev/dict/$SKKJISYO_COMMIT/SKK-JISYO.L"
  # Stop on a mismatch: never convert a dictionary other than the pinned one.
  echo "$SKKJISYO_SHA256  $source_file" | sha256sum -c -
fi

mkdir -p "$out_dir"
output="$out_dir/master-dict.db"
rm -f "$output"
"$dict_tool" convert "$source_file" --output "$output" --encoding auto
test -s "$output"
echo "master-dict.sh: wrote $output ($(wc -c <"$output") bytes)"
