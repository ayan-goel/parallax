"""Single-purpose runner for reviewed, pinned TS modules on Linux x86-64."""
import ctypes as c
import os
from pathlib import Path
import platform
import resource
import shutil
import subprocess
import tempfile

NODE = Path(shutil.which("node")).resolve()
LIB = Path("/lib/x86_64-linux-gnu")
RUNTIME = [NODE, Path("/lib64/ld-linux-x86-64.so.2")] + [
    LIB / name for name in ("libdl.so.2", "libstdc++.so.6", "libm.so.6",
                            "libgcc_s.so.1", "libpthread.so.0", "libc.so.6")
]


def checked(result):
    if result < 0:
        raise RuntimeError("Failed to install worker restrictions")
    return result


def restrict_files():
    # Landlock ABI 3 handles all file access rights through TRUNCATE.
    libc = c.CDLL(None)
    checked(libc.prctl(38, 1, 0, 0, 0))  # PR_SET_NO_NEW_PRIVS
    if libc.syscall(444, 0, 0, 1) < 3:
        raise RuntimeError("Linux Landlock ABI 3 required")
    handled = c.c_uint64((1 << 15) - 1)
    rules = checked(libc.syscall(444, c.byref(handled), 8, 0))

    class PathRule(c.Structure):
        _pack_ = 1
        _fields_ = [("allowed_access", c.c_uint64), ("parent_fd", c.c_int)]

    for path in RUNTIME:
        fd = os.open(path, os.O_PATH | os.O_CLOEXEC)
        # Only node and its ELF loader need execution rights.
        rule = PathRule(5 if path in RUNTIME[:2] else 4, fd)
        checked(libc.syscall(445, rules, 1, c.byref(rule), 0))
        os.close(fd)
    checked(libc.syscall(446, rules, 0))
    os.close(rules)


def restrict_calls():
    sec = c.CDLL("libseccomp.so.2")
    sec.seccomp_init.restype = c.c_void_p
    # ENOSYS also lets libc use clone instead of clone3 for runtime threads.
    ctx = c.c_void_p(sec.seccomp_init(0x00050026))
    if not ctx:
        raise RuntimeError("seccomp unavailable")
    allow = 0x7FFF0000

    def number(name):
        return checked(sec.seccomp_syscall_resolve_name(name.encode()))

    # No sockets, subprocesses, signals to other processes, or async I/O rings.
    for name in """
        execve exit exit_group brk mmap munmap mprotect madvise mremap
        openat read pread64 readv close write writev lseek fstat newfstatat
        statx readlink readlinkat access fcntl ioctl dup dup2 dup3 pipe2
        getpid gettid getppid getuid geteuid getgid getegid getcwd
        rt_sigaction rt_sigprocmask rt_sigreturn sigaltstack
        set_tid_address set_robust_list rseq arch_prctl prctl
        futex clock_gettime gettimeofday nanosleep clock_nanosleep
        epoll_create1 epoll_ctl epoll_wait epoll_pwait eventfd2 poll ppoll
        uname sysinfo prlimit64 getrlimit getrusage getrandom
        sched_yield sched_getaffinity
    """.split():
        checked(sec.seccomp_rule_add(ctx, allow, number(name), 0))

    class Filter(c.Structure):
        _fields_ = [("argument", c.c_uint), ("operation", c.c_uint),
                    ("mask", c.c_uint64), ("value", c.c_uint64)]

    # SCMP_CMP_MASKED_EQ on CLONE_THREAD
    thread = Filter(0, 7, 0x10000, 0x10000)
    checked(sec.seccomp_rule_add_array(ctx, allow, number("clone"), 1, c.byref(thread)))
    restrict_files()
    checked(sec.seccomp_load(ctx))


def enter_worker():
    for name, bound in (
        ("CPU", 3), ("AS", 1536 * 1024**2), ("FSIZE", 65536),
        ("NOFILE", 48), ("CORE", 0),
    ):
        resource.setrlimit(getattr(resource, "RLIMIT_" + name), (bound, bound))
    restrict_calls()


def run(script, data):
    if platform.system() != "Linux" or platform.machine() != "x86_64" or os.getuid() == 0:
        raise RuntimeError("Unprivileged Linux x86-64 required")
    cmd = [
        str(NODE), "--openssl-config=/nonexistent-parallax-config",
        "--jitless", "--no-warnings", "--max-old-space-size=96",
        "--permission", "--no-addons", "--disallow-code-generation-from-strings",
        "--experimental-vm-modules", "--input-type=module", "-e", script,
    ]
    # Launch from a single-threaded parent. Only stdio survives exec.
    with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
        p = subprocess.run(cmd, input=data, env={}, cwd="/", timeout=5,
                           stdout=out, stderr=err, preexec_fn=enter_worker)
        if p.returncode:
            err.seek(0)
            raise RuntimeError((p.returncode, err.read(1500)))
        out.seek(0)
        return out.read()
