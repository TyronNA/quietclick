# Security

quietclick can read and press anything in the apps on your Mac, on behalf of whatever agent is connected to it. These
are treated as vulnerabilities:

- pressing or typing after a captcha, verification or sign-in-again screen was detected
- acting on a different element than the id pointed to when it was observed
- text from an app or web page making quietclick itself run a command
- any network request made by quietclick

A web page that talks the *model* into a bad action (prompt injection) is not something quietclick can stop. Limit which
tools run without asking in your MCP client.

**Please do not open a public issue for a vulnerability.** Report it privately through
[GitHub security advisories](https://github.com/TyronNA/quietclick/security/advisories/new).
Include the version, the steps to reproduce, and what an attacker gains.

Only the latest release is supported.
