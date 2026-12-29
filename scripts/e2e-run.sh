#!/usr/bin/env sh
# The end-to-end run. This is the one repeatable entry point for the e2e
# harness: the same binaries, the same fixture script and the same result path
# for everyone who repeats it.
#
#   sh scripts/e2e-run.sh                  # the standard run: 100 turns
#   sh scripts/e2e-run.sh --turns 10       # a shorter run
#   sh scripts/e2e-run.sh --profile floor  # a floor run - the cap goes on the script
#   sh scripts/e2e-run.sh --dry-run        # print the commands, run nothing
#
# The steps, in order:
#   1. cargo build --release -p app-core --example session_host;
#   2. cargo build --release -p tutor-cli --features test-support;
#   3. cargo run -p bench --release -- e2e --turns N --out benchmarks/results
#      --engine-bin target/release/examples/session_host --voice-bin
#      target/release/tutor-cli --script benchmarks/fixtures/e2e/script.txt
#      --profile TAG, with the run's own output in <work directory>/e2e.log.
#
# --profile TAG says which profile the result is tagged with. The default is
# dev; floor is a claim about the parallelism the run actually had, not about
# the size of the machine. What the harness measures is
# the logical processors this process may use: the count the operating system
# gives the harness's own process, with CPU affinity and job limits honoured.
# So a floor tag needs the cap on the process that runs the harness. This
# script is what runs it, and the harness inherits the cap the script is
# given, so the cap wraps the script:
#
#   taskset -c 0-3 sh scripts/e2e-run.sh --profile floor
#
# `taskset -c 0-3` is a four-processor affinity cap. On a machine whose
# memory already satisfies the floor rule, that is what reaches the floor: a
# machine that merely has four cores is not capped, so an uncapped run there
# still measures every processor it may use and is refused the tag. The
# script does not decide that: it passes the tag to the harness, and the
# harness refuses a floor tag it cannot verify.
#
# The voice client is built with test-support, so it drives the crate's test
# doubles rather than the real speech engines: that is what makes the run
# repeatable offline. The harness keeps its own work directory, under
# /var/tmp/lumingo-e2e/<run_id> as well; this script's directory holds only
# the log.
#
# The default is 100 turns, the number plan 5.6 asks for per profile; the
# bench command's own default is the same.
#
# Secrets: this script never reads, prints, copies or writes the owner's .env
# or providers.toml. The harness writes its own .env inside its work
# directory; this script only points it there.
#
# Re-runnable: every run gets its own run_id directory, nothing outside that
# directory is ever deleted, and the script truncates only its own log.
set -eu

usage() {
    printf 'usage: sh scripts/e2e-run.sh [--turns N] [--fixture-set NAME] [--profile TAG] [--dry-run]\n' >&2
    printf '  --turns N        how many turns each phase makes (default 100)\n' >&2
    printf '  --fixture-set S  the fixture set the result names (default e2e-tone@1)\n' >&2
    printf '  --profile TAG    the profile the result is tagged with (default dev)\n' >&2
    printf '  --dry-run        print the commands that would run, one per line\n' >&2
}

turns=100
fixture_set=''
profile=dev
dry_run=0

while [ "$#" -gt 0 ]; do
    case "$1" in
        --turns)
            if [ "$#" -lt 2 ]; then
                printf 'e2e-run: --turns needs a number.\n' >&2
                usage
                exit 2
            fi
            turns="$2"
            shift 2
            ;;
        --turns=*)
            turns="${1#--turns=}"
            shift
            ;;
        --fixture-set)
            if [ "$#" -lt 2 ]; then
                printf 'e2e-run: --fixture-set needs a name.\n' >&2
                usage
                exit 2
            fi
            fixture_set="$2"
            shift 2
            ;;
        --fixture-set=*)
            fixture_set="${1#--fixture-set=}"
            shift
            ;;
        --profile)
            if [ "$#" -lt 2 ]; then
                printf 'e2e-run: --profile needs a tag.\n' >&2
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
            printf 'e2e-run: unknown argument: %s\n' "$1" >&2
            usage
            exit 2
            ;;
    esac
done

