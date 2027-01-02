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
# The answer about bots can stand in the same table.
notes_off() {
    if grep -q '^\[features\]$' "$1"; then sed -i 's/^\[features\]$/&\nmainframe = false/' "$1"; else printf '\n[features]\nmainframe = false\n' >>"$1"; fi
}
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
    notes_off "$config"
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
    notes_off "$config"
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
    notes_off "$config"
    ikarus onboard >/dev/null
    cp "$out.config" "$config"
    ikarus onboard >/dev/null
    used >"$out.back"
    diff "$out.stopped" "$out.back" || fail 'a timer that a person stopped did not stay as it was'
    echo 'Notes switched off and on again: no timer, no place, no text, then all as before'
}

# The notes of a person: a few files, a link, hidden ones, the settings of Obsidian and a Git repository of their own.
notes_of_a_person() {
    local folder=$1
    mkdir -p "$folder/deep" "$folder/.obsidian"
    echo one >"$folder/a.md"
    echo 'no Markdown' >"$folder/deep/b.txt"
    echo hidden >"$folder/.hidden"
    echo '{}' >"$folder/.obsidian/app.json"
    ln -s a.md "$folder/link"
    ln -s /nowhere "$folder/dead link"
    git -C "$folder" init -q
    git -C "$folder" -c user.name=Demo -c user.email=demo@example.invalid commit -q --allow-empty -m mine
    chmod 640 "$folder/a.md"
}
sums() { (cd "$1" && find . -printf '%M %T@ %p -> %l\n' | sort && find . -type f -print0 | sort -z | xargs -0 sha256sum); }
# A copy gives folders and links a new time. Every file keeps its own.
copied() { sums "$1" | sed -E 's/^([dl][^ ]*) [0-9.]+ /\1 /' | sort; }
# Agents, commands and history all know this folder, and the history lies outside it.
settled() {
    local folder=$1 seen
    [ "$(realpath .slopmeister/vault)" = "$folder" ] || fail "agents use $(realpath .slopmeister/vault) and not $folder"
    seen=$(git --git-dir .local/share/slop/cellar.git config core.worktree) || fail 'there is no history'
    [ "$(realpath "$seen")" = "$folder" ] || fail "the history belongs to $seen and not to $folder"
    ikarus mainframe log >/dev/null || fail 'the commands do not find the notes'
}

# The folder for the notes: made or taken, asked for once, and moved with one command.
notes() {
    local folder=$HOME/Mainframe
    # Without Git the folder comes first, and the next run adds the history.
    fresh
    ikarus onboard >"$out.run"
    grep -q 'history waits for Git' "$out.run" || fail 'nobody says that the history waits for Git'
    [ -f "$folder/README.md" ] || fail 'there are no first notes without Git'
    [ ! -e .local/share/slop/cellar.git ] || fail 'a history without Git'
    PATH=/opt/git:$PATH
    ikarus onboard >/dev/null
    settled "$folder"
    fresh
    ikarus onboard >"$out.run"
    grep -q 'nobody was asked' "$out.run" || fail 'the set-up does not say that nobody was asked'
    [ -f "$folder/README.md" ] || fail 'there are no first notes'
    settled "$folder"
    everything >"$out.first"
    ikarus onboard >/dev/null
    everything >"$out.second"
    diff "$out.first" "$out.second" || fail 'the second run changed something'
    # A folder that is there stays as it is, whatever lies in it.
    fresh
    notes_of_a_person "$folder"
    sums "$folder" >"$out.mine"
    ikarus onboard >/dev/null
    sums "$folder" | diff "$out.mine" - || fail 'the folder of the person changed'
    settled "$folder"
    # A person answers, and no later run asks again.
    fresh
    folder="$HOME/My notes"
    notes_of_a_person "$folder"
    sums "$folder" >"$out.mine"
    answer \~/.local/share \~/'My notes'
    grep -q 'has to lie outside' "$out.asked" || fail 'a history inside the notes was not refused'
    sums "$folder" | diff "$out.mine" - || fail 'the folder that the person named changed'
    settled "$folder"
    answer
    ! grep -q 'Where should your notes live' "$out.asked" || fail 'the question came twice'
    # Another place later. The old folder stays.
    copied "$folder" >"$out.copy"
    ikarus mainframe place "$HOME/Later" >"$out.moved"
    grep -qF "$folder" "$out.moved" || fail 'the old folder is not named'
    settled "$HOME/Later"
    sums "$folder" | diff "$out.mine" - || fail 'the move changed the old folder'
    copied "$HOME/Later" | diff "$out.copy" - || fail 'the moved notes differ'
    fresh
    answer none
    [ ! -e Mainframe ] && [ ! -e .slopmeister/vault ] || fail 'a folder was made without notes'
    ikarus mainframe place >"$out.off"
    grep -q 'the mainframe is off' "$out.off" || fail 'the answer none did not switch the notes off'
    echo 'Notes: a new folder, a folder of a person, the question, a later move and none'
}
# One question about bots, then none. Who wants none reads of a bot only where the way to one is shown.
bots() {
    local config=.config/ikarus/config.toml question='Do you want bots?' way='run ikarus onboard --bot NAME PLANETS'
    fresh
    ikarus onboard >"$out.run"
    grep -q 'No bot was chosen without a question, nobody was asked' "$out.run" || fail 'the set-up does not say that it chose no bot'
    grep -qx 'bots = false' "$config" || fail 'the answer is not in the settings'
    everything >"$out.first"
    ikarus onboard >"$out.again"
    everything | diff "$out.first" - || fail 'the second run changed something'
    grep -qF "$way" "$out.again" || fail 'the way to a bot is not shown'
    ! grep -iE 'bot:|dispatcher' "$out.run" "$out.again" || fail 'a text names a bot that is not there'
    if ORCA_TERMINAL_HANDLE=term_demo ikarus mail send --subject demo --body text >"$out.mail"; then fail 'a mail without a reader was sent'; fi
    grep -q 'the last message of your chat' "$out.mail" || fail "the mail says: $(cat "$out.mail")"
    # A person is asked once.
    fresh
    answer none
    [ "$(grep -cF "$question" "$out.asked")" = 1 ] || fail 'the person was not asked once about bots'
    grep -qx 'bots = false' "$config" || fail 'the answer of the person is not in the settings'
    answer
    ! grep -qF "$question" "$out.asked" || fail 'the question about bots came twice'
    # A bot later, and a computer with one from the start.
    ikarus onboard --bot Dispatcher example-app >"$out.run"
    grep -qx 'bots = true' "$config" || fail 'the bot did not switch the setting on'
    fresh
    ikarus onboard --bot Dispatcher example-app >"$out.run"
    grep -q "bot create --offer --name 'Dispatcher'" "$out.run" || fail 'the bot is not in the list of steps'
    ! grep '^bots = ' "$config" || fail 'a computer with a bot got a line about bots'
    answer none
    ! grep -qF "$question" "$out.asked" || fail 'a computer with a bot was asked about bots'
    echo 'Bots: none without a question, one question, one later and one from the start'
}

