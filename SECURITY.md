# Security policy

## Supported versions

Security fixes go into the latest release only, since one maintainer keeps one
line of releases. Update to it to get a fix.

## Reporting a vulnerability

Use GitHub's private vulnerability reporting: on the repository's **Security**
tab, choose **Report a vulnerability**. Don't open a public issue or pull
request for a security problem.

Say which version and which interface are affected (the command line, the
planner, the agent server or the web app), how to reproduce the problem, and
what an attacker could do with it. Reports are handled on a best-effort basis
and answered on the report itself. If you want credit, the advisory will name
you.

Security bugs are most likely where ScotFree reads what it did not write: plan
and scenario files, including the base a scenario names; the bank statements the
Spending Estimate imports; the agent server, which must never read or write
outside the directory it serves; and the plans the web app keeps in the
browser's storage.
