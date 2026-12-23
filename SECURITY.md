# Security Policy

## Reporting a vulnerability

Please report security issues privately through GitHub's
[private vulnerability reporting](https://github.com/TM-59/lock-file-guard/security/advisories/new)
("Report a vulnerability" on the Security tab). Do not open a public issue for an unfixed vulnerability.

Please include the affected version or commit, a minimal lockfile or input that reproduces the problem,
and the impact you observed. You should get a first response within 7 days.

## Scope

In scope: incorrect results that let an unsafe lockfile entry pass silently (false negatives),
crashes or excessive resource use on crafted lockfiles, and anything that makes the tool execute
or fetch content from its input. lock-file-guard is designed to never execute code from, or make
network requests based on, the files it reads.

## Supported versions

Only the latest release receives fixes.
