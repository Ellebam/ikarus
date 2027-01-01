#!/usr/bin/env bash
# Runs inside the container as an invented login. See ../empty-linux.sh.
set -euo pipefail
out=/tmp/$(id -un)
fail() {
    printf 'FAIL: %s\n' "$*" >&2
    exit 1
}
# An empty home with nothing but the program.
fresh() {
    local data=$HOME/.local/share/slop name
    systemctl --user disable -q --now ikarus-mainframe.timer 2>/dev/null || true
    find "${HOME:?}" -mindepth 1 ! -path "$HOME/.local" ! -path "$HOME/.local/share" ! -path "$data" \
        ! -path "$data/releases" ! -path "$data/releases/*" -delete
    systemctl --user daemon-reload
    if [ ! -d "$data/releases" ]; then
        digest=$(sha256sum /opt/ikarus | cut -d' ' -f1)
        (umask 077 && mkdir -p "$data/releases/$digest")
        install -m 755 /opt/ikarus "$data/releases/$digest/slop"
    fi
    (umask 077 && mkdir -p "$HOME/.local/bin")
    ln -s "releases/$(ls "$data/releases")" "$data/current"
    for name in slop ikarus; do ln -s ../share/slop/current/slop "$HOME/.local/bin/$name"; done
}
# The install journal holds inode numbers and backups, so two homes never have the same one.
state() {
    (
        cd "$HOME"
        find . -mindepth 1 -printf '%M %p -> %l\n' | sort
        find . -type f ! -name slop ! -name install.json -print0 | sort -z | xargs -0 sha256sum
    )
}
everything() {
    (cd "$HOME" && find . -printf '%M %p -> %l\n' | sort && find . -type f -printf '%T@ %p\n' | sort && find . -type f -print0 | sort -z | xargs -0 sha256sum)
}
timer() { systemctl --user is-active -q ikarus-mainframe.timer || fail 'the timer does not run'; }

tidy() {
    fresh
    ikarus onboard
    ikarus install drift >/dev/null || fail 'files differ after the set-up'
    timer
    everything >"$out.first"
    ikarus onboard >"$out.again"
    everything >"$out.second"
    diff "$out.first" "$out.second" || fail 'the second run changed something'
    grep -q 'Rules, hooks and skills: no changes' "$out.again" || fail 'the second run reports changes'
    echo "Second run: $(wc -l <"$out.first") lines of files and checksums are equal"
    switched
}

# A timer that a person switched off or masked stays so, and the command in the list switches it on again.
switched() {
    local timer=ikarus-mainframe.timer units=$HOME/.config/systemd/user
    stays_off() {
        ikarus onboard >"$out.off"
        ! systemctl --user is-active -q "$timer" || fail "$1: the timer runs again"
        ! systemctl --user is-enabled -q "$timer" 2>/dev/null || fail "$1: the timer is on again"
        grep -q "^   systemctl --user $2 .*$timer" "$out.off" || fail "$1: the list does not name the timer"
    }
    as_listed() {
        bash -c "$(sed -n "s/^   \(systemctl --user $1 .*\)/\1/p" "$out.off")" >/dev/null 2>&1 || fail "$1: the command of the list fails"
        timer
        ikarus onboard >"$out.on"
        ! grep -q "$timer" "$out.on" || fail "$1: the list still names the timer"
    }
    systemctl --user disable -q --now "$timer"
    stays_off 'second run' 'enable --now'
    stays_off 'third run' 'enable --now'
    sed -i 's/ cellar sweep/ mainframe sweep/' "$units/ikarus-mainframe.service"
    stays_off 'update' 'enable --now'
    grep -q ' cellar sweep' "$units/ikarus-mainframe.service" || fail 'the update did not renew the file'
    as_listed 'enable --now'
    systemctl --user disable -q --now "$timer"
    rm "$units/$timer"
    systemctl --user mask -q "$timer"
    stays_off 'masked' 'unmask'
    [ "$(readlink "$units/$timer")" = /dev/null ] || fail 'the mask is gone'
    as_listed 'unmask'
    # A run that stops between the link and the file.
    systemctl --user stop "$timer"
    rm "$units/$timer"
    systemctl --user daemon-reload
    systemctl --user restart timers.target
    [ -z "$(systemctl --user list-units --failed --no-legend)" ] || fail 'a link without its file makes a failed unit'
    ikarus onboard >"$out.on"
    timer
    echo 'Timer: switched off and masked stay so, and the command of the list works'
}

