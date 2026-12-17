# Rustoleum

An independent Linux desktop project based on [System76 COSMIC Epoch 1.12.0](https://github.com/pop-os/cosmic-epoch/tree/8653f82a0094894ef69c685923e5f78371b70f8c). This starting point includes the original upstream Git tag, a new local `main` branch and a [fullscreen Steam launcher](extras/gamescope-desktop/README.md) for testing from an existing KDE or COSMIC desktop.

The shell redesign, native HDR path and a distinct Rustoleum login session are still to be built. The launcher works independently of the Rustoleum build. Installing it creates no login sessions.

## Sources

The offline snapshot includes the top-level tree, a shallow history boundary and [30 pinned component references](docs/epoch-1.12.0-pins.txt). The setup program normally completes the parent history and initializes components. For an offline check or a retry from this directory, use the following commands.

```bash
bash scripts/prepare-rustoleum.sh --check
bash scripts/prepare-rustoleum.sh
```

The second command downloads component repositories and their dependencies declared as submodules. Budget storage for the wallpaper, icon and other repositories. It does not run a build, pull moving component tips, install the desktop, replace a display manager or push. Use `--history-only` to complete parent history without component downloads. The initial setup guard stops on local component edits and pin changes. After development begins, manage pins and local branches with Git directly.

See the [upstream build notes](README.upstream.md) and [trademark policy](TRADEMARK.md). Original licenses, copyrights and attribution remain with each component. Review each component's license before redistribution. Original automation and issue templates are archived under `docs/upstream-github/` so an initial push does not activate upstream workflows.

## Local development

Start private branches in components before edits. A top-level commit records submodule commit IDs only. Keep their patches in this repository until you provide your own component origins or vendor the changed components with license notices.

```bash
git -C cosmic-comp switch -c rustoleum/display
# After editing and committing inside cosmic-comp
mkdir -p patches
base=$(git rev-parse HEAD:cosmic-comp)
git -C cosmic-comp format-patch --stdout "$base"..HEAD > patches/cosmic-comp.mbox
git add patches/cosmic-comp.mbox
```

Review the patch before committing. Keep the public base pointer until every referenced commit is fetchable. To reproduce those local commits on a clean branch at that base, use `git -C cosmic-comp am ../patches/cosmic-comp.mbox`. No empty patch series should be committed.

## Publish later

With a full parent history, review `git status`, the committed files and component pointers. Sign into GitHub CLI under an account with permission to create the repository. When ready, run once from this checkout.

```bash
gh repo create TheAssFoundation/Rustoleum --private --source=. --remote=origin --push
```

This creates an independent GitHub repository with the original Git ancestry. Use `--public` only if ready to release. No origin was configured by the local setup. The upstream push URL is disabled.

## Desktop milestones

1. **Baseline** · Run the [comparison checklist](extras/gamescope-desktop/README.md) with the current kernel and existing desktop first. Do not combine a new kernel, compositor and GPU stack in one comparison.
2. **Shell** · Begin with the panel, launchers, workspace view, settings and keyboard navigation. Give the new session a unique name, icon, configuration directory and startup entry. Stage files in a package root. Keep KDE, stock COSMIC and the login manager available. Register a Rustoleum entry only after its real startup command and components pass an isolated session test.
3. **VRR** · Preserve [upstream adaptive sync policy](https://github.com/pop-os/cosmic-comp/blob/0681eaf68324d2afd8cac175d1e10a22b7d34cdf/src/backend/kms/mod.rs#L1213-L1248) and the [KMS presentation path](https://github.com/pop-os/cosmic-comp/blob/0681eaf68324d2afd8cac175d1e10a22b7d34cdf/src/backend/kms/surface/mod.rs#L407-L418). Test fixed and changing frame times at 4K120 in direct and composited presentation, then with another monitor and after suspend.
4. **HDR** · Audit Wayland color management and metadata, Vulkan surface formats and color spaces, linear blending of SDR and HDR content, output transfer function, SDR reference white, display metadata and fallback on unsupported sinks. A [10-bit buffer](https://github.com/pop-os/cosmic-comp/blob/0681eaf68324d2afd8cac175d1e10a22b7d34cdf/src/backend/kms/device.rs#L782-L783) alone cannot establish HDR output. Include captures, overlay planes, monitor hotplug, mixed outputs and a failed modeset rollback. Keep experimental controls opt-in until measured.
5. **Qualification** · Compare the same client, game, scene, driver, display mode, controller and kernel on each desktop. Only after that repeat on a separately qualified kernel. Save per-run evidence and retain a known-good login route.
