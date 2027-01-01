"""Starts one program in an empty home, without anything of the job in its environment."""
import os
import signal
import sys

home, log, program = sys.argv[1:4]
user = os.environ["USER"]
env = {
    "HOME": home,
    "CFFIXED_USER_HOME": home,
    "USER": user,
    "LOGNAME": user,
    "SHELL": "/bin/zsh",
    "LANG": "en_US.UTF-8",
    "PATH": "/usr/bin:/bin:/usr/sbin:/sbin",
    "TMPDIR": os.environ["TMPDIR"],
}
out = os.open(log, os.O_WRONLY | os.O_CREAT | os.O_APPEND, 0o600)
os.dup2(out, 1)
os.dup2(out, 2)
os.chdir(home)
if os.environ.get("IKARUS_OWN_SESSION"):
    os.setsid()
else:
    # The limit stays with the program after the change below, and ends it when it hangs.
    signal.alarm(20)
os.execve(program, [program, *sys.argv[4:]], env)