untidy() {
    fresh
    mkdir -p dotfiles/claude .codex .gemini/config .config/ikarus
    ln -s dotfiles/claude .claude
    echo 'my own rules' >.codex/AGENTS.md
    echo 'no JSON' >.gemini/config/hooks.json
    printf '[features]\ncore = true\n# password = "planted-secret-1"\n' >.config/ikarus/config.toml
    chmod 600 .codex/AGENTS.md .gemini/config/hooks.json .config/ikarus/config.toml
    sha256sum .codex/AGENTS.md .gemini/config/hooks.json .config/ikarus/config.toml >"$out.mine"
    ikarus board start >/dev/null
    (: </dev/tcp/127.0.0.1/8447) 2>/dev/null || fail 'the port is not taken'
    ikarus onboard | tee "$out.run"
    sha256sum -c --quiet "$out.mine" || fail 'a file of the person changed'
    [ -z "$(ls dotfiles/claude)" ] || fail 'something was written through a link'
    for text in '/.claude is a link' '/.codex/AGENTS.md has text of yours' '.gemini/config/hooks.json' 'Add these lines to'; do
        grep -qF -- "$text" "$out.run" || fail "the list does not name: $text"
    done
    [ -f .codex/hooks.json ] && [ -f .gemini/AGENTS.md ] || fail 'the rest was not set up'
    if grep -rq planted-secret-1 "$out.run" .local/state .local/share/slop/dist; then fail 'a secret was printed or copied'; fi
    ikarus board stop >/dev/null 2>&1 || true
    echo 'Untidy home: kept, named and the rest is set up'
}

# The switch for the notes: no timer, no place and no text that sends an agent there. Switched on again, all is as before.
off() {
    # Each state of the settings has its own stored copy of the texts, so these stay out.
    used() { state | grep -v '/share/slop/dist/'; }
    local config=.config/ikarus/config.toml units=.config/systemd/user place
    fresh
    mkdir -p .slopmeister/vault && echo 'an old note' >.slopmeister/vault/old.md
    ikarus onboard >/dev/null
    timer
    [ "$(ikarus mainframe place)" = "$HOME/.slopmeister/vault" ] || fail 'the folder that agents use is not named'
    used >"$out.on"
    cp "$config" "$out.config"
    printf '\n[features]\nmainframe = false\n' >>"$config"
    ikarus onboard >"$out.off"
    ! systemctl --user is-active -q ikarus-mainframe.timer || fail 'the timer runs with the notes switched off'
    [ -z "$(find "$units" -name '*mainframe*')" ] || fail 'a timer file of the notes is still there'
    grep -q '^Notes: off' "$out.off" || fail "the set-up says: $(grep '^Notes:' "$out.off")"
    place=$(ikarus mainframe place) || fail 'the question for the place ends with an error'
    grep -q 'the mainframe is off' <<<"$place" || fail "the place is: $place"
    if grep -RlF '.slopmeister/vault' .claude .codex .gemini .config/opencode; then fail 'a text names a folder that is not there'; fi
    ikarus doctor >"$out.doctor"
    grep -q '^mainframe: ok, switched off' "$out.doctor" || fail 'doctor does not know the switch'
    [ ! -e .slop/cellar ] || fail 'a folder for notes was made'
    ikarus onboard >"$out.again"
    diff "$out.off" "$out.again" || fail 'the second run with the switch off differs'
    # An agent that still works while the switch changes: its note is not taken and not lost without a word.
    echo text >.slopmeister/vault/new.md
    if ikarus mainframe commit 'Save note' -- new.md >"$out.commit" 2>&1; then fail 'a note was saved with the notes switched off'; fi
    grep -q 'stays in new.md' "$out.commit" || fail "the refusal does not name the note: $(cat "$out.commit")"
    ikarus mainframe sweep --kind scheduled >"$out.sweep" || true
    grep -q 'the mainframe is off' "$out.sweep" || fail 'the job of the timer does not know the switch'
    rm .slopmeister/vault/new.md
    cp "$out.config" "$config"
    ikarus onboard >/dev/null
    timer
    used >"$out.back"
    diff "$out.on" "$out.back" || fail 'switched on again, something is not as before'
    # A timer that a person changed stays, is named and does nothing.
    cp "$units/ikarus-mainframe.timer" "$out.timer"
    echo 'RandomizedDelaySec=60' >>"$units/ikarus-mainframe.timer"
    printf '\n[features]\nmainframe = false\n' >>"$config"
    ikarus onboard >"$out.edited"
    timer
    grep -q 'ikarus-mainframe.timer stays because you changed it' "$out.edited" || fail 'the changed timer is not named'
    cp "$out.timer" "$units/ikarus-mainframe.timer"
    cp "$out.config" "$config"
    ikarus onboard >/dev/null
    # A timer that a person stopped stays as it is through both changes.
    systemctl --user disable -q --now ikarus-mainframe.timer
    used >"$out.stopped"
    cp "$config" "$out.config"
    printf '\n[features]\nmainframe = false\n' >>"$config"
    ikarus onboard >/dev/null
    cp "$out.config" "$config"
    ikarus onboard >/dev/null
    used >"$out.back"
    diff "$out.stopped" "$out.back" || fail 'a timer that a person stopped did not stay as it was'
    echo 'Notes switched off and on again: no timer, no place, no text, then all as before'
}

