# Security policy

The remapper uses CoreGraphics to change mouse events and send shortcuts.
On macOS 27.3, System & App Protection Override can grant much broader
control than m720ctl uses. Review the [permission scope](README.md#3-install-as-a-login-agent)
before approving a build. The optional `--watch` mode prints keyboard
keycodes as well as mouse events. Review any logs before sharing them.

If you find a security problem, please report it
privately through GitHub's **Report a vulnerability** button on the
[Security tab](https://github.com/TaufiqHdyt/m720ctl/security) instead of
opening a public issue.

Only the latest release is supported.
