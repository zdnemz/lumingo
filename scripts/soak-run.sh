#!/usr/bin/env sh
# The soak run. This is the one repeatable entry point for the acceptance
# soak: the same work directory, the same log path and the same result path
# for everyone who repeats it.
#
#   sh scripts/soak-run.sh                  # the acceptance run: 120 minutes
#   sh scripts/soak-run.sh --minutes 10     # a shorter run
#   sh scripts/soak-run.sh --profile floor  # a floor run - the cap goes on the script
#   sh scripts/soak-run.sh --dry-run        # print the commands, run nothing
#
# The steps, in order:
#   1. the work directory /var/tmp/lumingo-soak/<run_id> (on Windows the OS
#      temporary directory) - not /tmp, which a session restart can wipe;
#   2. cargo build --release -p app-core --example session_host;
#   3. cargo run -p bench --release -- soak --minutes N --out benchmarks/results
#      --engine-bin target/release/examples/session_host ... , in the background, with
#      the soak's own output in <work directory>/soak.log.
#
# --profile TAG says which profile the result is tagged with. The default is
# dev. A floor tag is a statement about the parallelism the soak really had,
# not about the size of the box it ran on. What the harness measures is
# the logical processors this process may use: the count the operating system
# hands the harness's own process, with CPU affinity and job limits honoured.
# So the cap that earns the tag has to sit on
# the process that runs the harness. This script is the thing that runs it,
# and the harness inherits what the script is given, so the cap goes on this
# script:
#
#   taskset -c 0-3 sh scripts/soak-run.sh --profile floor
#
# `taskset -c 0-3` is a four-processor affinity cap. On a machine whose
# memory already satisfies the floor rule it is the whole of what is needed:
# a machine that merely has four cores is not capped, so an uncapped soak
# still measures every processor it may use and the tag is refused. The
# script hands the tag on and lets the harness judge the machine - the
# harness refuses a floor tag it cannot verify.
#
# While the soak runs, this script prints one progress line a minute - the
# elapsed minutes and the working set - so a restarted session can see how far
# the run got, and it passes the soak's own progress through instead of
# inventing a second source of truth.
#
# The default is 120 minutes, the length of the acceptance run
# (cargo run -p bench --release -- soak --minutes 120). The bench command's own
# default is 30 minutes; --minutes N changes it.
#
# Secrets: this script never reads, prints, copies or writes the owner's .env
# or providers.toml. The soak command writes its own .env inside the work
# directory; this script only points it there.
#
# Re-runnable: every run gets its own run_id directory, nothing outside that
# directory is ever deleted, and SOAK_RUN_ID=<id> reuses a directory - the
# script truncates its own log and touches nothing outside the work
# directory.
set -eu

usage() {
    printf 'usage: sh scripts/soak-run.sh [--minutes N] [--profile TAG] [--dry-run]\n' >&2
    printf '  --minutes N   the length of the soak, in minutes (default 120)\n' >&2
    printf '  --profile TAG the profile the result is tagged with (default dev)\n' >&2
    printf '  --dry-run     print the commands that would run, one per line\n' >&2
}

minutes=120
profile=dev
dry_run=0

while [ "$#" -gt 0 ]; do
    case "$1" in
        --minutes)
            if [ "$#" -lt 2 ]; then
                printf 'soak-run: --minutes needs a number.\n' >&2
                usage
                exit 2
            fi
            minutes="$2"
            shift 2
            ;;
        --minutes=*)
            minutes="${1#--minutes=}"
            shift
            ;;
        --profile)
            if [ "$#" -lt 2 ]; then
                printf 'soak-run: --profile needs a tag.\n' >&2
                usage
                exit 2
            fi
            profile="$2"
            shift 2
            ;;
        --profile=*)
            profile="${1#--profile=}"
            shift
            ;;
        --dry-run)
            dry_run=1
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            printf 'soak-run: unknown argument: %s\n' "$1" >&2
            usage
            exit 2
            ;;
    esac
done

case "$minutes" in
    ''|*[!0-9]*)
        printf 'soak-run: --minutes wants a whole number of minutes, not: %s\n' "$minutes" >&2
        exit 2
        ;;
esac
if [ "$minutes" -lt 1 ]; then
    printf 'soak-run: --minutes wants at least 1 minute, not: %s\n' "$minutes" >&2
    exit 2
fi

