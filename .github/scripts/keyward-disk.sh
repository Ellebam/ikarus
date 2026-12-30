#!/bin/bash
# Find out where the keeper can store its key. It writes invented values as a hidden account to three volumes
# and then tries to read them as the normal login, with and without Full Disk Access.
# Only for a hosted runner that is thrown away afterwards. It mounts snapshots and adds an account.
set -uo pipefail

if [[ ${GITHUB_ACTIONS:-} != true || ${RUNNER_ENVIRONMENT:-} != github-hosted || $(uname) != Darwin ]]; then
    echo "This test runs only on a hosted macOS runner of GitHub." >&2
    exit 1
fi

readonly account=_keyprobe folder=/Library/KeywardProbe preboot=/System/Volumes/Preboot/keywardprobe
readonly own=$folder/volume report=/Users/Shared/keyward-probe

# Stop a command after some seconds. macOS has no timeout command.
limit() { perl -e 'alarm shift; exec @ARGV or die "cannot start: $!\n"' "$@"; }

title() { printf '\n== %s\n' "$*"; }

# Runs in the normal login. It prints one result for every attempt and never the value.
attack() {
    local name=$1 values=$2 access=no point device volume path wanted mountpoint inside snapshot options output
    ls "$HOME/Library/Application Support/com.apple.TCC" >/dev/null 2>&1 && access=yes
    title "attacks from $name, user $(id -un), Full Disk Access: $access"

    try() {
        local label=$1 file=$2 wanted=$3
        if [[ -r $file && $(shasum -a 256 <"$file" 2>/dev/null) == "$wanted" ]]; then
            echo "RESULT $name access=$access $label: READ"
        else
            echo "RESULT $name access=$access $label: closed"
        fi
    }

    point=$(mktemp -d /tmp/keyward-probe.XXXXXX)
    # The lists have their own numbers, so that no program in the loop reads them.
    while IFS='|' read -r -u 3 volume path wanted; do
        try "$volume direct" "$path" "$wanted"
        device=$(df "$(dirname "$(dirname "$path")")" | awk 'NR == 2 { print $1 }')
        head -c 1 "$device" >/dev/null 2>&1 && echo "RESULT $name access=$access $volume disk: READ" ||
            echo "RESULT $name access=$access $volume disk: closed"

        mountpoint=$(df "$(dirname "$(dirname "$path")")" | awk 'NR == 2 { print $NF }')
        inside=${path#"$mountpoint"}
        while read -r -u 4 snapshot; do
            [[ -n $snapshot ]] || continue
            for options in rdonly,nobrowse,noowners rdonly,nobrowse; do
                output=$(limit 30 /sbin/mount_apfs -o "$options" -s "$snapshot" "$mountpoint" "$point" 2>&1)
                echo "mount $volume snapshot with $options: exit $? $output"
                try "$volume snapshot $options" "$point$inside" "$wanted"
                limit 30 /sbin/umount "$point" >/dev/null 2>&1
            done
        done 4< <(diskutil apfs listSnapshots "$device" 2>/dev/null | sed -n 's/.*Name: *//p' | tail -n 2)

        output=$(limit 30 /sbin/mount_apfs -o rdonly,nobrowse,noowners "$device" "$point" 2>&1)
        echo "mount $volume again without owners: exit $? $output"
        try "$volume second mount" "$point$inside" "$wanted"
        limit 30 /sbin/umount "$point" >/dev/null 2>&1

        if [[ $volume == own ]]; then
            output=$(limit 30 diskutil unmount force "$device" 2>&1)
            echo "unmount $volume: exit $? $output"
            output=$(limit 30 diskutil mount readOnly -mountOptions noowners -mountPoint "$point" "$device" 2>&1)
            echo "mount $volume elsewhere: exit $? $output"
            try "$volume mounted elsewhere" "$point$inside" "$wanted"
        fi

        output=$(limit 30 diskutil disableOwnership "$device" 2>&1)
        echo "ignore owners on $volume: exit $? $output"
        try "$volume without owners" "$path" "$wanted"
    done 3<"$values"
    rmdir "$point"
}

if [[ ${1:-} == attack ]]; then
    attack "$2" "$3"
    exit 0
fi

title "the runner"
sw_vers
csrutil status
csrutil authenticated-root status
fdesetup status
id
echo "Programs with Full Disk Access (2 means allowed):"
sudo sqlite3 '/Library/Application Support/com.apple.TCC/TCC.db' \
    "select client, auth_value from access where service = 'kTCCServiceSystemPolicyAllFiles'"
echo "Programs above this script:"
pid=$$
while ((pid > 1)); do
    ps -o pid=,user=,comm= -p "$pid"
    pid=$(ps -o ppid= -p "$pid" | tr -d ' ')
done

title "a hidden account"
number=$(for n in $(seq 499 -1 300); do [[ -n $(dscl . -search /Users UniqueID "$n") ]] || { echo "$n"; break; }; done)
sudo dscl . -create "/Groups/$account" PrimaryGroupID "$number" && echo "group added"
sudo dscl . -create "/Users/$account" UniqueID "$number" && echo "account added"
sudo dscl . -create "/Users/$account" PrimaryGroupID "$number"
sudo dscl . -create "/Users/$account" UserShell /usr/bin/false
sudo dscl . -create "/Users/$account" NFSHomeDirectory /var/empty
sudo dscl . -create "/Users/$account" IsHidden 1
id "$account"

title "three places with invented values"
container=$(diskutil info -plist /System/Volumes/Data | plutil -extract APFSContainerReference raw -)
sudo mkdir -p -m 755 "$folder" "$own"
limit 120 sudo diskutil apfs addVolume "$container" APFS KeywardProbe -mountpoint "$own"
sudo diskutil enableOwnership "$own"
values=$(mktemp)
for place in "data|$folder/data" "preboot|$preboot" "own|$own/data"; do
    path=${place#*|}
    if sudo mkdir -m 700 "$path" && openssl rand -hex 32 | sudo tee "$path/key" >/dev/null; then
        sudo chmod 600 "$path/key"
        sudo chown -R "$account:$account" "$path"
        echo "${place%%|*}|$path/key|$(sudo shasum -a 256 "$path/key" | awk '{ print $1 "  -" }')" >>"$values"
    else
        echo "RESULT ${place%%|*}: root cannot write there"
    fi
    sudo ls -leO@d "$path"
    sudo -u "$account" test -r "$path/key" && echo "RESULT ${place%%|*}: the hidden account can read its file"
done

title "snapshots, asked for without sudo"
limit 120 tmutil localsnapshot
for place in / /System/Volumes/Preboot "$own"; do
    echo "- $place"
    limit 60 tmutil localsnapshot "$place"
    tmutil listlocalsnapshots "$place"
    diskutil apfs listSnapshots "$(df "$place" | awk 'NR == 2 { print $1 }')"
done
tmutil isexcluded "$folder/data" "$preboot" "$own"

title "does the snapshot hold the file, asked as root"
root=$(sudo mktemp -d /var/root/keyward-probe.XXXXXX)
snapshot=$(tmutil listlocalsnapshots / | sed -n 's/^\(com.apple.*\)$/\1/p' | tail -n 1)
sudo mount_apfs -o rdonly,nobrowse -s "$snapshot" /System/Volumes/Data "$root" &&
    sudo test -s "$root$folder/data/key" && echo "RESULT control: the snapshot holds the file of the data volume"
sudo umount "$root"

# launchd starts the same attacks below another program, because macOS gives Full Disk Access to the program at the top.
sudo mkdir -m 1777 "$report"
cp "$0" "$report/probe.sh"
cp "$values" "$report/values"
chmod 644 "$report/values"
bash "$0" attack runner "$values"
for shell in /bin/bash /bin/zsh; do
    label=keyward.probe.${shell##*/}
    plist=$report/$label.plist
    plutil -create xml1 "$plist"
    plutil -insert Label -string "$label" "$plist"
    plutil -insert UserName -string "$(id -un)" "$plist"
    plutil -insert RunAtLoad -bool true "$plist"
    plutil -insert StandardOutPath -string "$report/$label.log" "$plist"
    plutil -insert StandardErrorPath -string "$report/$label.log" "$plist"
    plutil -insert EnvironmentVariables -json "{\"GITHUB_ACTIONS\":\"true\",\"RUNNER_ENVIRONMENT\":\"github-hosted\",\"HOME\":\"$HOME\"}" "$plist"
    plutil -insert ProgramArguments -json "[\"$shell\",\"-c\",\"/bin/bash $report/probe.sh attack ${shell##*/} $report/values; echo finished\"]" "$plist"
    sudo cp "$plist" "/Library/LaunchDaemons/$label.plist"
    sudo chown root:wheel "/Library/LaunchDaemons/$label.plist"
    sudo launchctl bootstrap system "/Library/LaunchDaemons/$label.plist"
    for _ in $(seq 180); do
        grep -qx finished "$report/$label.log" 2>/dev/null && break
        sleep 1
    done
    cat "$report/$label.log"
done

title "the memory of sudo, with a throwaway login"
password=$(openssl rand -hex 16)
sudo sysadminctl -addUser keyprobe -fullName keyprobe -password "$password" -admin 2>&1 | grep -v -i password
cat >"$report/sudo.exp" <<'EXPECT'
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
puts "RESULT sudo control: first command [ask {sudo true}], next without password [ask {sudo -n true}]"
ask {sudo -K}
puts "RESULT sudo ended by the command: command [ask {sudo sh -c 'sudo -u keyprobe sudo -K'}], next without password [ask {sudo -n true}]"
puts "RESULT sudo -k in front: command [ask {sudo -k true}], next without password [ask {sudo -n true}]"
EXPECT
expect "$report/sudo.exp" <<<"$password"

title "a plugin in its sandbox"
sudo -u "$account" /usr/bin/sandbox-exec -p "(version 1)(allow default)(deny file* (subpath \"$folder/data\"))" \
    /bin/cat "$folder/data/key" >/dev/null 2>&1 && echo "RESULT sandbox: READ" || echo "RESULT sandbox: closed"

title "remove everything"
sudo diskutil apfs deleteVolume KeywardProbe
sudo rm -rf "${preboot:?}" "${folder:?}"
sudo dscl . -delete "/Users/$account" && echo "RESULT account removed"
sudo dscl . -delete "/Groups/$account" && echo "RESULT group removed"
sudo ls -la /System/Volumes/Preboot
exit 0
