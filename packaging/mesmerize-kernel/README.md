# linux-mesmerize

CachyOS' kernel (`linux-cachyos-deckify` 7.4.0-6: their source, their patches, their settings) with two things put right.
It installs beside the one from CachyOS; both stay in the boot menu.

**sched_ext did not register.** Every start said `sched_ext: Failed to register kfunc sets (-22)`, and no scx scheduler could be
loaded. CachyOS builds the kernel with `-O3`. In `kernel/sched/build_policy.c` that makes the compiler change the way one function,
`scx_bpf_error_bstr`, takes its arguments; `pahole` then leaves the function out of the kernel's type information (BTF); one
missing function makes the kernel refuse the whole set. `0001` builds that one file with `-O2`, as the kernel does without CachyOS' option.

**`virt/tdx: TDX not supported by the host platform`** on every computer with an AMD processor. TDX protects virtual machines on
Intel servers. It is built into the kernel, not a module, so there is nothing to disable at run time: it has to be left out when building.

Two differences come with building it for everybody: x86-64-v3 instead of "the processor of the computer that builds"
(`X86_NATIVE_CPU`), and compressed debug information while building (the result is the same).

Build (about an hour; 27 GB, all in RAM, more than one RAM disk may give one user, so it gets a RAM disk of its own):

    FAKEROOTDONTTRYCHOWN=1 MZ_JOBS=8 unshare --map-current-user --keep-caps -m bash -c \
      'mount -t tmpfs -o size=40G,mode=1777 none /dev/shm && exec bash scripts/build-package.sh mesmerize-kernel'

`vmlinuz-test` appears beside the logs as soon as the kernel itself is built, for a first start in a virtual machine.

Credits: CachyOS (Peter Jung, Vasiliy Stelmachenok, Piotr Gorski and others), <https://github.com/CachyOS/linux-cachyos>. GPL-2.0-only.
