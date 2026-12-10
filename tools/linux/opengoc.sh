#!/bin/sh
# Start OpenGOC from this unpacked package and remember the game folder, so the
# long form with --game-exe and --game-dir is only needed once.
#   ./opengoc.sh                    use the remembered folder (asked on the first run)
#   ./opengoc.sh "/path/to/game"    use this game folder and remember it
#   ./opengoc.sh --windowed         anything else is passed to ./opengoc unchanged
# The game folder is only read. The choice is kept in
# ${XDG_CONFIG_HOME:-$HOME/.config}/opengoc/game-dir.
set -u

prog=${0##*/}
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd) || exit 1
game=$here/opengoc
tries=3

if [ -n "${XDG_CONFIG_HOME:-}" ]; then
    conf_dir=$XDG_CONFIG_HOME/opengoc
elif [ -n "${HOME:-}" ]; then
    conf_dir=$HOME/.config/opengoc
else
    printf '%s: set HOME or XDG_CONFIG_HOME first\n' "$prog" >&2
    exit 1
fi
conf_file=$conf_dir/game-dir

say() { printf '%s\n' "$*"; }
warn() { printf '%s: %s\n' "$prog" "$*" >&2; }
die() {
    warn "$*"
    exit 1
}
lower() { printf '%s' "$1" | tr 'ABCDEFGHIJKLMNOPQRSTUVWXYZ' 'abcdefghijklmnopqrstuvwxyz'; }

usage() {
    say "usage: $prog [game folder] [options]"
    say ""
    say "Start OpenGOC from this folder. The first run asks for the Windows game"
    say "installation you own (it is only read); later runs use it again."
    say ""
    say "  ./$prog                    start with the remembered game folder"
    say "  ./$prog \"/path/to/game\"    use this game folder and remember it"
    say "  ./$prog --windowed         further arguments go to ./opengoc as they are"
    say ""
    say "The remembered folder is stored in ${conf_file}."
}

case ${1:-} in
-h | --help)
    usage
    exit 0
    ;;
esac

[ -x "$game" ] || die "$game is missing or not executable; unpack the whole package (or build one with tools/package_linux.sh)."

# A command line that already selects the game goes through untouched.
for a in "$@"; do
    case $a in
    --game-dir | --game-exe)
        exec "$game" "$@"
        ;;
    esac
done

dir=
if [ $# -gt 0 ]; then
    case $1 in
    -*) ;;
    *)
        dir=$1
        shift
        ;;
    esac
fi

if [ -z "$dir" ] && [ -r "$conf_file" ]; then
    remembered=$(sed -n '1p' "$conf_file" 2>/dev/null)
    if [ -n "$remembered" ] && [ -d "$remembered" ]; then
        dir=$remembered
        say "Using the remembered game folder: $dir"
        say "Give another one with: ./$prog \"/path/to/game\""
    else
        warn "the remembered game folder is gone; asking again"
    fi
fi

n=0
while [ -z "$dir" ]; do
    n=$((n + 1))
    [ "$n" -le "$tries" ] || die "no game folder after $tries tries; run: ./$prog \"/path/to/game\""
    [ -t 0 ] || die "no game folder given and none remembered; run: ./$prog \"/path/to/game\""
    printf 'Game folder (the Windows install you own, holding the game executable): '
    IFS= read -r dir || dir=
    case $dir in
    \"*\") dir=${dir#\"} && dir=${dir%\"} ;;
    esac
    case $dir in
    "~") dir=${HOME:-} ;;
    "~/"*) dir=${HOME:-}/${dir#"~/"} ;;
    esac
    if [ -n "$dir" ] && [ ! -d "$dir" ]; then
        warn "not a folder: $dir"
        dir=
    fi
done

case $dir in
/*) ;;
*) dir=$PWD/$dir ;;
esac
while [ "$dir" != / ] && [ "${dir%/}" != "$dir" ]; do dir=${dir%/}; done
[ -d "$dir" ] || die "no such folder: $dir  (give the Windows game install folder; it is only read)"

# The game's program is the largest .exe in the folder once installers and store launchers are left out.
exe= size=0
for p in "$dir"/*; do
    [ -f "$p" ] || continue
    b=$(lower "${p##*/}")
    case $b in
    unins*.exe | *launcher*.exe) continue ;;
    *.exe) ;;
    *) continue ;;
    esac
    n=$(wc -c <"$p")
    if [ "$n" -gt "$size" ]; then
        size=$n
        exe=$p
    fi
done
[ -n "$exe" ] || die "no game executable in $dir; give the folder that holds the game's .exe"

if command -v ldd >/dev/null 2>&1; then
    missing=$(ldd "$game" 2>/dev/null | grep 'not found')
    if [ -n "$missing" ]; then
        warn "some runtime libraries are missing; the game may not start:"
        printf '%s\n' "$missing" >&2
        warn "on Ubuntu/Debian: sudo apt-get update && sudo apt-get install -y libxkbcommon-x11-0 libpulse0 fonts-liberation"
    fi
fi

set -- --game-exe "$exe" --game-dir "$dir" "$@"

say "Starting $game with the game folder $dir."
"$game" "$@"
status=$?

if [ "$status" -eq 0 ] && [ "$dir" != "$(sed -n '1p' "$conf_file" 2>/dev/null)" ]; then
    if mkdir -p "$conf_dir" 2>/dev/null && printf '%s\n' "$dir" >"$conf_file" 2>/dev/null; then
        say "Remembered the game folder in $conf_file; next time just run ./$prog"
    else
        warn "could not write $conf_file; give the game folder again next time"
    fi
fi
exit "$status"
