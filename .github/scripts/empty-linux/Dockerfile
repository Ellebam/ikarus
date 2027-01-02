# An empty Linux with a login. strace only stops the set-up at a chosen step. Git lies where only the parts about the notes look for it.
FROM ubuntu:26.04
RUN apt-get update -qq \
    && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends \
        dbus-user-session git libpam-systemd openssh-client strace systemd systemd-sysv >/dev/null \
    && mkdir -p /opt/git /var/lib/systemd/linger \
    && mv /usr/bin/git /opt/git/git \
    && for n in 1 2 3 4 5 6 7 8 9 10 11 12 13; do \
        useradd -m -s /bin/bash "demo$n" && touch "/var/lib/systemd/linger/demo$n"; done
COPY play.sh /opt/play.sh
CMD ["/sbin/init"]