# Kills the set-up at each call that writes, one call for each run, then starts it again.
# strace counts each kind of call for itself, so a first full run says which calls there are.
stopped() {
    local first=$1 pace=$2 call n code count=0 line=0
    local calls=mkdir,mkdirat,rename,renameat,renameat2,link,linkat,symlink,symlinkat,unlink,unlinkat,rmdir,chmod,fchmod,fchmodat,fsync,openat,write
    fresh
    strace -qq -y -e signal=none -o "$out.trace" -e trace="$calls" "$HOME/.local/bin/ikarus" onboard >/dev/null
    state >"$out.want"
    # An open call counts when it makes a file, a write call when it goes to a file or a service.
    # Until it is complete the render goes into one private folder, so there each 25th call stands for its neighbours.
    awk '{ call = $0; sub(/\(.*/, "", call); n[call]++ }
        call == "openat" && !/O_CREAT|O_TMPFILE/ { next }
        call == "write" && /^write\([12],/ { next }
        /slop\/dist\/\.ikarus-tmp-/ && !/rename/ && rendered++ % 25 { next }
        { print call, n[call] }' "$out.trace" >"$out.stops"
    [ "$(wc -l <"$out.stops")" -gt 100 ] || fail 'the record of the calls is too short'
    while read -r call n; do
        line=$((line + 1))
        [ $((line % pace)) -eq $((first % pace)) ] || continue
        fresh
        code=0
        # The outer shell takes the word about each killed run with it.
        (strace -qq -o /dev/null -e trace="$call" -e inject="$call:signal=KILL:when=$n" \
            "$HOME/.local/bin/ikarus" onboard; exit $?) >/dev/null 2>&1 || code=$?
        [ "$code" = 137 ] || fail "no stop at $call $n, the answer was $code"
        ikarus onboard >"$out.run" 2>&1 || { cat "$out.run"; fail "no set-up after a stop at $call $n"; }
        state >"$out.have"
        diff "$out.want" "$out.have" || fail "other files after a stop at $call $n"
        ikarus install drift >/dev/null || fail "drift after a stop at $call $n"
        timer
        count=$((count + 1))
    done <"$out.stops"
    echo "Stopped and started again at $count of $(wc -l <"$out.stops") chosen calls that write"
}
"$@"