# Runs the set-up in a terminal and types these lines. All other questions get Enter.
answer() {
    printf '%s\n' "$@" '' '' '' | script -qec 'ikarus onboard' /dev/null >"$out.asked" 2>&1 || { cat "$out.asked"; fail "the set-up fails after the answer $*"; }
}

# Kills the move at each call that writes. An agent then writes a note where it knows its folder, and the same command finishes.
moved() {
    PATH=/opt/git:$PATH
    local calls=mkdir,rename,renameat,renameat2,symlink,symlinkat,unlink,unlinkat,rmdir,chmod,fchmod,openat,write,copy_file_range,utimensat
    local kind=$1 new="$HOME/Main frame" agents=$HOME/.slopmeister/vault old=$HOME/.slop/cellar call n code count=0
    if [ "$kind" = agents ]; then old=$agents; fi
    before() {
        find "${HOME:?}" -mindepth 1 ! -path "$HOME/.local" ! -path "$HOME/.local/bin" ! -path "$HOME/.local/bin/*" \
            ! -path "$HOME/.local/share" ! -path "$HOME/.local/share/slop" ! -path "$HOME/.local/share/slop/current" \
            ! -path "$HOME/.local/share/slop/releases" ! -path "$HOME/.local/share/slop/releases/*" -delete
        notes_of_a_person "$old"
        copied "$old" >"$out.mine"
        mkdir -p .config/ikarus
        printf '# mine\n[paths]\nsessions = "~/s"\n' >.config/ikarus/config.toml
        [ "$kind" = agents ] || ikarus mainframe init >/dev/null
    }
    fresh
    before
    strace -qq -y -e signal=none -o "$out.trace" -e trace="$calls" "$HOME/.local/bin/ikarus" mainframe place "$new" >/dev/null
    copied "$new" | diff "$out.mine" - || fail 'the move changed the notes'
    awk '{ call = $0; sub(/\(.*/, "", call); n[call]++ }
        call == "openat" && !/O_CREAT|O_TMPFILE/ { next }
        call == "write" && /^write\([12],|^write\(1</ { next }
        { print call, n[call] }' "$out.trace" >"$out.stops"
    [ "$(wc -l <"$out.stops")" -gt 20 ] || fail 'the record of the calls is too short'
    while read -r call n; do
        before
        code=0
        (strace -qq -o /dev/null -e trace="$call" -e inject="$call:signal=KILL:when=$n" \
            "$HOME/.local/bin/ikarus" mainframe place "$new"; exit $?) >/dev/null 2>&1 || code=$?
        [ "$code" = 137 ] || fail "no stop of the move at $call $n, the answer was $code"
        if [ -d "$agents" ]; then echo late >"$agents/late.md"; else echo late >"$old/late.md"; fi
        ikarus mainframe place "$new" >"$out.run" 2>&1 || fail "no move after a stop at $call $n: $(cat "$out.run")"
        [ "$(cat "$new/late.md" 2>/dev/null)" = late ] || fail "the late note is gone after a stop at $call $n"
        rm "$new/late.md"
        copied "$new" | diff "$out.mine" - || fail "other notes after a stop at $call $n"
        [ -z "$(find . -maxdepth 2 -name '*ikarus-move*')" ] || fail "a leftover after a stop at $call $n"
        settled "$new"
        count=$((count + 1))
    done <"$out.stops"
    echo "Move of the folder of the $kind stopped and finished at all $count calls that write, with a new note each time"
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
