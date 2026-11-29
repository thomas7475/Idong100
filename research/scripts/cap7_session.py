#!/usr/bin/env python3
"""Full session-plane (EP 0x02/0x82) command histogram + timeline from cap7
with the CORRECT USBPcap xfer codes (3 = bulk)."""
import struct
from collections import defaultdict, Counter
import sys

paths = sys.argv[1:] or ["/home/z/my-project/upload/cap7/idong_capture7/run1/USBPcap1.pcap"]
pkts = []
for path in paths:
    data = open(path, "rb").read()
    off = 24
    while off + 16 <= len(data):
        ts_s, ts_us, incl, orig = struct.unpack("<IIII", data[off:off+16]); off += 16
        pkt = data[off:off+incl]; off += incl
        if len(pkt) < 27: continue
        hlen, irp, status, func, info, bus, dev, ep, xfer, dlen = struct.unpack("<HQIHBHHBBI", pkt[:27])
        payload = pkt[hlen:hlen+dlen]
        pkts.append((ts_s+ts_us/1e6, bus, dev, ep, xfer, payload))
pkts.sort(key=lambda x: x[0])
t0 = pkts[0][0]
print(f"{len(pkts)} packets")

# session command exchange timeline: pair OUT frame -> next IN reply
timeline = []
pending_out = None
for t, bus, dev, ep, xfer, d in pkts:
    if xfer != 3: continue
    if ep == 2 and len(d) >= 8 and d[:2] == b"\x7f\x55":
        cmd = struct.unpack("<H", d[2:4])[0]
        pending_out = (t, cmd, d)
    elif ep == 0x82 and pending_out is not None and len(d) >= 2 and d[:2] == b"\x7f\x55":
        t_out, cmd, d_out = pending_out
        rc = struct.unpack("<H", d[2:4])[0]
        timeline.append((t_out, cmd, rc, len(d_out), len(d), d[4], d_out[:12].hex(), d[:20].hex()))
        pending_out = None
    elif ep == 0x82 and len(d) >= 2 and d[:2] == b"\x7f\x55" and pending_out is None:
        rc = struct.unpack("<H", d[2:4])[0]
        timeline.append((t, None, rc, 0, len(d), d[4], "", d[:20].hex()))

hist = Counter()
for row in timeline:
    hist[(row[1], row[2])] += 1
print("\n== OUT cmd -> IN reply-code histogram (cmd, reply-cmd): count ==")
for (cmd, rc), n in sorted(hist.items(), key=lambda kv: -kv[1]):
    print(f"  out {('%04x' % cmd) if cmd else '----'} -> in {('%04x' % rc) if rc else '----'} : {n}")

print("\n== timeline (first 60 + around the flash) ==")
for row in timeline[:60]:
    t, cmd, rc, lo, li, ack, oh, ih = row
    print(f"  t={t-t0:8.2f} out {('%04x'%cmd) if cmd else '----'} -> in {('%04x'%rc) if rc else '----'} outlen={lo:3d} inlen={li:3d} ack={ack} out={oh} in={ih}")

# the 0x0005 blob reads: payload dump
print("\n== cmd 0x0005 (blob) exchanges ==")
n = 0
for row in timeline:
    t, cmd, rc, lo, li, ack, oh, ih = row
    if cmd == 0x0005 and n < 12:
        print(f"  t={t-t0:8.2f} out={oh} in={ih}")
        n += 1
print("total 0x0005:", sum(1 for r in timeline if r[1] == 0x0005))
