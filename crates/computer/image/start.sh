#!/bin/bash
# Root only long enough to close the network and hand the folders over. If the rules do not load, nothing starts.
#
# Two people live here. 1000 has the screen and the browser, with the sessions in it. 1001 is the terminal of the agent: it cannot reach
# the screen, the browser or what the browser keeps, or it could press there what the user has to allow first.
set -euo pipefail
gate=$(ip -4 route show default | awk '{print $3; exit}')
[ -n "$gate" ]
nft -f - <<RULES
table inet bruh {
  chain in {
    type filter hook input priority 0; policy drop;
    iif lo accept
    ct state established,related accept
    icmpv6 type { nd-neighbor-solicit, nd-neighbor-advert, nd-router-advert } accept
  }
  chain out {
    type filter hook output priority 0; policy drop;
    # The terminal, with its own servers and nothing of the screen's.
    oif lo ct state new meta skuid 1001 tcp dport { 5900, 9222 } reject
    # A page served from in here would be written by the agent, and open with the sessions of the user.
    oif lo ct state new meta skuid 1000 tcp dport != { 5900, 9222 } reject
    oif lo accept
    # Only what the user allowed runs with the group 1002.
    meta skuid 1001 meta skgid != 1002 reject
    ct state established,related accept
    ip daddr $gate udp dport 53 accept
    ip daddr $gate tcp dport 53 accept
    # The Mac, the home network, VPNs and the other computers.
    ip daddr { 0.0.0.0/8, 10.0.0.0/8, 100.64.0.0/10, 169.254.0.0/16, 172.16.0.0/12, 192.168.0.0/16, 224.0.0.0/3 } reject
    icmpv6 type { nd-neighbor-solicit, nd-neighbor-advert, nd-router-solicit } accept
    # What a Mac answers on by IPv6 may be a public address, which cannot be told apart from the web.
    meta nfproto ipv6 reject
    accept
  }
}
RULES
mkdir -p /tmp/.X11-unix && chmod 1777 /tmp/.X11-unix
chown 0:0 /home/bruh && chmod 755 /home/bruh
install -d -o 1000 -g 1000 -m 700 /home/bruh/browser /run/bruh
install -d -o 1001 -g 1001 -m 755 /home/bruh/files
install -d -o 1000 -g 1000 -m 755 /home/bruh/files/descargas
exec setpriv --reuid 1000 --regid 1000 --clear-groups --bounding-set=-all --inh-caps=-all --no-new-privs \
  env HOME=/home/bruh/browser DISPLAY=:1 XAUTHORITY=/run/bruh/xauth /usr/local/lib/bruh/desk.sh
