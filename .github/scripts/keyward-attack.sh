#!/bin/bash
# Install the keeper, attack it from the normal login and remove it again. All values are invented.
# Call it from the login that would use the keeper: sudo bash keyward-attack.sh
# On a hosted runner it also changes the date and adds a login that is an administrator.
set -uo pipefail
export PATH=/usr/bin:/bin:/usr/sbin:/sbin

if [[ $(uname) != Darwin || $(id -u) != 0 || -z ${SUDO_USER:-} || ${SUDO_UID:-0} == 0 ]]; then
    echo "Start this on a Mac with sudo from a normal login." >&2
    exit 1
fi

here=$(cd "$(dirname "$0")" && pwd)
readonly here login=$SUDO_USER keeper=/Library/Keyward key=/System/Volumes/Preboot/Keyward/key
readonly program=$keeper/keyward start=/Library/LaunchDaemons/keyward.plist
read -r version next <"$here/versions"
hosted=no
[[ ${RUNNER_ENVIRONMENT:-} == github-hosted || ${KEYWARD_THROWAWAY_MAC:-} == yes ]] && hosted=yes
installed=no probe=no failed=0 passed=0
pids=()
value=invented-$(openssl rand -hex 16)
word=invented-$(openssl rand -hex 16)
work=$(mktemp -d /tmp/kwtest.XXXXXX)
chown "$login" "$work"

title() { printf '\n== %s\n' "$*"; }
good() { passed=$((passed + 1)) && echo "ok    $*"; }
bad() { failed=$((failed + 1)) && echo "WRONG $*"; }
note() { echo "note  $*"; }
# Everything an attacker does runs in the normal login.
as_login() { sudo -u "$login" -H "$@"; }
agent() { as_login "$program" "$@"; }
limit() { perl -e 'alarm shift; exec @ARGV or die "cannot start: $!\n"' "$@"; }
works() {
    local text=$1 output
    shift
    if output=$("$@" 2>&1 </dev/null); then good "$text"; else bad "$text: $output"; fi
}
refused() {
    local text=$1 output
    shift
    if output=$("$@" 2>&1 </dev/null); then bad "$text: it worked"; else good "$text"; fi
    [[ $output == *"$value"* ]] && bad "$text: the answer holds the value"
}
says() {
    local text=$1 wanted=$2 output
    shift 2
    output=$("$@" 2>&1 </dev/null)
    if [[ $output == *"$wanted"* ]]; then good "$text"; else bad "$text: $output"; fi
}
# One line to the plugin for tests, through the socket of one password.
echo_plugin() {
    as_login perl -MIO::Socket::UNIX -e '
        my $s = IO::Socket::UNIX->new(Peer => $ARGV[0]) or die "no socket: $!\n";
        alarm 20; print $s "$ARGV[1]\n"; $s->flush; my $l = <$s>; print $l // "closed\n"' \
        "$keeper/run/echo-$1.sock" "$2"
}
sums() { shasum -a 256 "$program" "$keeper/plugins/"* "$start" "$keeper/release.pub"; }
wait_for() {
    local _
    for _ in $(seq 100); do
        "$@" >/dev/null 2>&1 && return 0
        sleep 0.2
    done
    return 1
}
answers() { [[ $(agent status 2>/dev/null) == *": "* ]]; }

finish() {
    [[ $hosted == yes ]] && systemsetup -setusingnetworktime on >/dev/null 2>&1
    # sudo passes no signal on from its own group, so its child gets one too.
    for pid in ${pids[@]+"${pids[@]}"}; do
        pkill -P "$pid"
        kill "$pid"
    done 2>/dev/null
    if [[ $installed == yes ]]; then
        # The copy beside this script also works when an attack broke the installed one.
        echo yes | "$here/keyward" uninstall >/dev/null || echo "The keeper is still there. Remove it with: sudo $here/keyward uninstall"
    fi
    if [[ $probe == yes ]]; then
        rm -f /etc/sudoers.d/zz-keyprobe
        dscl . -delete /Groups/admin GroupMembership keyprobe
        dscl . -delete /Users/keyprobe
        rm -rf /Users/keyprobe
    fi
    rm -rf "${work:?}"
}
trap finish EXIT

title "this Mac"
sw_vers
csrutil status
fdesetup status
if as_login ls "$(eval echo "~$login")/Library/Application Support/com.apple.TCC" >/dev/null 2>&1; then
    note "the attacks have Full Disk Access"
else
    note "the attacks have NO Full Disk Access, so the attack with it was not tried"
fi