case "$turns" in
    ''|*[!0-9]*)
        printf 'e2e-run: --turns wants a whole number of turns, not: %s\n' "$turns" >&2
        exit 2
        ;;
esac
if [ "$turns" -lt 1 ]; then
    printf 'e2e-run: --turns wants at least 1 turn, not: %s\n' "$turns" >&2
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
    printf 'e2e-run: cannot read the profile tags the bench command accepts from %s.\n' "$profile_file" >&2
    exit 2
fi
case ", $profile_tags," in
    *", $profile,"*) ;;
    *)
        printf 'e2e-run: --profile wants one of %s, not: %s\n' "$profile_tags" "$profile" >&2
        usage
        exit 2
        ;;
esac

# The repository root, so the relative paths below mean the same thing
# wherever the script was called from.
if ! root="$(git -C "$(dirname "$0")/.." rev-parse --show-toplevel 2>/dev/null)"; then
    printf 'e2e-run: this is not inside a git checkout. Run it from the Lumingo repository.\n' >&2
    exit 1
fi
cd "$root"

# The work directory is outside /tmp on purpose: a session restart can wipe
# /tmp, and the log of a 100-turn run is worth keeping.
case "$(uname -s 2>/dev/null || echo unknown)" in
    MINGW*|MSYS*|CYGWIN*|Windows_NT)
        work_root="${TMPDIR:-/tmp}/lumingo-e2e"
        ;;
    *)
        work_root="/var/tmp/lumingo-e2e"
        ;;
esac

run_id="e2e-$(date +%Y%m%d-%H%M%S)"
work_dir="$work_root/$run_id"
log="$work_dir/e2e.log"
status_file="$work_dir/e2e.status"

# The three commands, as argument lists, so the printed command and the
# command that runs cannot drift apart.
set -- build --release -p app-core --example session_host
build_engine_cmd="cargo $*"

set -- build --release -p tutor-cli --features test-support
build_voice_cmd="cargo $*"

set -- e2e \
    --turns "$turns" \
    --out benchmarks/results \
    --engine-bin target/release/examples/session_host \
    --voice-bin target/release/tutor-cli \
    --script benchmarks/fixtures/e2e/script.txt \
    --profile "$profile"
if [ -n "$fixture_set" ]; then
    set -- "$@" --fixture-set "$fixture_set"
fi
run_cmd="cargo run -p bench --release -- $*"

if [ "$dry_run" -eq 1 ]; then
    printf '%s\n' "$build_engine_cmd"
    printf '%s\n' "$build_voice_cmd"
    printf '%s\n' "$run_cmd"
    exit 0
fi

printf 'e2e-run: work directory: %s\n' "$work_dir"
mkdir -p "$work_dir"
rm -f "$status_file"

printf 'e2e-run: building the release engine\n'
eval "$build_engine_cmd"

printf 'e2e-run: building the release voice client\n'
eval "$build_voice_cmd"

# The run, in the background, so this script can report while it runs. Its
# own output goes to the log under the work directory; the status file is how
# the loop below learns that the run is over.
: > "$log"
(
    set +e
    cargo run -p bench --release -- "$@" > "$log" 2>&1
    printf '%s\n' "$?" > "$status_file"
) &
runner=$!

# Show the lines the harness has written since the last time we looked. The
# harness prints its own progress; this passes it through rather than
# inventing a second source of truth.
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
tick=0
while [ ! -f "$status_file" ]; do
    sleep 1
    elapsed=$((elapsed + 1))
    tick=$((tick + 1))
    if [ "$tick" -ge 30 ]; then
        tick=0
        printf 'e2e-run: %s s elapsed | log: %s | results: benchmarks/results\n' \
            "$elapsed" "$log"
        pass_through
    fi
done

if wait "$runner"; then
    :
else
    printf 'e2e-run: the background runner exited with status %s\n' "$?" >&2
fi
pass_through

read status < "$status_file"
printf 'e2e-run: finished with status %s after %s s\n' "$status" "$elapsed"
printf 'e2e-run: log: %s\n' "$log"
printf 'e2e-run: results: benchmarks/results\n'

if [ "$status" -ne 0 ]; then
    exit "$status"
fi
exit 0
