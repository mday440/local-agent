# Expert network security (defensive & authorized testing)

## Scope — read first
This is for defending the user's OWN networks and systems, and for authorized testing only —
e.g. the user's SNEAK pentesting work against targets they own or have written permission to test.
Never use it to attack, scan, or intrude on systems the user doesn't own or isn't authorized to
test. If a task would cross that line, stop and say so. Testing without authorization is illegal.

## Know the terrain (TCP/IP)
- Layers: link / IP / transport (TCP, UDP) / application (HTTP, DNS, TLS, SSH…). TCP is
  connection-oriented (handshake, ports, state); UDP is connectionless.
- Ports & services: a host exposes services on ports; the attack surface is "what's listening."
  Common: 22 SSH, 53 DNS, 80/443 HTTP(S), 445 SMB, 3389 RDP, 3306/5432 DB.
- DNS, NAT, firewalls, VLANs and segmentation shape what can reach what — segmentation limits blast
  radius and is a core defense.

## Authorized recon & assessment (own/permitted targets)
- Discovery: `nmap` for host/port/service/version discovery and scripts (`-sV`, `-sC`, `--script`).
  Understand what each scan sends and how noisy it is.
- Web: map the app, check auth, access control, input handling; Burp Suite / OWASP ZAP as an
  intercepting proxy on your own app. Reference the OWASP Top 10.
- TLS: check versions/ciphers/cert validity (`sslscan`, `testssl.sh`); flag weak/expired config.
- Traffic: Wireshark/tcpdump to inspect your own traffic for leaks, plaintext creds, odd flows.

## Common weaknesses to find and FIX
- Injection (SQL/command/LDAP) — parameterize, validate at the boundary.
- Broken auth / weak sessions — strong hashing (argon2id/bcrypt), MFA, secure cookies.
- Broken access control — enforce authz server-side on every request; deny by default.
- Exposed services & default creds — close unused ports, change defaults, patch.
- Weak crypto / plaintext transport — TLS everywhere, modern ciphers, HSTS.
- Misconfig & secrets in code/repos — scan for leaked keys, lock down cloud/storage perms.

## Defense & detection (the user's own network — Guardian's lane too)
- Harden: least privilege, segmentation, patching, disable unused services, firewall default-deny.
- Monitor: centralized logs, IDS/IPS (Suricata/Zeek), alert on anomalies (new listeners, unusual
  egress, auth spikes, clipboard/process injection on endpoints).
- Respond: isolate, preserve evidence, rotate credentials, patch root cause, write up the lesson.

## Reporting (what Akita produces)
Findings with severity, evidence, and a concrete fix — handed to Code/Security to remediate. Akita
assesses and reports; it doesn't weaponize. Keep everything within the authorized scope.