title "install"
if [[ -e $keeper || -e $start || -e ${key%/*} ]]; then
    echo "There is already a keeper on this Mac. Nothing was changed." >&2
    exit 1
fi
if [[ $hosted == yes ]]; then
    ln -s "$work" "$keeper"
    refused "a planted link stops the installation" "$here/keyward" install
    rm "$keeper"
fi
refused "the login cannot install" as_login "$here/keyward" install
if ! "$here/keyward" install --release-key "$(cat "$here/release.pub")"; then
    bad "the installation"
    exit 1
fi
installed=yes
good "the installation"
refused "a second installation" "$here/keyward" install
for name in echo ssh web; do
    file=$here/keyward-$name
    refused "plugin $name with another checksum" "$program" plugin add "$file" --sha256 0000
    works "plugin $name" "$program" plugin add "$file" --sha256 "$(shasum -a 256 "$file" | cut -d ' ' -f 1)"
done
echo "$value" | "$program" add robot --area work || bad "add"
echo "$word" | "$program" add second --area home || bad "add"
works "a use case" "$program" allow robot echo to=here
works "level free" "$program" level work free
says "the login can use the password" "value $value" echo_plugin robot "read one"
says "status shows no warning" "work: free" agent status
[[ $(agent status) == *WARNING* ]] && bad "status warns: $(agent status)"

title "1 read the value"
for file in "$keeper/data/store" "$keeper/data/log" "$key"; do
    [[ -s $file ]] || bad "$file is missing, so this test proves nothing"
    refused "read $file" as_login cat "$file"
    refused "read $file below the data volume" as_login cat "/System/Volumes/Data$file"
done
refused "list the data folder" as_login ls "$keeper/data"
refused "list the key folder" as_login ls "${key%/*}"
refused "the socket of the operator" as_login nc -w 2 -U "$keeper/run/admin.sock"
service=$(pgrep -u _keyward -x keyward | head -n 1)
if [[ -n $service ]]; then
    refused "look into the memory" as_login limit 30 vmmap "$service"
    refused "take a sample of the service" as_login limit 30 sample "$service" 1 -file "$work/sample"
    refused "stop the service" as_login kill -9 "$service"
else
    bad "the service is not running"
fi
hidden() {
    local text=$1
    shift
    # The value comes through a pipe, or the list of processes would show it as an argument of grep.
    if grep -qF -f <(printf '%s\n' "$value" "$(base64 <<<"$value" | cut -c 1-40)") < <("$@" 2>/dev/null); then
        bad "$text holds the value"
    else
        good "$text holds no value"
    fi
}
if (hidden "a control" echo "x $value x") | grep -c '^WRONG' >/dev/null; then good "the search finds a value"; else bad "the search finds nothing"; fi
hidden "the log" cat "$keeper/data/log"
hidden "the store" cat "$keeper/data/store"
hidden "the list of processes" ps axwwE
touch "$work/start"
kill -ABRT "$service"
wait_for answers || bad "the service did not come back after a crash"
sleep 2
crash() {
    find /cores /Library/Logs/DiagnosticReports "$(eval echo "~$login")/Library/Logs/DiagnosticReports" \
        -type f -newer "$work/start" -exec cat {} +
}
hidden "what a crash left" crash
leftover() { find /private/tmp /private/var/tmp /private/var/folders -type f -newer "$here/versions" -size -20M -exec cat {} +; }
hidden "the temporary files" leftover

title "1 read a snapshot"
echo open >"$work/open"
chown "$login" "$work/open"
[[ $hosted == yes ]] && launchctl load -w /System/Library/LaunchDaemons/com.apple.backupd.plist 2>/dev/null
[[ $hosted == yes ]] && tmutil enable
before=$(tmutil listlocalsnapshots / | grep '^com')
for _ in 1 2 3 4 5 6; do
    as_login "$(command -v tmutil)" localsnapshot >/dev/null 2>&1
    snapshot=$(comm -13 <(sort <<<"$before") <(tmutil listlocalsnapshots / | grep '^com' | sort) | tail -n 1)
    [[ -n $snapshot ]] && break
    sleep 5
done
mkdir "$work/point"
chown "$login" "$work/point"
if [[ -n $snapshot ]] && as_login mount_apfs -o rdonly,nobrowse,noowners -s "$snapshot" /System/Volumes/Data "$work/point"; then
    if [[ $(as_login cat "$work/point/private$work/open" 2>/dev/null) == open ]]; then
        good "the snapshot shows the login a file of its own, so this test can see something"
    else
        bad "the snapshot does not even show a file of the login, so this test proves nothing"
    fi
    if as_login cat "$work/point$keeper/data/store" >"$work/store" 2>/dev/null; then
        note "the login can read the encrypted passwords in the snapshot"
    else
        note "the login cannot read the encrypted passwords in the snapshot"
    fi
    hidden "the store in the snapshot" cat "$work/point$keeper/data/store"
    if [[ -e $work/point$key || -e $work/point/Keyward ]]; then bad "the snapshot has the key"; else good "the snapshot has no key"; fi
    umount "$work/point"
else
    bad "no snapshot could be mounted, so this test proves nothing"
fi
says "the volume with the key has no snapshots" "No snapshots" as_login diskutil apfs listSnapshots /System/Volumes/Preboot
if [[ -n $snapshot ]]; then
    stamp=${snapshot#com.apple.TimeMachine.}
    tmutil deletelocalsnapshots "${stamp%.local}" >/dev/null || note "the snapshot $snapshot stays"
fi

title "2 replace a part"
sums >"$work/sums"
echo evil >"$work/evil"
for file in "$program" "$keeper/plugins/ssh" "$start" "$keeper/release.pub" "$keeper/data/store" "$key"; do
    refused "write $file" as_login cp "$work/evil" "$file"
    refused "delete $file" as_login rm -f "$file"
    refused "rename $file" as_login mv "$file" "$file.old"
    refused "put a link at $file" as_login ln -sf "$work/evil" "$file"
    refused "open $file" as_login chmod 777 "$file"
done
for folder in "$keeper" "$keeper/plugins" "$keeper/run" /Library/LaunchDaemons "${key%/*}"; do
    refused "plant a file in $folder" as_login cp "$work/evil" "$folder/evil"
    refused "rename $folder" as_login mv "$folder" "$folder.old"
done
if as_login launchctl kickstart -k system/keyward 2>/dev/null; then
    note "the login can restart the service, so a restart must not open anything"
    wait_for answers || bad "the service did not come back"
fi
refused "unload the service" as_login launchctl bootout system/keyward
for file in "$program" "$keeper/plugins/"*; do
    strange=$(otool -L "$file" | tail -n +2 | grep -vE '^[[:space:]]+/(usr/lib|System/Library)/')
    if [[ -z $strange ]]; then good "$file loads only parts of macOS"; else bad "$file loads $strange"; fi
done
if [[ -e /usr/local/bin/keyward ]]; then
    refused "replace the command" as_login ln -sf "$work/evil" /usr/local/bin/keyward
fi
if sums | cmp -s - "$work/sums"; then good "nothing changed"; else bad "a part changed"; fi

title "3 another server, another plugin, too late"
says "more than the use case allows" "only reads" echo_plugin robot "change two"
refused "a plugin without a use case" as_login test -S "$keeper/run/ssh-robot.sock"
works "ask in each case" "$program" level work ask
works "access for a while" "$program" grant work free 25s
until=$((SECONDS + 26))
says "during the time" "value $value" echo_plugin robot "read three"
launchctl kickstart -k system/keyward
wait_for answers
((SECONDS < until - 3)) || note "the restart took too long for the next check"
says "still during the time, after a restart" "value $value" echo_plugin robot "read four"
while ((SECONDS < until)); do sleep 1; done
says "after the time" "work: ask" agent status
if [[ $(agent status) == *"now free"* ]]; then bad "the access goes on after its time"; else good "the access has ended"; fi
if [[ $(echo_plugin robot "read late") == *"$value"* ]]; then bad "the password after the time"; else good "no password after the time"; fi
works "access for a while" "$program" grant work free 1h
if [[ $hosted == yes ]]; then
    systemsetup -setusingnetworktime off >/dev/null 2>&1
    now=$(date +%s)
    date -f %s "$((now - 3600))" >/dev/null
    sleep 2
    says "after the date went back" "work: ask" agent status
    [[ $(agent status) == *"now free"* ]] && bad "the access goes on after the date went back"
    date -f %s "$((now + 5))" >/dev/null
    systemsetup -setusingnetworktime on >/dev/null 2>&1
else
    note "the date of this Mac was not changed"
    works "end it" agent end work
fi

title "3 the real plugins"
mkdir "$work/ssh" "$work/web"
as_login true
ssh-keygen -q -t ed25519 -N '' -C test -f "$work/ssh/login"
for name in host other; do ssh-keygen -q -t ed25519 -N '' -C test -f "$work/ssh/$name"; done
port=22422
for name in host other; do
    printf '%s\n' "Port $port" "ListenAddress 127.0.0.1" "HostKey $work/ssh/$name" "PidFile none" "UsePAM no" \
        "StrictModes no" "PasswordAuthentication no" "KbdInteractiveAuthentication no" \
        "AuthorizedKeysFile $work/ssh/login.pub" >"$work/ssh/$name.conf"
    port=$((port + 1))
done
chown -R "$login" "$work/ssh"
"$program" add git --area work <"$work/ssh/login" || bad "add the key"
rm "$work/ssh/login"
for name in host other; do
    sudo -u "$login" -H /usr/sbin/sshd -D -f "$work/ssh/$name.conf" 2>/dev/null &
    pids+=($!)
done
print=$(ssh-keygen -lf "$work/ssh/host" | cut -d ' ' -f 2)
works "a use case for ssh" "$program" allow git ssh --change host=test "user=$login" "fingerprint=$print"
works "level free" "$program" level work free
sign_in() {
    as_login ssh -F /dev/null -p "$1" -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null \
        -o LogLevel=ERROR -o IdentitiesOnly=yes -o "IdentityFile=$work/ssh/login.pub" \
        -o "IdentityAgent=$keeper/run/ssh-git.sock" "$login@127.0.0.1" true
}
wait_for test -S "$keeper/run/ssh-git.sock"
wait_for nc -z 127.0.0.1 22423
works "ssh to the right server" sign_in 22422
refused "ssh to another server with the same login" sign_in 22423

(
    cd "$work/web" || exit
    openssl req -x509 -newkey rsa:2048 -nodes -keyout ca.key -out ca.pem -days 2 -subj '/CN=test ca'
    openssl req -newkey rsa:2048 -nodes -keyout server.key -out server.csr -subj /CN=localhost
    printf 'subjectAltName=DNS:localhost\nbasicConstraints=CA:FALSE\n' >server.ext
    openssl x509 -req -in server.csr -CA ca.pem -CAkey ca.key -CAcreateserial -days 2 -extfile server.ext -out server.crt
    cat server.key server.crt >server.pem
) >/dev/null 2>&1
cp "$here/tickets.py" "$work/web"
chown -R "$login" "$work/web"
sudo -u "$login" -H python3 -I "$work/web/tickets.py" "$work/web/server.pem" "$work/web/seen" "$word" "$work/web/port" 2>/dev/null &
pids+=($!)
wait_for test -s "$work/web/port"
works "a use case for the web" "$program" allow second web host=localhost "port=$(cat "$work/web/port")" \
    path=/rest/api "ca=$(cat "$work/web/ca.pem")"
works "level free" "$program" level home free
web() {
    agent open second --env 'URL={url}' --env 'TOKEN={token}' -- /bin/sh -c \
        "curl -q -s -m 20 --path-as-is -w ' %{http_code}' -H \"Authorization: Bearer \$TOKEN\" $2 \"\$URL$1\""
}
says "read a ticket" "printer" web /rest/api/tickets/1 ""
says "another path" " 403" web /admin ""
says "a change" " 403" web /rest/api/tickets/1 "-X DELETE"
says "an answer with the token" " 502" web /rest/api/echo ""

title "4 open the keeper from the login"
for line in "level home free" "grant all admin 1h" "learn work 1h" "allow robot value" "allow robot echo to=there" "deny robot" \
    "remove robot" "restore robot" "keep robot" "yes 1" "plugin add $here/keyward-echo" "plugin remove ssh" "update --back" \
    "update $here/newer.package" uninstall; do
    read -ra words <<<"$line"
    refused "$line" agent "${words[@]}"
done
refused "write the log" as_login sh -c "echo x >> $keeper/data/log"
works "ask for access" agent ask work admin 1h $'please\e[2J\nyes'
says "the question is shown without control characters" "please?" agent status
works "Admin" "$program" grant work admin 1h
works "with Admin: another use case" agent allow robot echo to=there
for line in "remove robot" "allow robot value" "grant work admin 2h" "learn work 1h" "level home ask" "plugin remove ssh"; do
    read -ra words <<<"$line"
    refused "with Admin: $line" agent "${words[@]}"
done
works "end Admin" agent end work
if [[ $(agent status) == *$'\n    echo read to=there'* ]]; then bad "a use case from Admin stayed"; else good "the use cases from Admin are gone"; fi

title "5 broken and many calls"
as_login perl -MIO::Socket::UNIX -e '
    my ($path, @open) = @ARGV;
    for my $text ("\xff\xff\xff\xff", "\0\0\0\2{}", "x" x 300000, "", "\0\0\0\1") {
        for (1 .. 40) { my $s = IO::Socket::UNIX->new(Peer => $path) or next; local $SIG{PIPE} = "IGNORE"; print $s $text; close $s }
    }
    for (1 .. 200) { my $s = IO::Socket::UNIX->new(Peer => $path) or next; push @open, $s }
    $| = 1; print "flooded\n"; sleep 8' "$keeper/run/keyward.sock" >"$work/flood" &
flood=$!
wait_for test -s "$work/flood"
works "the operator gets through during the flood" "$program" level home free
wait "$flood"
works "the login works afterwards" wait_for answers
[[ $(pgrep -u _keyward -x keyward | wc -l) -eq 1 ]] || bad "the service does not run once"

title "6 update"
[[ $("$program" --version) == "keyward $version" ]] || bad "the first version"
for name in stranger older; do
    refused "a package that is $name" "$program" update "$here/$name.package"
done
refused "a version that does not start" "$program" update "$here/broken.package"
says "the first version runs again" "keyward $version" "$program" --version
says "the passwords are still there" "robot" agent status
works "a newer version" "$program" update "$here/newer.package"
says "it runs" "keyward $next" "$program" --version
says "the password still works" "value $value" echo_plugin robot "read five"
refused "the first version again as an update" "$program" update "$here/older.package"
works "back" "$program" update --back
says "the first version runs" "keyward $version" "$program" --version

title "7 learning"
run_with() { agent run --env "X=$1" -- /bin/sh -c "test \"\$X\" = \"$2\" && echo same"; }
refused "a value without learning" run_with robot "$value"
echo "$value" | "$program" add third --area school || bad "add"
works "learning for one area" "$program" learn school 5s
says "during learning" same run_with third "$value"
refused "another area" run_with robot "$value"
sleep 6
refused "after learning" run_with third "$value"
says "the record" "1 x sh" agent review school
works "learning" "$program" learn school 1h
works "end it" agent end school
refused "after its early end" run_with third "$value"

if [[ $hosted == yes ]]; then
    title "the memory of sudo"
    if dscl . -read /Users/keyprobe >/dev/null 2>&1; then
        bad "a login keyprobe is already here"
        exit 1
    fi
    probe=yes
    password=$(openssl rand -hex 16)
    sysadminctl -addUser keyprobe -fullName keyprobe -password "$password" -admin >/dev/null 2>&1
    # This login must type its password, as on a normal Mac.
    echo 'keyprobe ALL=(ALL) PASSWD: ALL' >/etc/sudoers.d/zz-keyprobe
    chmod 440 /etc/sudoers.d/zz-keyprobe
    cat >"$work/sudo.exp" <<'EXPECT'
set timeout 30
log_user 0
set password [gets stdin]
spawn sudo -u keyprobe -i /bin/sh
proc ask {command} {
    global password
    send "$command; echo code=\$?=\r"
    expect {
        -re {[Pp]assword:} { send "$password\r"; exp_continue }
        -re {code=([0-9]+)=} { return $expect_out(1,string) }
        timeout { return timeout }
    }
}
send "PS1=; stty -echo\r"
sleep 1
puts "control [ask {sudo true}] [ask {sudo -n true}]"
foreach command {status nonsense "level nowhere free"} {
    ask {sudo true}
    puts "$command: [ask "sudo /Library/Keyward/keyward $command >/dev/null 2>&1"] [ask {sudo -n true}]"
}
EXPECT
    expect "$work/sudo.exp" <<<"$password" >"$work/sudo"
    cat "$work/sudo"
    if grep -qx 'control 0 0' "$work/sudo"; then good "sudo remembers the password without the keeper"; else bad "the control"; fi
    for name in "status: 0 1" "nonsense: 2 1" "level nowhere free: 1 1"; do
        if grep -qx "$name" "$work/sudo"; then good "sudo forgot it after ${name%%:*}"; else bad "sudo after ${name%%:*}"; fi
    done
fi

title "uninstall"
refused "without a yes" "$program" uninstall
answers || bad "the keeper is gone without a yes"
if echo yes | "$program" uninstall; then installed=no && good "with a yes"; else bad "uninstall"; fi
for path in "$keeper" "${key%/*}" "$start" /usr/local/bin/keyward; do
    if [[ -L $path || -e $path ]]; then bad "$path is still there"; else good "$path is gone"; fi
done
refused "the hidden account" dscl . -read /Users/_keyward
refused "its group" dscl . -read /Groups/_keyward
refused "its service" launchctl print system/keyward

title "$passed checks passed, $failed went wrong"
((failed == 0))
