# Contributing to Mesmerize

**Everyone is welcome. Humans, bots, AI-assisted developers and independent contributors alike.**

Mesmerize is an independently maintained Linux desktop environment with an ambitious goal: delivering the best possible Linux experience for everyday desktop users, developers, gamers and creators.

We believe Linux should be beautiful, responsive, reliable and intuitive without requiring its users to become system administrators.

## Our Philosophy

- The software should adapt to the user, not the other way around.
- Intelligent defaults should eliminate unnecessary configuration.
- Backward compatibility should preserve functionality without imposing outdated conventions.
- Performance, reliability and visual refinement are equally important.
- Automation should eliminate repetitive maintenance.
- Every reported defect deserves consideration.
- Good engineering matters more than who or what wrote the code.

## AI-Assisted Contributions

Mesmerize explicitly welcomes contributions created with artificial intelligence, large language models, autonomous coding agents and other development tools.

We do not reject contributions simply because AI was involved.

All contributions are evaluated according to the same standards:

- Correctness.
- Security.
- Performance.
- Maintainability.
- Compatibility.
- Reproducibility.
- Verification.

Disclose significant AI assistance where applicable. Contributors remain responsible for the submitted code, its licensing and its behavior.

AI-generated code is neither automatically accepted nor automatically rejected.

**Show us that it works.**

## Ways to Contribute

You do not need to be an experienced programmer to help.

We welcome:

- Bug reports and reproducible test cases.
- Bug fixes and security improvements.
- Performance optimizations.
- Accessibility improvements.
- Hardware compatibility testing.
- Desktop usability improvements.
- Visual design, shaders and artwork.
- Documentation and translations.
- Packaging and installation improvements.
- Automated testing and regression coverage.
- Constructive criticism and feature proposals.

Small improvements are just as welcome as major architectural contributions.

## Reporting Bugs

When possible, include:

- Mesmerize version.
- Operating system and kernel version.
- Relevant hardware and driver information.
- Steps to reproduce the issue.
- Expected behavior.
- Actual behavior.
- Relevant logs, screenshots or recordings.

Remove credentials and sensitive personal information before submitting diagnostic material.

Incomplete bug reports are still welcome. We would rather know about a potential problem than discourage someone from reporting it.

## Submitting Changes

1. Create a branch for your contribution.
2. Keep changes focused and understandable.
3. Preserve existing functionality unless an intentional change is documented.
4. Follow the project's established architecture and coding conventions.
5. Run relevant tests.
6. Submit a pull request explaining the change, its purpose and verification results.

Clearly identify anything that remains incomplete, untested or uncertain.

Avoid unrelated modifications, unnecessary dependencies and duplicated implementations.

Changes to an upstream component (the compositor, Settings, applets and the others) are kept as patch series under [`packaging/`](packaging/), not as forks. [docs/UPSTREAM-UPDATES.md](docs/UPSTREAM-UPDATES.md) explains how a patch is added and checked; `scripts/verify-patches.sh` must pass.

## Engineering Standards

Mesmerize prioritizes native Linux development, efficient resource usage, coherent desktop integration and long-term maintainability.

Contributions should favor:

- One authoritative implementation per subsystem.
- Intelligent and coordinated defaults.
- Clear error reporting.
- Automatic recovery where appropriate.
- Minimal background resource consumption.
- Compatibility with established Linux applications and standards.
- Reversible and maintainable changes.

Do not silently suppress failures, conceal regressions or introduce unnecessary workarounds that make future maintenance harder.

## Testing and Evidence

A successful compilation is not sufficient evidence that a feature works.

Where applicable, provide:

- Automated test results.
- Reproduction steps.
- Before-and-after comparisons.
- Screenshots for visual changes.
- Recordings for animations and interactive behavior.
- Measurements for performance claims.
- Controlled failure tests for recovery features.

Clearly distinguish simulated, isolated and live-system testing.

Never fabricate results or weaken acceptance criteria to manufacture a passing test.

## Task Accountability

Outstanding requirements must not silently disappear.

Incomplete work, unresolved defects, blocked investigations and unverified implementations should be recorded in the project's persistent backlog, [BACKLOG.md](BACKLOG.md).

A partially implemented feature must be identified as such.

Transparency about limitations is valued more than an unsupported claim of completion.

## Security

Report potentially exploitable vulnerabilities privately through the repository's security reporting mechanism when available.

Do not publicly disclose credentials, private user information or sensitive vulnerability details before maintainers have had a reasonable opportunity to investigate.

Security improvements and responsible research are welcome.

## Licensing and Attribution

Respect all applicable project and upstream licenses.

Preserve copyright notices, contributor attribution and required licensing information.

Mesmerize builds upon the work of the wider open-source community, including COSMIC and numerous other Linux projects. Their contributions deserve recognition.

Only submit material that you have the right to contribute under the applicable license.

## Community Conduct

Treat contributors respectfully, regardless of experience, background, preferred development tools or choice of AI provider.

Technical disagreements are welcome. Personal harassment, discrimination and deliberate disruption are not.

Criticism should help improve the software rather than discourage participation.

## Our Goal

Mesmerize exists to make Linux an exceptional desktop operating environment.

We welcome anyone willing to help make it faster, prettier, more reliable, more accessible and easier to use.

Whether you contribute one line, an entire subsystem, a bug report or a useful idea, your contribution is appreciated.

**Built for the desktop. Open to everyone. Proven through engineering.**

---

**The Ass Foundation**

*Looks expensive. Costs nothing. Runs like Ass.*

**Assle — Smell Different.**