# The tags the bench command accepts, read from the harness's own profile
# enum, so this script cannot drift from the command it calls. The variants
# are the tags, spelled in lower case the way clap spells them.
profile_file="$(dirname "$0")/../tools/bench/src/profile.rs"
profile_tags=$(awk '
    /^pub enum Profile \{/ { inside = 1; next }
    inside && /^\}/ { inside = 0 }
    inside && /^[[:space:]]+[A-Za-z][A-Za-z]*,[[:space:]]*$/ {
        name = $0
        gsub(/[^A-Za-z]/, "", name)
        printf "%s%s", sep, tolower(name)
        sep = ", "
    }
' "$profile_file" 2>/dev/null) || profile_tags=''
if [ -z "$profile_tags" ]; then
    printf 'soak-run: cannot read the profile tags the bench command accepts from %s.\n' "$profile_file" >&2
    exit 2
fi
case ", $profile_tags," in
    *", $profile,"*) ;;
    *)
        printf 'soak-run: --profile wants one of %s, not: %s\n' "$profile_tags" "$profile" >&2
        usage
        exit 2
        ;;
esac

# The repository root, so the relative paths below mean the same thing
# wherever the script was called from.
if ! root="$(git -C "$(dirname "$0")/.." rev-parse --show-toplevel 2>/dev/null)"; then
    printf 'soak-run: this is not inside a git checkout. Run it from the Lumingo repository.\n' >&2
    exit 1
fi
cd "$root"

# The work directory is outside /tmp on purpose: a session restart can wipe
# /tmp, and the log of a 120 minute run is worth keeping.
case "$(uname -s 2>/dev/null || echo unknown)" in
    MINGW*|MSYS*|CYGWIN*|Windows_NT)
        work_root="${TMPDIR:-/tmp}/lumingo-soak"
        ;;
    *)
        work_root="/var/tmp/lumingo-soak"
        ;;
esac

run_id="${SOAK_RUN_ID:-soak-$(date +%Y%m%d-%H%M%S)}"
case "$run_id" in
    *[!A-Za-z0-9._-]*)
        printf 'soak-run: SOAK_RUN_ID may only hold letters, digits, dot, dash and underscore: %s\n' "$run_id" >&2
        exit 2
        ;;
esac

work_dir="$work_root/$run_id"
log="$work_dir/soak.log"
status_file="$work_dir/soak.status"

# The two commands, as argument lists, so the printed command and the command
# that runs cannot drift apart.
set -- build --release -p app-core --example session_host
build_cmd="cargo $*"

set -- soak \
    --minutes "$minutes" \
    --out benchmarks/results \
    --engine-bin target/release/examples/session_host \
    --profile "$profile" \
    --pace-seconds 10 \
    --turns-file benchmarks/fixtures/soak/turns.txt \
    --work-dir "$work_dir"
soak_cmd="cargo run -p bench --release -- $*"

if [ "$dry_run" -eq 1 ]; then
    printf '%s\n' "$build_cmd"
    printf '%s\n' "$soak_cmd"
    exit 0
fi

printf 'soak-run: work directory: %s\n' "$work_dir"
mkdir -p "$work_dir/data"
rm -f "$status_file"

printf 'soak-run: building the release engine\n'
eval "$build_cmd"

# The soak, in the background, so this script can report while it runs. Its
# own output goes to the log under the work directory; the status file is how
# the loop below learns that the run is over.
: > "$log"
(
    set +e
    cargo run -p bench --release -- "$@" > "$log" 2>&1
    printf '%s\n' "$?" > "$status_file"
) &
runner=$!

# Show the lines the soak has written since the last time we looked. The soak
# prints its own progress; this passes it through rather than inventing a
# second source of truth.
pass_through() {
    total=$(wc -l 2>/dev/null < "$log" || printf '0')
    total=$((total + 0))
    if [ "$total" -gt "$shown" ]; then
        sed -n "$((shown + 1)),${total}p" "$log"
        shown=$total
    fi
}

shown=0
elapsed=0
seconds=0
while [ ! -f "$status_file" ]; do
    sleep 1
    seconds=$((seconds + 1))
    if [ "$seconds" -ge 60 ]; then
        seconds=0
        elapsed=$((elapsed + 1))
        printf 'soak-run: %s min elapsed | working set: %s | log: %s | results: benchmarks/results\n' \
            "$elapsed" "$work_dir" "$log"
        pass_through
    fi
done

if wait "$runner"; then
    :
else
    printf 'soak-run: the background runner exited with status %s\n' "$?" >&2
fi
pass_through

read status < "$status_file"
printf 'soak-run: finished with status %s after %s min\n' "$status" "$elapsed"
printf 'soak-run: log: %s\n' "$log"
printf 'soak-run: results: benchmarks/results\n'

if [ "$status" -ne 0 ]; then
    exit "$status"
fi
exit 0
